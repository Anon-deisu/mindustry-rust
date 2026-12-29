// Source: core/src/mindustry/entities/Effect.java
// Source: core/src/mindustry/entities/comp/EffectStateComp.java
// Source: core/src/mindustry/audio/SoundControl.java
// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/core/Control.java
//! Synchronous environment effects and deferred audio/camera-shake delivery.
//! Gameplay and network events remain in their original simulation queues.
use crate::audio_backend::{NativeAudio, NativeMixer};
use mindustry::{
    EntityId,
    arc::{
        events::EventListener,
        graphics::Color,
        math::{Mathf, Vec2},
        settings::Settings,
    },
    audio::{SoundControl, SoundLoop},
    content::{Blocks, Fx, UnitTypes},
    core::{
        Logic,
        logic::effect_parent,
        simulation_events::{SimulationEventBus, SimulationEvents},
    },
    entities::{
        combat_world::CombatEvent,
        comp::unit_comp::UnitEvent,
        effect::{Effect, EffectData, EffectSpawn},
        fires::FireEvent,
        unit_abilities::AbilityEvent,
        units::weapon_mount::WeaponEvent,
    },
    game::event_type::{GameOverEvent, ResetEvent},
    graphics::{
        DrawList, Viewport,
        light_renderer::{LightRenderer, Lighting},
    },
    world::blocks::{
        defense::{runtime::DefenseEvent, turrets::turret::TurretEvent},
        distribution::launch_runtime::LaunchEvent,
        payloads::update::PayloadEvent,
        production::runtime::ProductionEvent,
    },
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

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
/// Renderer.shake combines peaks and durations independently, not additively.
#[derive(Default)]
struct CameraShake {
    intensity: f32,
    time: f32,
    reduction: f32,
}
impl CameraShake {
    fn add(&mut self, intensity: f32, duration: f32) {
        self.intensity = self.intensity.max(intensity.clamp(0.0, 100.0));
        self.time = self.time.max(duration);
        self.reduction = self.intensity / self.time;
    }

    fn at(&mut self, camera: Vec2, x: f32, y: f32, intensity: f32, duration: f32) {
        let shake = Effect::shake(intensity, duration, x, y, camera);
        self.add(shake.intensity, shake.duration);
    }

    fn offset(
        &mut self,
        delta: f32,
        settings: &Settings,
        mut random: impl FnMut(f32, f32) -> f32,
    ) -> Vec2 {
        if self.time > 0.0 {
            let intensity =
                self.intensity * (settings.get_int_or("screenshake", 4) as f32 / 4.0) * 0.75;
            // Vec2.setToRandomDirection then Mathf.random(intensity), even at 0%.
            let angle = random(0.0, Mathf::PI2);
            let mut offset = Vec2::new(Mathf::cos(angle), Mathf::sin(angle));
            offset.scl(random(0.0, intensity));
            self.intensity = (self.intensity - self.reduction * delta).clamp(0.0, 100.0);
            self.time -= delta;
            offset
        } else {
            self.intensity = 0.0;
            Vec2::ZERO
        }
    }
}

pub struct VisualEffects {
    /// Exact unimplemented effect invocations retained for completion work.
    pub unsupported: Vec<PendingEffect>,
    reported: BTreeSet<String>,
    shake: Rc<RefCell<CameraShake>>,
    loops: BTreeMap<(u8, EntityId, usize), SoundLoop>,
}
impl VisualEffects {
    pub fn new(logic: &mut Logic) -> Self {
        Fx::load(&mut logic.effects);
        logic.world.processors.globals.logic_fx = logic.effects.logic_fx.clone();
        UnitTypes::load_effects(&mut logic.effects);
        Blocks::load_effects(&mut logic.effects, &logic.world.liquids);
        Self {
            unsupported: Vec::new(),
            reported: BTreeSet::new(),
            shake: Default::default(),
            loops: BTreeMap::new(),
        }
    }
    pub fn reset(&mut self, audio: &mut Option<NativeAudio>) {
        if let Some(audio) = audio {
            let audio = &mut *audio.borrow_mut();
            for sound in self.loops.values_mut() {
                sound.stop(audio);
            }
        }
        self.loops.clear();
        self.unsupported.clear();
        self.shake.replace(CameraShake::default());
    }
    pub fn register_camera_events(&self, events: &SimulationEventBus) {
        let shake = Rc::clone(&self.shake);
        events.on(&EventListener::<SimulationEvents, ResetEvent>::new(
            move |_, _, _| {
                shake.replace(CameraShake::default());
                Ok(())
            },
        ));
        let shake = Rc::clone(&self.shake);
        events.on(&EventListener::<SimulationEvents, GameOverEvent>::new(
            move |_, _, _| {
                // Control calls Effect.shake at the camera itself (full intensity).
                shake.borrow_mut().add(5.0, 6.0);
                Ok(())
            },
        ));
    }
    pub fn camera_offset(&self, delta: f32, settings: &Settings) -> Vec2 {
        self.shake
            .borrow_mut()
            .offset(delta, settings, Mathf::random_range)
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
    ) {
        self.emit_in_world(
            PendingEffect::plain(event.effect, event.x, event.y, event.rotation, event.color),
            world,
            units,
            combat,
            system,
            view,
            enabled,
        );
    }
    /// Flush at the source submission boundary. EffectSystem::create appends
    /// immediate effects to the same live Groups.draw traversal.
    pub fn emit_parts(
        &mut self,
        draw: &mut DrawList,
        logic: &mut Logic,
        view: Viewport,
        enabled: bool,
    ) {
        for event in draw.drain_part_effects() {
            self.emit_in_world(
                PendingEffect::plain(event.effect, event.x, event.y, event.rotation, event.color),
                &logic.world,
                &logic.units,
                &logic.combat,
                &mut logic.effects,
                view,
                enabled,
            );
        }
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
    ) {
        // Environment callbacks and parts can carry mod-provided inline effect names.
        // Resolve them through the same lazy ContentParser path used by
        // synchronous simulation effects instead of treating them as missing
        // merely because they have not rendered once yet.
        let Some(effect) = system.find_or_register(&event.name).map(|effect| effect.id) else {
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
        );
    }
    /// Consume only audio and camera shakes after simulation updates.
    /// Effect creation belongs to the synchronous source calls, not this pass.
    pub fn consume(
        &mut self,
        logic: &mut Logic,
        audio: &mut Option<NativeAudio>,
        sound: &mut SoundControl,
        camera_x: f32,
        camera_y: f32,
        delta: f32,
    ) {
        let camera = Vec2::new(camera_x, camera_y);
        let mut mixer = audio.as_ref().map(|audio| audio.borrow_mut());
        let audio = &mut mixer.as_deref_mut();
        for event in logic.effects.take_sound_events() {
            if let Some(audio) = audio.as_deref_mut() {
                if let Some(id) = audio.loaded_sound_id(&event.sound) {
                    audio.play_at(id, event.x, event.y, event.pitch, event.volume);
                }
            }
        }
        for event in std::mem::take(&mut logic.world.payloads.events) {
            match event {
                PayloadEvent::UnitCreated(event) => {
                    play(
                        audio,
                        &event.sound,
                        event.x,
                        event.y,
                        event.pitch,
                        event.volume,
                    );
                    if event.reconstruction {
                        self.shake
                            .borrow_mut()
                            .at(camera, event.x, event.y, 2.0, 3.0);
                    }
                }
                PayloadEvent::UnitAux(event) => {
                    use mindustry::world::blocks::units::UnitAuxEvent;
                    match event {
                        UnitAuxEvent::PayloadDeposited {
                            pitch,
                            sound_x,
                            sound_y,
                            ..
                        } => play(audio, "shootPayload", sound_x, sound_y, pitch, 1.0),
                    }
                }
                PayloadEvent::Extra(event) => {
                    use mindustry::world::blocks::payloads::{
                        extra_runtime::PayloadExtraEvent, payload_mass_driver::PayloadDriverEvent,
                    };
                    match event {
                        PayloadExtraEvent::Driver(PayloadDriverEvent::Sound {
                            sound,
                            x,
                            y,
                            pitch,
                            volume,
                        }) => play(audio, &sound, x, y, pitch, volume),
                        PayloadExtraEvent::Driver(PayloadDriverEvent::Shake {
                            x,
                            y,
                            intensity,
                            duration,
                        }) => self
                            .shake
                            .borrow_mut()
                            .at(camera, x, y, intensity, duration),
                    }
                }
                PayloadEvent::Incinerate {
                    sound: name, x, y, ..
                } => {
                    play(audio, &name, x, y, 1.0, 1.0);
                }
                other => logic.world.payloads.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.production.events) {
            match event {
                ProductionEvent::BurstDrill {
                    sound_name,
                    x,
                    y,
                    shake,
                    pitch,
                    volume,
                    ..
                } => {
                    play(audio, &sound_name, x, y, pitch, volume);
                    self.shake.borrow_mut().at(camera, x, y, shake, shake);
                }
                other => logic.world.production.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.combat.events) {
            match event {
                CombatEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => {
                    play(audio, &name, x, y, pitch, volume);
                }
                CombatEvent::SoundGlobal {
                    name,
                    pitch,
                    volume,
                    pan,
                } => {
                    if let Some(audio) = audio.as_deref_mut() {
                        let id = audio.sound_id(&name);
                        audio.play_sound(id, volume * audio.sfx_volume, pitch, pan, false, true);
                    }
                }
                CombatEvent::SoundId {
                    id,
                    x,
                    y,
                    pitch,
                    volume,
                    check_frame,
                } => {
                    if let Some(audio) = audio.as_deref_mut() {
                        let sound = audio.sound_from_registry(id);
                        audio.play_at_checked(sound, x, y, pitch, volume, check_frame);
                    }
                }
                CombatEvent::SoundGlobalId {
                    id,
                    pitch,
                    volume,
                    pan,
                    check_frame,
                } => {
                    if let Some(audio) = audio.as_deref_mut() {
                        let sound = audio.sound_from_registry(id);
                        audio.play_sound(
                            sound,
                            (volume * audio.sfx_volume).min(2.0),
                            pitch,
                            pan,
                            false,
                            check_frame,
                        );
                    }
                }
                CombatEvent::Shake {
                    x,
                    y,
                    intensity,
                    duration,
                } => self
                    .shake
                    .borrow_mut()
                    .at(camera, x, y, intensity, duration),
                CombatEvent::ShakeGlobal {
                    intensity,
                    duration,
                } => self.shake.borrow_mut().add(intensity, duration),
            }
        }
        for event in std::mem::take(&mut logic.units.weapon_events) {
            match event {
                WeaponEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => {
                    play(audio, &name, x, y, pitch, volume);
                }
                WeaponEvent::SoundLoop {
                    name,
                    unit,
                    mount,
                    x,
                    y,
                    playing,
                    volume,
                } => {
                    self.loop_sound(audio, (0, unit, mount), &name, x, y, playing, volume, delta);
                }
                WeaponEvent::ActiveSound { name, unit, volume } => {
                    if let Some(u) = logic.units.units.get(&unit) {
                        add_loop(audio, sound, &name, u.x, u.y, volume);
                    }
                }
                WeaponEvent::Shake {
                    x,
                    y,
                    intensity,
                    duration,
                } => self
                    .shake
                    .borrow_mut()
                    .at(camera, x, y, intensity, duration),
            }
        }
        for event in std::mem::take(&mut logic.units.ability_events) {
            match event {
                AbilityEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => {
                    play(audio, &name, x, y, pitch, volume);
                }
            }
        }
        for event in std::mem::take(&mut logic.units.events) {
            match event {
                UnitEvent::Sound {
                    name, x, y, volume, ..
                } => {
                    play(audio, &name, x, y, 1.0, volume);
                }
                UnitEvent::SoundLoop {
                    name,
                    x,
                    y,
                    volume,
                    pitch,
                } => {
                    if let Some(audio) = audio.as_deref_mut() {
                        let id = audio.sound_id(&name);
                        sound.add_loop(audio, id, x, y, volume, pitch);
                    }
                }
                UnitEvent::WeaponSoundStop { unit, mount } => {
                    if let Some(mut sound) = self.loops.remove(&(0, unit, mount)) {
                        if let Some(audio) = audio.as_deref_mut() {
                            sound.stop(audio);
                        }
                    }
                }
                other => logic.units.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.defense.events) {
            match event {
                DefenseEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => {
                    play(audio, &name, x, y, pitch, volume);
                }
                other => logic.world.defense.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.defense.turrets.events) {
            match event {
                TurretEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => {
                    play(audio, &name, x, y, pitch, volume);
                }
                TurretEvent::Ambient { name, x, y, volume } => {
                    add_loop(audio, sound, &name, x, y, volume);
                }
                TurretEvent::Loop {
                    building,
                    name,
                    x,
                    y,
                    playing,
                    volume,
                } => {
                    self.loop_sound(audio, (1, building, 0), &name, x, y, playing, volume, delta);
                }
                TurretEvent::Shake { x, y, intensity } => {
                    self.shake
                        .borrow_mut()
                        .at(camera, x, y, intensity, intensity);
                }
                other => logic.world.defense.turrets.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.fires.events) {
            match event {
                FireEvent::SoundLoop { x, y, volume } => {
                    add_loop(audio, sound, "loopFire", x, y, volume);
                }
                other => logic.world.fires.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.weather.events) {
            match event {
                // Weather.loop(sound, volume) uses the current camera position
                // as its source, so feed the same position into the spatial
                // mixer instead of treating weather as a one-shot sound.
                mindustry::entities::WeatherEvent::SoundLoop {
                    sound: name,
                    volume,
                } => {
                    add_loop_at(audio, sound, &name, camera_x, camera_y, volume);
                }
                // Creation/removal are lifecycle notifications for the draw
                // and sync groups; they are not deferred audio effects.
                mindustry::entities::WeatherEvent::Created { .. }
                | mindustry::entities::WeatherEvent::Removed { .. } => {}
            }
        }
        for event in std::mem::take(&mut logic.world.logistics.launch_events) {
            match event {
                LaunchEvent::Sound { name, x, y, pitch } => play(audio, &name, x, y, pitch, 1.0),
                LaunchEvent::Shake {
                    x,
                    y,
                    amount,
                    duration,
                } => self.shake.borrow_mut().at(camera, x, y, amount, duration),
            }
        }
        if let Some(audio) = audio.as_deref_mut() {
            self.loops.retain(|(kind, id, _), loop_| {
                let present = if *kind == 0 {
                    logic.units.units.contains_key(id)
                } else {
                    logic.world.buildings.contains_key(id)
                };
                if !present {
                    loop_.stop(audio);
                }
                present
            });
        }
    }
    fn loop_sound(
        &mut self,
        audio: &mut Option<&mut NativeMixer>,
        key: (u8, EntityId, usize),
        name: &str,
        x: f32,
        y: f32,
        playing: bool,
        volume: f32,
        delta: f32,
    ) {
        if name == "none" {
            return;
        }
        if let Some(audio) = audio.as_deref_mut() {
            let id = audio.sound_id(name);
            let sound = self
                .loops
                .entry(key)
                .or_insert_with(|| SoundLoop::new(id, 1.0));
            sound.update(audio, x, y, playing, volume, delta);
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
fn play(audio: &mut Option<&mut NativeMixer>, name: &str, x: f32, y: f32, pitch: f32, volume: f32) {
    if name == "none" {
        return;
    }
    if let Some(audio) = audio.as_deref_mut() {
        let id = audio.sound_id(name);
        audio.play_at(id, x, y, pitch, volume);
    }
}
fn add_loop(
    audio: &mut Option<&mut NativeMixer>,
    sound: &mut SoundControl,
    name: &str,
    x: f32,
    y: f32,
    volume: f32,
) {
    if name == "none" {
        return;
    }
    if let Some(audio) = audio.as_deref_mut() {
        let id = audio.sound_id(name);
        sound.add_loop(audio, id, x, y, volume, 1.0);
    }
}

fn add_loop_at(
    audio: &mut Option<&mut NativeMixer>,
    sound: &mut SoundControl,
    name: &str,
    x: f32,
    y: f32,
    volume: f32,
) {
    if name == "none" {
        return;
    }
    if let Some(audio) = audio.as_deref_mut() {
        let id = audio.sound_id(name);
        sound.add_loop(audio, id, x, y, volume, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mindustry::{
        content::{ContentRegistry, Liquids},
        core::World,
        entities::{
            draw_group::DrawEntity,
            part::{EffectSpawnerPart, PartParams},
        },
        world::{Block, BlockClass, BlockStore},
    };

    fn test_logic() -> Logic {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let liquids = Liquids::load(&mut ContentRegistry::new()).unwrap().all;
        let mut world = World::new(blocks, 0, liquids.len());
        world.liquids = liquids;
        Logic::new(world, Vec::new(), 0)
    }

    #[test]
    fn camera_shake_consumes_local_global_and_turret_peaks_once() {
        use mindustry::arc::settings::SettingValue;
        let mut logic = test_logic();
        let mut effects = VisualEffects::new(&mut logic);
        let mut settings = Settings::new();
        let mut sound = SoundControl::default();
        // The origin is a real position: 200 world units gives 1/4 strength.
        logic.combat.events.push(CombatEvent::Shake {
            x: 0.0,
            y: 0.0,
            intensity: 24.0,
            duration: 3.0,
        });
        logic.combat.events.push(CombatEvent::ShakeGlobal {
            intensity: 8.0,
            duration: 8.0,
        });
        logic.world.defense.turrets.events.push(TurretEvent::Shake {
            x: 0.0,
            y: 0.0,
            intensity: 16.0,
        });
        effects.consume(&mut logic, &mut None, &mut sound, 200.0, 0.0, 1.0);
        assert!(logic.combat.events.is_empty());
        assert!(logic.world.defense.turrets.events.is_empty());
        // Take half the radius at angle PI. Draw at strength 8 before decay.
        {
            let mut shake = effects.shake.borrow_mut();
            let offset = shake.offset(4.0, &settings, |_, max| max * 0.5);
            assert_eq!(offset.x, -3.0);
            assert_eq!((shake.intensity, shake.time), (6.0, 12.0));
        }
        effects.consume(&mut logic, &mut None, &mut sound, 0.0, 0.0, 1.0);
        settings.put("screenshake", SettingValue::Int(8));
        let offset = effects
            .shake
            .borrow_mut()
            .offset(4.0, &settings, |_, max| max * 0.5);
        assert_eq!(offset.x, -4.5);
        settings.put("screenshake", SettingValue::Int(0));
        assert_eq!(effects.camera_offset(4.0, &settings).len2(), 0.0);
        assert_eq!(effects.shake.borrow().time, 4.0);
        effects.reset(&mut None);
        assert_eq!(effects.shake.borrow().time, 0.0);
    }

    #[test]
    fn draw_part_effects_join_the_current_draw_traversal_once() {
        let mut logic = test_logic();
        let mut effects = VisualEffects::new(&mut logic);
        let view = Viewport {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let mut draw = DrawList::new();
        let part = EffectSpawnerPart {
            effect_interval: 1.0,
            ..Default::default()
        };
        let mut params = PartParams::default();
        draw.begin_part_effects(1.0, 1.0, false);
        part.draw(&params, &mut draw);
        draw.end_part_effects();
        effects.emit_parts(&mut draw, &mut logic, view, true);

        let mut positions = Vec::new();
        let group = logic.world.draw_entities.clone();
        draw.begin_part_effects(1.0, 1.0, false);
        group.each(|entity| {
            let DrawEntity::Effect(reference) = entity else {
                unreachable!()
            };
            positions.push(logic.effects.resolve(&reference).position.x);
            if positions.len() == 1 {
                params.x = 10.0;
                part.draw(&params, &mut draw);
            }
            effects.emit_parts(&mut draw, &mut logic, view, true);
        });
        assert_eq!(positions, [0.0, 10.0]);
        part.draw(&params, &mut draw);
        draw.end_part_effects();
        effects.emit_parts(&mut draw, &mut logic, view, false);
        assert_eq!(group.size(), 2);
    }
}
