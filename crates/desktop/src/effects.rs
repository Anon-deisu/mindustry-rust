// Source: core/src/mindustry/entities/Effect.java
// Source: core/src/mindustry/entities/comp/EffectStateComp.java
// Source: core/src/mindustry/audio/SoundControl.java
//! Visual event delivery from canonical simulation stores. Events with game or
//! network meaning are returned to their original queues, never consumed here.
use crate::audio_backend::NativeAudio;
use mindustry::{
    EntityId,
    ai::WaveSpawnEvent,
    arc::{graphics::Color, math::Vec2},
    audio::{SoundControl, SoundLoop},
    content::{Blocks, Fx, UnitTypes},
    core::Logic,
    entities::{
        combat_world::CombatEvent,
        comp::{ParentTransform, unit_comp::UnitEvent},
        effect::{EffectData, EffectSpawn, EffectSystem},
        fires::FireEvent,
        puddles::PuddleEvent,
        unit_abilities::AbilityEvent,
        units::weapon_mount::WeaponEvent,
    },
    graphics::{
        DrawList, Viewport,
        light_renderer::{LightRenderer, Lighting},
    },
    world::blocks::{
        defense::turrets::turret::TurretEvent, power::runtime::PowerEvent,
        production::runtime::ProductionEvent, storage::core_block::CoreSpawnEvent,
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
#[derive(Clone, Copy)]
pub struct CameraShake {
    pub x: f32,
    pub y: f32,
    pub intensity: f32,
    pub duration: f32,
}

pub struct VisualEffects {
    pub system: EffectSystem,
    /// Exact unimplemented effect invocations retained for completion work.
    pub unsupported: Vec<PendingEffect>,
    reported: BTreeSet<String>,
    pub shakes: Vec<CameraShake>,
    loops: BTreeMap<(u8, EntityId, usize), SoundLoop>,
}
impl VisualEffects {
    pub fn new() -> Self {
        let mut system = EffectSystem::new();
        Fx::load(&mut system);
        UnitTypes::load_effects(&mut system);
        Blocks::load_effects(&mut system);
        Self {
            system,
            unsupported: Vec::new(),
            reported: BTreeSet::new(),
            shakes: Vec::new(),
            loops: BTreeMap::new(),
        }
    }
    pub fn reset(&mut self, audio: &mut Option<NativeAudio>) {
        if let Some(audio) = audio {
            for sound in self.loops.values_mut() {
                sound.stop(audio);
            }
        }
        self.loops.clear();
        self.system.clear();
        self.unsupported.clear();
        self.shakes.clear();
    }
    fn emit(&mut self, event: PendingEffect, logic: &Logic, view: Viewport, enabled: bool) {
        let Some(effect) = self.system.find(&event.name).map(|effect| effect.id) else {
            if self.reported.insert(event.name.clone()) {
                eprintln!("[Effects] Missing source implementation: {}", event.name);
            }
            self.unsupported.push(event);
            return;
        };
        self.system.create(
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
            |id| parent(logic, id),
        );
    }
    /// Call after simulation updates, before SoundControl's per-frame loop flush.
    pub fn consume(
        &mut self,
        logic: &mut Logic,
        audio: &mut Option<NativeAudio>,
        sound: &mut SoundControl,
        view: Viewport,
        delta: f32,
        enabled: bool,
    ) {
        for event in std::mem::take(&mut logic.wave_events) {
            match event {
                WaveSpawnEvent::Shockwave { x, y, radius } => self.emit(
                    PendingEffect::plain("spawnShockwave", x, y, radius, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                WaveSpawnEvent::SpawnEffect {
                    x,
                    y,
                    rotation,
                    unit_type,
                } => {
                    let mut e = PendingEffect::plain("unitSpawn", x, y, rotation, Color::WHITE);
                    e.data = Some(Rc::new(logic.units.unit_types[&unit_type].clone()));
                    self.emit(e, logic, view, enabled);
                }
                WaveSpawnEvent::Spawn { x, y } => self.emit(
                    PendingEffect::plain("spawn", x, y, 0.0, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                other => logic.wave_events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.production.events) {
            match event {
                ProductionEvent::Effect {
                    effect_name,
                    x,
                    y,
                    item,
                    ..
                } => {
                    let color =
                        item.map_or(Color::WHITE, |id| logic.world.items[id as usize].color);
                    self.emit(
                        PendingEffect::plain(effect_name, x, y, 0.0, color),
                        logic,
                        view,
                        enabled,
                    );
                }
                ProductionEvent::WallDrill {
                    effect_name,
                    tile,
                    x,
                    y,
                    ..
                } => {
                    let tile = logic.world.tile_at(tile).unwrap();
                    let color = logic.world.block(tile.block).map_color;
                    self.emit(
                        PendingEffect::plain(effect_name, x, y, 0.0, color),
                        logic,
                        view,
                        enabled,
                    );
                }
                ProductionEvent::BurstDrill {
                    effect_name,
                    sound_name,
                    x,
                    y,
                    shake,
                    pitch,
                    volume,
                    effect_x,
                    effect_y,
                    item,
                    ..
                } => {
                    play(audio, &sound_name, x, y, pitch, volume);
                    self.shakes.push(CameraShake {
                        x,
                        y,
                        intensity: shake,
                        duration: shake,
                    });
                    self.emit(
                        PendingEffect::plain(
                            effect_name,
                            effect_x,
                            effect_y,
                            0.0,
                            logic.world.items[item as usize].color,
                        ),
                        logic,
                        view,
                        enabled,
                    );
                }
                other => logic.world.production.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.combat.events) {
            match event {
                CombatEvent::Effect {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                } => self.emit(
                    PendingEffect::plain(name, x, y, rotation, color),
                    logic,
                    view,
                    enabled,
                ),
                CombatEvent::EffectNumber {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    data,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.data = Some(Rc::new(data));
                    self.emit(e, logic, view, enabled);
                }
                CombatEvent::Lightning {
                    x,
                    y,
                    rotation,
                    color,
                    lines,
                } => {
                    let mut e = PendingEffect::plain("lightning", x, y, rotation, color);
                    e.data = Some(Rc::new(lines));
                    self.emit(e, logic, view, enabled);
                }
                CombatEvent::TrailFade {
                    x,
                    y,
                    width,
                    color,
                    trail,
                } => {
                    let mut e = PendingEffect::plain("trailFade", x, y, width, color);
                    e.data = Some(Rc::new(RefCell::new(trail)));
                    self.emit(e, logic, view, enabled);
                }
                CombatEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => play(audio, &name, x, y, pitch, volume),
                CombatEvent::Shake {
                    x,
                    y,
                    intensity,
                    duration,
                } => self.shakes.push(CameraShake {
                    x,
                    y,
                    intensity,
                    duration,
                }),
                other => logic.combat.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.units.weapon_events) {
            match event {
                WeaponEvent::Effect {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    parent,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.parent = parent;
                    self.emit(e, logic, view, enabled);
                }
                WeaponEvent::BeamEffect {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    target,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.data = Some(Rc::new(target));
                    self.emit(e, logic, view, enabled);
                }
                WeaponEvent::BlockEffect {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    block,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.data = Some(Rc::new(logic.world.block(block).clone()));
                    self.emit(e, logic, view, enabled);
                }
                WeaponEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => play(audio, &name, x, y, pitch, volume),
                WeaponEvent::SoundLoop {
                    name,
                    unit,
                    mount,
                    x,
                    y,
                    playing,
                    volume,
                } => self.loop_sound(audio, (0, unit, mount), &name, x, y, playing, volume, delta),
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
                } => self.shakes.push(CameraShake {
                    x,
                    y,
                    intensity,
                    duration,
                }),
            }
        }
        for event in std::mem::take(&mut logic.units.ability_events) {
            match event {
                AbilityEvent::Effect {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    parent,
                    data,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.parent = parent;
                    e.data = data.map(|data| Rc::new(data) as EffectData);
                    self.emit(e, logic, view, enabled);
                }
                AbilityEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => play(audio, &name, x, y, pitch, volume),
            }
        }
        for event in std::mem::take(&mut logic.units.events) {
            match event {
                UnitEvent::Effect {
                    unit,
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    parentize,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.parent = parentize.then_some(unit);
                    self.emit(e, logic, view, enabled);
                }
                UnitEvent::Sound {
                    name, x, y, volume, ..
                } => play(audio, &name, x, y, 1.0, volume),
                other => logic.units.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.defense.turrets.events) {
            match event {
                TurretEvent::Effect {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                } => self.emit(
                    PendingEffect::plain(name, x, y, rotation, color),
                    logic,
                    view,
                    enabled,
                ),
                TurretEvent::Beam {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    target,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.data = Some(Rc::new(target));
                    self.emit(e, logic, view, enabled);
                }
                TurretEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => play(audio, &name, x, y, pitch, volume),
                TurretEvent::Loop {
                    building,
                    name,
                    x,
                    y,
                    playing,
                    volume,
                } => self.loop_sound(audio, (1, building, 0), &name, x, y, playing, volume, delta),
                other => logic.world.defense.turrets.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.fires.events) {
            match event {
                FireEvent::Effect {
                    name,
                    x,
                    y,
                    rotation,
                } => self.emit(
                    PendingEffect::plain(name, x, y, rotation, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                FireEvent::SoundLoop { x, y, volume } => {
                    add_loop(audio, sound, "loopFire", x, y, volume)
                }
                other => logic.world.fires.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.puddles.events) {
            match event {
                PuddleEvent::Effect {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                } => self.emit(
                    PendingEffect::plain(name, x, y, rotation, color),
                    logic,
                    view,
                    enabled,
                ),
                other => logic.world.puddles.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.logistics.power_events) {
            match event {
                PowerEvent::Effect { name, x, y, .. } => self.emit(
                    PendingEffect::plain(name, x, y, 0.0, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                other => logic.world.logistics.power_events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.logistics.core_spawn_events) {
            match event {
                CoreSpawnEvent::Effect { x, y } => self.emit(
                    PendingEffect::plain("spawn", x, y, 0.0, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                other => logic.world.logistics.core_spawn_events.push(other),
            }
        }
        if let Some(audio) = audio {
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
        audio: &mut Option<NativeAudio>,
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
        if let Some(audio) = audio {
            let id = audio.sound_id(name);
            let sound = self
                .loops
                .entry(key)
                .or_insert_with(|| SoundLoop::new(id, 1.0));
            sound.update(audio, x, y, playing, volume, delta);
        }
    }
    pub fn update(&mut self, logic: &Logic, delta: f32, paused: bool) {
        if !paused {
            self.system.update(delta, |id| parent(logic, id));
        }
    }
    /// Draw before camera.project; effect light requests use world coordinates.
    pub fn draw(
        &mut self,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        delta: f32,
        paused: bool,
    ) {
        self.system.draw(draw, lights, lighting, delta, paused);
    }
}
fn parent(logic: &Logic, id: EntityId) -> Option<ParentTransform> {
    if let Some(u) = logic.units.units.get(&id) {
        return Some(ParentTransform {
            position: Vec2::new(u.x, u.y),
            rotation: Some(u.rotation),
        });
    }
    if let Some(b) = logic.world.buildings.get(&id) {
        return Some(ParentTransform {
            position: Vec2::new(b.x, b.y),
            rotation: Some(b.rotation as f32 * 90.0),
        });
    }
    logic.combat.bullets.get(&id).map(|b| ParentTransform {
        position: Vec2::new(b.x, b.y),
        rotation: Some(b.rotation()),
    })
}
fn play(audio: &mut Option<NativeAudio>, name: &str, x: f32, y: f32, pitch: f32, volume: f32) {
    if name == "none" {
        return;
    }
    if let Some(audio) = audio {
        let id = audio.sound_id(name);
        audio.play_at(id, x, y, pitch, volume);
    }
}
fn add_loop(
    audio: &mut Option<NativeAudio>,
    sound: &mut SoundControl,
    name: &str,
    x: f32,
    y: f32,
    volume: f32,
) {
    if name == "none" {
        return;
    }
    if let Some(audio) = audio {
        let id = audio.sound_id(name);
        sound.add_loop(audio, id, x, y, volume, 1.0);
    }
}
