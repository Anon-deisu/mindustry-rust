// Source: core/src/mindustry/entities/Effect.java
// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/world/blocks/environment/SteamVent.java
// Source: core/src/mindustry/entities/comp/EffectStateComp.java
// Source: core/src/mindustry/audio/SoundControl.java
//! Synchronous environment effects, camera shakes, and legacy no-frame wreck audio.
//! Gameplay and network events remain in their original simulation queues.
use crate::audio_backend::NativeAudio;
use mindustry::{
    arc::math::{Rand, Vec2},
    audio::playback::{SoundListener, SoundPlayback},
    content::{Blocks, Fx, UnitTypes},
    core::{Logic, logic::effect_parent},
    entities::{
        combat_world::CombatEvent,
        comp::unit_comp::UnitEvent,
        effect::{Effect, EffectSpawn},
        units::weapon_mount::WeaponEvent,
    },
    graphics::{
        DrawList, Viewport,
        light_renderer::{LightRenderer, Lighting},
    },
    input::LogicCutscene,
    world::blocks::{
        defense::turrets::turret::TurretEvent,
        distribution::launch_runtime::LaunchEvent,
        payloads::update::PayloadEvent,
        production::runtime::ProductionEvent,
    },
};
use std::collections::BTreeSet;

pub struct VisualEffects {
    reported: BTreeSet<String>,
}
impl VisualEffects {
    pub fn new(logic: &mut Logic) -> Self {
        Fx::load(&mut logic.effects);
        logic.world.processors.globals.logic_fx = logic.effects.logic_fx.clone();
        UnitTypes::load_effects(&mut logic.effects);
        Blocks::load_effects(&mut logic.effects, &logic.world.liquids);
        Self { reported: BTreeSet::new() }
    }
    /// BlockRenderer.processBlocks invokes this at the original renderUpdate
    /// phase; creation is immediate and never waits in a second visual queue.
    pub fn emit_environment(
        &mut self,
        event: mindustry::world::blocks::environment::runtime::EnvironmentEffect,
        world: &mindustry::core::World,
        units: &mindustry::entities::UnitWorld,
        combat: &mindustry::entities::CombatWorld,
        system: &mut mindustry::entities::effect::EffectSystem,
        view: Viewport,
        enabled: bool,
        sound: &mut dyn SoundPlayback,
        listener: SoundListener,
    ) {
        let Some(effect) = system.find(&event.effect).map(|effect| effect.id) else {
            if self.reported.insert(event.effect.clone()) {
                eprintln!(
                    "[Effects] Unregistered SteamVent effect '{}' at ({}, {})",
                    event.effect, event.x, event.y
                );
            }
            return;
        };
        system.create(
            EffectSpawn {
                effect,
                x: event.x,
                y: event.y,
                rotation: event.rotation,
                color: event.color,
                data: None,
                parent: None,
            },
            view,
            false,
            enabled,
            &world.timers,
            |id| effect_parent(world, units, combat, id),
            |random, id, x, y, pitch, volume| {
                sound.logic_at(random, listener, id, x, y, pitch, volume, true);
            },
        );
    }
    /// Gameplay audio runs synchronously through RuntimeServices. This pass
    /// delivers camera shakes and the legacy no-frame Unit::killed wreck sound.
    pub fn consume(
        &mut self,
        logic: &mut Logic,
        audio: &mut Option<NativeAudio>,
        cutscene: &LogicCutscene,
        camera: Vec2,
    ) {
        // Renderer.update consumes the same shake fields as RuntimeServices.shake_at.
        let shake_at = |intensity, duration, x, y| {
            let shake = Effect::shake(intensity, duration, x, y, camera);
            cutscene.shake(shake.intensity, shake.duration);
        };
        for event in std::mem::take(&mut logic.world.payloads.events) {
            match event {
                PayloadEvent::UnitCreated(event) => {
                    if event.reconstruction {
                        shake_at(2.0, 3.0, event.x, event.y);
                    }
                }
                PayloadEvent::Extra(event) => {
                    use mindustry::world::blocks::payloads::{
                        extra_runtime::PayloadExtraEvent, payload_mass_driver::PayloadDriverEvent,
                    };
                    match event {
                        PayloadExtraEvent::Driver(PayloadDriverEvent::Shake {
                            x, y, intensity, duration,
                        }) => shake_at(intensity, duration, x, y),
                        other => logic.world.payloads.events.push(PayloadEvent::Extra(other)),
                    }
                }
                other => logic.world.payloads.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.production.events) {
            match event {
                ProductionEvent::BurstDrill { x, y, shake, .. } => {
                    shake_at(shake, shake, x, y);
                }
                other => logic.world.production.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.combat.events) {
            match event {
                CombatEvent::Shake { x, y, intensity, duration } => {
                    shake_at(intensity, duration, x, y);
                }
                other => logic.combat.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.units.weapon_events) {
            match event {
                WeaponEvent::Shake { x, y, intensity, duration } => {
                    shake_at(intensity, duration, x, y);
                }
                other => logic.units.weapon_events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.defense.turrets.events) {
            match event {
                TurretEvent::Shake { x, y, intensity } => shake_at(intensity, intensity, x, y),
                other => logic.world.defense.turrets.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.units.events) {
            match event {
                UnitEvent::Sound { name, x, y, volume, .. } => {
                    play(audio, &mut logic.world.rng, &name, x, y, 1.0, volume);
                }
                other => logic.units.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.logistics.launch_events) {
            match event {
                LaunchEvent::Shake { x, y, amount, duration } => shake_at(amount, duration, x, y),
                other => logic.world.logistics.launch_events.push(other),
            }
        }
    }
    /// Draw before camera.project; effect light requests use world coordinates.
    pub fn draw(
        &mut self,
        logic: &mut Logic,
        assets: &dyn mindustry::entities::effect::EffectRenderAssets,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        delta: f32,
        paused: bool,
        animate_shields: bool,
    ) {
        logic.effects.draw(
            &logic.world,
            &logic.units,
            &logic.combat,
            assets,
            draw,
            lights,
            lighting,
            delta,
            paused,
            animate_shields,
        );
    }
}
fn play(
    audio: &mut Option<NativeAudio>,
    random: &mut Rand,
    name: &str,
    x: f32,
    y: f32,
    pitch: f32,
    volume: f32,
) {
    if name == "none" {
        return;
    }
    if let Some(audio) = audio {
        let id = audio.sound_id(name);
        audio.with_random(random, |audio| audio.play_at(id, x, y, pitch, volume));
    }
}
