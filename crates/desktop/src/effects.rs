// Source: core/src/mindustry/entities/Effect.java
// Source: core/src/mindustry/entities/comp/EffectStateComp.java
// Source: core/src/mindustry/audio/SoundControl.java
//! Synchronous environment effects, camera shakes, and legacy no-frame wreck audio.
//! Gameplay and network events remain in their original simulation queues.
use crate::audio_backend::NativeAudio;
use mindustry::{
    EntityId,
    arc::{graphics::Color, math::Rand},
    audio::playback::{SoundListener, SoundPlayback},
    content::{Blocks, Fx, UnitTypes},
    core::{Logic, logic::effect_parent},
    entities::{
        combat_world::CombatEvent,
        comp::unit_comp::UnitEvent,
        effect::{EffectData, EffectSpawn},
        units::weapon_mount::WeaponEvent,
    },
    graphics::{
        DrawList, Viewport,
        light_renderer::{LightRenderer, Lighting},
    },
    world::blocks::{
        distribution::launch_runtime::LaunchEvent,
        payloads::update::PayloadEvent,
        production::runtime::ProductionEvent,
    },
};
use std::collections::BTreeSet;

pub struct PendingEffect {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub color: Color,
    pub data: Option<EffectData>,
    pub parent: Option<EntityId>,
}
impl PendingEffect {
    fn plain(name: impl Into<String>, x: f32, y: f32, rotation: f32, color: Color) -> Self {
        Self {
            name: name.into(),
            x,
            y,
            rotation,
            color,
            data: None,
            parent: None,
        }
    }
}
#[derive(Clone, Copy)]
pub struct CameraShake {
    pub x: f32,
    pub y: f32,
    pub intensity: f32,
    pub duration: f32,
}

pub struct VisualEffects {
    /// Exact unimplemented effect invocations retained for completion work.
    pub unsupported: Vec<PendingEffect>,
    reported: BTreeSet<String>,
    pub shakes: Vec<CameraShake>,
}
impl VisualEffects {
    pub fn new(logic: &mut Logic) -> Self {
        Fx::load(&mut logic.effects);
        mindustry::world::blocks::power::VariableReactor::register_effect(&mut logic.effects);
        logic.world.processors.globals.logic_fx = logic.effects.logic_fx.clone();
        UnitTypes::load_effects(&mut logic.effects);
        Blocks::load_effects(&mut logic.effects, &logic.world.liquids);
        Self {
            unsupported: Vec::new(),
            reported: BTreeSet::new(),
            shakes: Vec::new(),
        }
    }
    pub fn reset(&mut self) {
        self.unsupported.clear();
        self.shakes.clear();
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
        self.emit_in_world(
            PendingEffect::plain(event.effect, event.x, event.y, event.rotation, event.color),
            world,
            units,
            combat,
            system,
            view,
            enabled,
            sound,
            listener,
        );
    }
    fn emit_in_world(
        &mut self,
        event: PendingEffect,
        world: &mindustry::core::World,
        units: &mindustry::entities::UnitWorld,
        combat: &mindustry::entities::CombatWorld,
        system: &mut mindustry::entities::effect::EffectSystem,
        view: Viewport,
        enabled: bool,
        sound: &mut dyn SoundPlayback,
        listener: SoundListener,
    ) {
        let Some(effect) = system.find(&event.name).map(|effect| effect.id) else {
            if self.reported.insert(event.name.clone()) {
                eprintln!("[Effects] Missing source implementation: {}", event.name);
            }
            self.unsupported.push(event);
            return;
        };
        system.create(
            EffectSpawn {
                effect,
                x: event.x,
                y: event.y,
                rotation: event.rotation,
                color: event.color,
                data: event.data,
                parent: event.parent,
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
    ) {
        for event in std::mem::take(&mut logic.world.payloads.events) {
            match event {
                PayloadEvent::UnitCreated(event) => {
                    if event.reconstruction {
                        self.shakes.push(CameraShake {
                            x: event.x,
                            y: event.y,
                            intensity: 2.0,
                            duration: 3.0,
                        });
                    }
                }
                PayloadEvent::Extra(event) => {
                    use mindustry::world::blocks::payloads::{
                        extra_runtime::PayloadExtraEvent, payload_mass_driver::PayloadDriverEvent,
                    };
                    match event {
                        PayloadExtraEvent::Driver(PayloadDriverEvent::Shake {
                            x, y, intensity, duration,
                        }) => self.shakes.push(CameraShake { x, y, intensity, duration }),
                        other => logic.world.payloads.events.push(PayloadEvent::Extra(other)),
                    }
                }
                other => logic.world.payloads.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.production.events) {
            match event {
                ProductionEvent::BurstDrill { x, y, shake, .. } => {
                    self.shakes.push(CameraShake {
                        x, y, intensity: shake, duration: shake,
                    });
                }
                other => logic.world.production.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.combat.events) {
            match event {
                CombatEvent::Shake { x, y, intensity, duration } => {
                    self.shakes.push(CameraShake { x, y, intensity, duration });
                }
                other => logic.combat.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.units.weapon_events) {
            match event {
                WeaponEvent::Shake { x, y, intensity, duration } => {
                    self.shakes.push(CameraShake { x, y, intensity, duration });
                }
                other => logic.units.weapon_events.push(other),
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
                LaunchEvent::Shake { x, y, amount, duration } => self.shakes.push(CameraShake {
                    x, y, intensity: amount, duration,
                }),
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
