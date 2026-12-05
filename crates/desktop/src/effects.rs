// Source: core/src/mindustry/entities/Effect.java
// Source: core/src/mindustry/entities/comp/EffectStateComp.java
// Source: core/src/mindustry/audio/SoundControl.java
//! Visual event delivery from canonical simulation stores. Events with game or
//! network meaning are returned to their original queues, never consumed here.
use crate::audio_backend::NativeAudio;
use mindustry::{
    EntityId,
    ai::WaveSpawnEvent,
    arc::graphics::Color,
    audio::{SoundControl, SoundLoop},
    content::{Blocks, Fx, UnitTypes},
    core::{Logic, logic::effect_parent},
    entities::{
        combat_world::CombatEvent,
        comp::unit_comp::UnitEvent,
        effect::{
            BlockEffectData, EffectData, EffectSpawn, ItemEffectData, PayloadDepositData,
            PayloadEffectContent,
        },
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
        defense::{
            runtime::{DefenseBlock, DefenseEvent},
            turrets::turret::TurretEvent,
        },
        distribution::launch_runtime::LaunchEvent,
        payloads::update::PayloadEvent,
        power::runtime::PowerEvent,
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
    loops: BTreeMap<(u8, EntityId, usize), SoundLoop>,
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
        self.unsupported.clear();
        self.shakes.clear();
    }
    fn emit(&mut self, event: PendingEffect, logic: &mut Logic, view: Viewport, enabled: bool) {
        self.emit_in_world(
            event,
            &logic.world,
            &logic.units,
            &logic.combat,
            &mut logic.effects,
            view,
            enabled,
        );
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
        );
    }
    /// InputHandler.dropItem's visual effect; retain networking/gameplay events
    /// in the same canonical input queue for their own consumer.
    pub fn consume_input(
        &mut self,
        events: &mut Vec<mindustry::input::input_handler::InputEvent>,
        logic: &mut Logic,
        view: Viewport,
        enabled: bool,
    ) {
        for event in std::mem::take(events) {
            match event {
                mindustry::input::input_handler::InputEvent::DropItem {
                    item, x, y, angle, ..
                } => {
                    let mut e = PendingEffect::plain("dropItem", x, y, angle, Color::WHITE);
                    e.data = Some(Rc::new(ItemEffectData { item }));
                    self.emit(e, logic, view, enabled);
                }
                other => events.push(other),
            }
        }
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
                        self.shakes.push(CameraShake {
                            x: event.x,
                            y: event.y,
                            intensity: 2.0,
                            duration: 3.0,
                        });
                        self.emit(
                            PendingEffect::plain(
                                "producesmoke",
                                event.x,
                                event.y,
                                0.0,
                                Color::WHITE,
                            ),
                            logic,
                            view,
                            enabled,
                        );
                    }
                    if event.assembly {
                        let mut e = PendingEffect::plain(
                            "unitAssemble",
                            event.x,
                            event.y,
                            event.rotation - 90.0,
                            Color::WHITE,
                        );
                        e.data = Some(Rc::new(logic.units.unit_types[&event.unit_type].clone()));
                        self.emit(e, logic, view, enabled);
                    }
                }
                PayloadEvent::UnitAux(event) => {
                    use mindustry::world::blocks::units::UnitAuxEvent;
                    match event {
                        UnitAuxEvent::AssemblerDroneSpawned { x, y, .. } => self.emit(
                            PendingEffect::plain("spawn", x, y, 0.0, Color::WHITE),
                            logic,
                            view,
                            enabled,
                        ),
                        UnitAuxEvent::PayloadDeposited {
                            content,
                            x,
                            y,
                            rotation,
                            target,
                            pitch,
                            sound_x,
                            sound_y,
                            ..
                        } => {
                            self.emit(
                                PendingEffect::plain(
                                    "shootPayloadDriver",
                                    x,
                                    y,
                                    rotation,
                                    Color::WHITE,
                                ),
                                logic,
                                view,
                                enabled,
                            );
                            let item = match content {
                                mindustry::world::blocks::payloads::PayloadContent::Block(block) => {
                                    PayloadEffectContent::Block(block)
                                }
                                mindustry::world::blocks::payloads::PayloadContent::Unit(unit) => {
                                    PayloadEffectContent::UnitType(
                                        logic.units.unit_types[&unit].clone(),
                                    )
                                }
                                mindustry::world::blocks::payloads::PayloadContent::Other(_) => {
                                    unreachable!("Payload.content is a Block or UnitType")
                                }
                            };
                            let mut e = PendingEffect::plain(
                                "payloadDeposit",
                                x,
                                y,
                                rotation,
                                Color::WHITE,
                            );
                            e.data = Some(Rc::new(PayloadDepositData { target, item }));
                            self.emit(e, logic, view, enabled);
                            play(audio, "shootPayload", sound_x, sound_y, pitch, 1.0);
                        }
                    }
                }
                PayloadEvent::Extra(event) => {
                    use mindustry::world::blocks::payloads::{
                        extra_runtime::PayloadExtraEvent, payload_mass_driver::PayloadDriverEvent,
                    };
                    match event {
                        PayloadExtraEvent::Deconstruct { x, y, size } => self.emit(
                            PendingEffect::plain("breakBlock", x, y, size, Color::WHITE),
                            logic,
                            view,
                            enabled,
                        ),
                        PayloadExtraEvent::Driver(PayloadDriverEvent::Effect {
                            effect,
                            x,
                            y,
                            rotation,
                        }) => self.emit(
                            PendingEffect::plain(effect, x, y, rotation, Color::WHITE),
                            logic,
                            view,
                            enabled,
                        ),
                        PayloadExtraEvent::Driver(PayloadDriverEvent::Sound {
                            sound,
                            x,
                            y,
                            pitch,
                            volume,
                        }) => {
                            play(audio, &sound, x, y, pitch, volume);
                        }
                        PayloadExtraEvent::Driver(PayloadDriverEvent::Shake {
                            x,
                            y,
                            intensity,
                            duration,
                        }) => {
                            self.shakes.push(CameraShake {
                                x,
                                y,
                                intensity,
                                duration,
                            });
                        }
                        transfer @ PayloadExtraEvent::Driver(PayloadDriverEvent::Transfer(_)) => {
                            logic
                                .world
                                .payloads
                                .events
                                .push(PayloadEvent::Extra(transfer));
                        }
                    }
                }
                PayloadEvent::ProducedBlock {
                    block, x, y, size, ..
                } => {
                    let name = logic.world.resolve_block(&block).place_effect.clone();
                    self.emit(
                        PendingEffect::plain(name, x, y, size, Color::WHITE),
                        logic,
                        view,
                        enabled,
                    );
                }
                PayloadEvent::Deconstruct { block, x, y, size } => {
                    let name = logic.world.resolve_block(&block).break_effect.clone();
                    self.emit(
                        PendingEffect::plain(name, x, y, size, Color::WHITE),
                        logic,
                        view,
                        enabled,
                    );
                }
                PayloadEvent::Incinerate {
                    effect,
                    sound: name,
                    x,
                    y,
                    ..
                } => {
                    self.emit(
                        PendingEffect::plain(effect, x, y, 0.0, Color::WHITE),
                        logic,
                        view,
                        enabled,
                    );
                    play(audio, &name, x, y, 1.0, 1.0);
                }
                other => logic.world.payloads.events.push(other),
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
                    let tile = logic.world.resolve_tile(&tile);
                    let color = logic.world.resolve_block(&tile.block).map_color;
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
                CombatEvent::EffectItem {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    item,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.data = Some(Rc::new(ItemEffectData { item }));
                    self.emit(e, logic, view, enabled);
                }
                CombatEvent::SuppressionEffect {
                    x,
                    y,
                    color,
                    source,
                } => {
                    let mut e = PendingEffect::plain("regenSuppressSeek", x, y, 0.0, color);
                    e.data = Some(Rc::new(source));
                    self.emit(e, logic, view, enabled);
                }
                CombatEvent::EffectBlock {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    block,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.data = Some(Rc::new(BlockEffectData { block }));
                    self.emit(e, logic, view, enabled);
                }
                CombatEvent::EffectPosition {
                    name,
                    x,
                    y,
                    rotation,
                    color,
                    position,
                } => {
                    let mut e = PendingEffect::plain(name, x, y, rotation, color);
                    e.data = Some(Rc::new(position));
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
                CombatEvent::SoundGlobal {
                    name,
                    pitch,
                    volume,
                    pan,
                } => {
                    if let Some(audio) = audio {
                        let id = audio.sound_id(&name);
                        audio.play_sound(id, volume * audio.sfx_volume, pitch, pan, false, true);
                    }
                }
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
                    e.data = Some(Rc::new(BlockEffectData { block }));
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
                    e.data = data.map(|data| match data {
                        mindustry::entities::abilities::ShieldEffectData::Block(block) => {
                            Rc::new(BlockEffectData { block }) as EffectData
                        }
                        other => Rc::new(other) as EffectData,
                    });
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
                UnitEvent::WeaponSoundStop { unit, mount } => {
                    if let Some(mut sound) = self.loops.remove(&(0, unit, mount)) {
                        if let Some(audio) = audio {
                            sound.stop(audio);
                        }
                    }
                }
                other => logic.units.events.push(other),
            }
        }
        for event in std::mem::take(&mut logic.world.defense.events) {
            match event {
                DefenseEvent::ShieldBreak {
                    x,
                    y,
                    radius,
                    team,
                    block,
                } => {
                    let effect = {
                        let definition = logic.world.defense.blocks[&block.object_id()].borrow();
                        let DefenseBlock::Force(config) = &*definition else {
                            unreachable!("ShieldBreak event is emitted by ForceProjector");
                        };
                        config.shield_break_effect.clone()
                    };
                    let mut e = PendingEffect::plain(
                        effect,
                        x,
                        y,
                        radius,
                        mindustry::game::Team::get(team as i32).color,
                    );
                    e.data = Some(Rc::new(BlockEffectData { block }));
                    self.emit(e, logic, view, enabled);
                }
                DefenseEvent::Absorb { name, x, y } => self.emit(
                    PendingEffect::plain(name, x, y, 0.0, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                DefenseEvent::ForceShrink {
                    name,
                    x,
                    y,
                    radius,
                    team,
                } => self.emit(
                    PendingEffect::plain(
                        name,
                        x,
                        y,
                        radius,
                        mindustry::game::Team::get(team as i32).color,
                    ),
                    logic,
                    view,
                    enabled,
                ),
                DefenseEvent::ReactorSmoke { x, y } => self.emit(
                    PendingEffect::plain("reactorsmoke", x, y, 0.0, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                DefenseEvent::Sound {
                    name,
                    x,
                    y,
                    pitch,
                    volume,
                } => play(audio, &name, x, y, pitch, volume),
                other => logic.world.defense.events.push(other),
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
            let PuddleEvent::Effect {
                name,
                x,
                y,
                rotation,
                color,
            } = event;
            self.emit(
                PendingEffect::plain(name, x, y, rotation, color),
                logic,
                view,
                enabled,
            );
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
        for event in std::mem::take(&mut logic.world.logistics.launch_events) {
            match event {
                LaunchEvent::Sound { name, x, y, pitch } => play(audio, &name, x, y, pitch, 1.0),
                LaunchEvent::LaunchEffect { x, y } => self.emit(
                    PendingEffect::plain("launchPod", x, y, 0.0, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                LaunchEvent::Smoke { x, y, progress } => self.emit(
                    PendingEffect::plain("rocketSmoke", x, y, progress, Color::WHITE),
                    logic,
                    view,
                    enabled,
                ),
                LaunchEvent::Shake {
                    x,
                    y,
                    amount,
                    duration,
                } => self.shakes.push(CameraShake {
                    x,
                    y,
                    intensity: amount,
                    duration,
                }),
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
