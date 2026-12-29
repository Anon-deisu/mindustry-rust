// Source: core/src/mindustry/world/blocks/defense/turrets/BaseTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/ReloadTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/ItemTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/LiquidTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/PowerTurret.java
use super::{
    TurretBuild, TurretDefinition,
    point_defense_turret::{PointDefenseBuild, PointDefenseTurret},
    turret::{TurretEvent, TurretSpecialState, TurretTargetId},
};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rect, Vec2, geom::Geometry},
    },
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentRef, ContentType},
    entities::{
        BulletSpawn, CombatWorld, UnitWorld, pattern::Shot, predict::Predict, unit_sorts::UnitSort,
        units::weapon_mount::WeaponTargetRef,
    },
    world::{
        Block, Building, Definition,
        consumers::{ConsumerContext, ConsumptionState},
    },
};
use std::{
    cell::{Cell, Ref},
    collections::BTreeMap,
    io::{Read, Write},
};

#[derive(Default)]
pub struct TurretRuntime {
    pub base_blocks: BTreeMap<u64, Definition<super::BaseTurret>>,
    pub reload_blocks: BTreeMap<u64, Definition<super::ReloadTurret>>,
    pub standalone_states: BTreeMap<EntityId, StandaloneTurretBuild>,
    pub blocks: BTreeMap<u64, Definition<TurretDefinition>>,
    pub states: BTreeMap<EntityId, TurretBuild>,
    pub events: Vec<TurretEvent>,
    pub point_blocks: BTreeMap<u64, Definition<PointDefenseTurret>>,
    pub point_states: BTreeMap<EntityId, PointDefenseBuild>,
    pub tractor_blocks: BTreeMap<u64, Definition<super::TractorBeamTurret>>,
    pub tractor_states: BTreeMap<EntityId, super::TractorBeamBuild>,
}
/// These two concrete types inherit Building.updateTile and Building.write/read.
/// Neither owns ammunition, a control unit, nor a firing loop.
pub enum StandaloneTurretBuild {
    Base(super::BaseTurretBuild),
    Reload(super::ReloadTurretBuild),
}
impl StandaloneTurretBuild {
    pub fn base(&self) -> &super::BaseTurretBuild {
        match self {
            Self::Base(state) => state,
            Self::Reload(state) => &state.base,
        }
    }
    fn placed(&mut self, config: &super::BaseTurret) {
        match self {
            Self::Base(state) => state.placed(config),
            Self::Reload(state) => state.placed(config),
        }
    }
}
#[derive(Clone)]
pub struct TurretShotTask {
    pub building: crate::world::BuildingRef,
    pub barrel: i32,
    pub bullet: ContentId,
    pub shot: Shot,
}
pub fn payload_content(
    payload: &crate::world::blocks::payloads::Payload,
) -> crate::world::blocks::payloads::PayloadContent {
    use crate::world::blocks::payloads::{Payload, PayloadContent};
    match payload {
        Payload::Build(payload) => PayloadContent::Block(payload.build.block.clone()),
        Payload::Unit(payload) => PayloadContent::Unit(payload.unit.type_id),
    }
}
pub fn run_turret_shot(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    task: TurretShotTask,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
    with_building_ref(
        world,
        units,
        &task.building,
        |target, world, units| match target {
            BuildingRefTarget::Live(id) => {
                let mut building = world.buildings.remove(&id).unwrap();
                let config = world.defense.turrets.blocks[&building.block.object_id()].clone();
                let mut state = world.defense.turrets.states.remove(&id).unwrap();
                let previous = state.barrel_counter;
                state.barrel_counter = task.barrel;
                let cheating = frame.state.rules.teams.get(building.team).cheat;
                let result = state.fire_bullet(
                    &config,
                    &mut building,
                    task.bullet,
                    &task.shot,
                    world,
                    combat,
                    units,
                    frame,
                    cheating,
                    None,
                );
                if result.is_ok() {
                    state.barrel_counter = previous;
                }
                world.defense.turrets.events.append(&mut state.events);
                world.defense.turrets.states.insert(id, state);
                super::super::runtime::finish_building_update(world, building);
                result
            }
            BuildingRefTarget::Payload(payload) => {
                run_payload_turret_shot(world, units, combat, payload, &task, frame)
            }
        },
    )
}
pub fn run_payload_turret_shot(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    payload: &mut crate::world::blocks::payloads::BuildPayload,
    task: &TurretShotTask,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    let config = world.defense.turrets.blocks[&payload.build.block.object_id()].clone();
    let state = payload.defense.as_mut().unwrap().turret.as_mut().unwrap();
    let previous = state.barrel_counter;
    state.barrel_counter = task.barrel;
    let cheating = frame.state.rules.teams.get(payload.build.team).cheat;
    let result = state.fire_bullet(
        &config,
        &mut payload.build,
        task.bullet,
        &task.shot,
        world,
        combat,
        units,
        frame,
        cheating,
        None,
    );
    if result.is_ok() {
        state.barrel_counter = previous;
    }
    world.defense.turrets.events.append(&mut state.events);
    result
}
impl TurretRuntime {
    pub(crate) fn stop_sound_loop(&mut self, block: u64, object: u64) {
        if self.blocks.contains_key(&block) {
            self.events.push(TurretEvent::StopLoop { object });
        }
    }

    pub fn standalone(&self, block: &ContentRef) -> Option<Ref<'_, super::BaseTurret>> {
        let key = block.object_id();
        if let Some(config) = self.base_blocks.get(&key) {
            return Some(config.borrow());
        }
        self.reload_blocks
            .get(&key)
            .map(|config| Ref::map(config.borrow(), |reload| &reload.base))
    }
    pub fn base_config(&self, block: &ContentRef) -> Option<Ref<'_, super::BaseTurret>> {
        let key = block.object_id();
        if let Some(config) = self.blocks.get(&key) {
            return Some(Ref::map(config.borrow(), |turret| &turret.base.base));
        }
        if let Some(config) = self.point_blocks.get(&key) {
            return Some(Ref::map(config.borrow(), |point| &point.base.base));
        }
        if let Some(config) = self.tractor_blocks.get(&key) {
            return Some(Ref::map(config.borrow(), |tractor| &tractor.base));
        }
        self.standalone(block)
    }
    pub fn base_state(&self, id: EntityId) -> Option<&super::BaseTurretBuild> {
        self.states
            .get(&id)
            .map(|state| &state.base.base)
            .or_else(|| self.point_states.get(&id).map(|state| &state.base.base))
            .or_else(|| self.tractor_states.get(&id).map(|state| &state.base))
            .or_else(|| self.standalone_states.get(&id).map(StandaloneTurretBuild::base))
    }
    pub(crate) fn new_standalone(&self, key: u64) -> Option<StandaloneTurretBuild> {
        if self.base_blocks.contains_key(&key) {
            Some(StandaloneTurretBuild::Base(super::BaseTurretBuild::default()))
        } else if self.reload_blocks.contains_key(&key) {
            Some(StandaloneTurretBuild::Reload(super::ReloadTurretBuild::default()))
        } else {
            None
        }
    }
    pub fn can_control(&self, block: &ContentRef) -> Option<bool> {
        self.blocks
            .get(&block.object_id())
            .map(|config| config.borrow().player_controllable)
    }
    pub fn control_unit_ref(
        world: &mut World,
        units: &mut UnitWorld,
        reference: &crate::world::building_ref::BuildingRef,
    ) -> crate::entities::unit_ref::UnitRef {
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
        with_building_ref(world, units, reference, |target, world, units| {
            let id = match target {
                BuildingRefTarget::Live(id) => Self::control_unit(
                    world,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    id,
                ),
                BuildingRefTarget::Payload(payload) => {
                    let state = payload.defense.as_ref().unwrap().turret.as_ref().unwrap();
                    state.sync_control_unit(
                        &payload.build,
                        world,
                        &mut crate::entities::UnitCombatAccess::new(units),
                    )
                }
            };
            units.block_units[&id].unit.unit_ref()
        })
    }
    pub fn control_unit_ref_with_detached(
        world: &mut World,
        units: &mut UnitWorld,
        reference: &crate::world::building_ref::BuildingRef,
        detached_unit: Option<&mut crate::entities::Unit>,
        detached_building: Option<&mut Building>,
    ) -> crate::entities::unit_ref::UnitRef {
        if let Some(building) =
            detached_building.filter(|building| building.reference == *reference)
        {
            let id = if let Some(state) = world.defense.turrets.states.get(&building.id) {
                state.control_unit_id
            } else {
                units
                    .block_units
                    .iter()
                    .find_map(|(&id, proxy)| (proxy.tile.as_ref() == Some(reference)).then_some(id))
                    .unwrap()
            };
            let proxy = units.block_units.get_mut(&id).unwrap();
            proxy.tile(building, world.resolve_block(&building.block));
            proxy.unit.team = building.team;
            proxy.unit.dead = building.dead;
            proxy.unit.added = !building.dead
                && world
                    .tile_at(building.tile)
                    .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference));
            return proxy.unit.unit_ref();
        }
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref_detached};
        with_building_ref_detached(
            world,
            units,
            reference,
            detached_unit,
            |target, world, units, _detached| {
                let id = match target {
                    BuildingRefTarget::Live(id) => Self::control_unit(
                        world,
                        &mut crate::entities::UnitCombatAccess::new(units),
                        id,
                    ),
                    BuildingRefTarget::Payload(payload) => {
                        let state = payload.defense.as_ref().unwrap().turret.as_ref().unwrap();
                        state.sync_control_unit(
                            &payload.build,
                            world,
                            &mut crate::entities::UnitCombatAccess::new(units),
                        )
                    }
                };
                units.block_units[&id].unit.unit_ref()
            },
        )
    }
    pub fn is_control_block(&self, block: &ContentRef) -> bool {
        self.blocks.contains_key(&block.object_id())
    }
    pub fn estimate_dps(
        &mut self,
        building: &Building,
        combat: &CombatWorld,
        cheating: bool,
        unit_dps: &dyn Fn(ContentId) -> f32,
    ) -> Option<f32> {
        if self.standalone_states.contains_key(&building.id) {
            return Some(0.0);
        }
        let config = &*self.blocks.get(&building.block.object_id())?.borrow();
        let state = self.states.get_mut(&building.id).unwrap();
        if !state.has_ammo(config, building, combat, cheating) {
            return Some(0.0);
        }
        if let TurretDefinition::Continuous(config) = config {
            return Some(config.estimate_dps(&combat.bullet_types, true));
        }
        if let TurretDefinition::ContinuousLiquid(config) = config {
            return Some(config.continuous.estimate_dps(&combat.bullet_types, true));
        }
        let dps = state.peek_ammo(config, building).map_or(0.0, |id| {
            crate::entities::bullet::BulletDefinition::estimate_dps(
                id,
                &combat.bullet_types,
                unit_dps,
            )
        });
        Some(
            config.shoot.base().shots as f32 / config.reload
                * 60.0
                * dps
                * building.potential_efficiency
                * building.time_scale,
        )
    }
    pub fn build_rotation(&self, id: EntityId, building: &Building) -> Option<f32> {
        if let Some(state) = self.standalone_states.get(&id) {
            return Some(state.base().build_rotation());
        }
        self.states
            .get(&id)
            .map(|state| crate::world::blocks::rot_block::RotBlock::build_rotation(state, building))
            .or_else(|| {
                self.point_states.get(&id).map(|state| {
                    crate::world::blocks::rot_block::RotBlock::build_rotation(state, building)
                })
            })
            .or_else(|| {
                self.tractor_states.get(&id).map(|state| {
                    crate::world::blocks::rot_block::RotBlock::build_rotation(state, building)
                })
            })
    }
    /// Rebind derived definition lookup tables after content patches; loaded ammo amounts are unchanged.
    pub fn refresh_ammo_multipliers(
        &mut self,
        bullets: &[crate::entities::bullet::BulletDefinition],
        blocks: &crate::world::BlockStore,
    ) {
        for definition in self.blocks.values() {
            // Unapplied patch blocks retain their bodies, but not live ammo IDs.
            if blocks.resolve(definition.content_ref()).content.removed {
                continue;
            }
            use crate::world::consumers::consume_turret_ammo::{ammo_multipliers, refresh_ammo_filter};
            let mut config = definition.borrow_mut();
            let multipliers = match &mut *config {
                TurretDefinition::Item(item) => {
                    item.ammo_multipliers = ammo_multipliers(&item.ammo_types, bullets);
                    &item.ammo_multipliers
                }
                TurretDefinition::Liquid(liquid) => {
                    liquid.ammo_multipliers = ammo_multipliers(&liquid.ammo_types, bullets);
                    &liquid.ammo_multipliers
                }
                TurretDefinition::ContinuousLiquid(liquid) => {
                    liquid.ammo_multipliers = ammo_multipliers(&liquid.ammo_types, bullets);
                    &liquid.ammo_multipliers
                }
                _ => continue,
            };
            refresh_ammo_filter(blocks.resolve(definition.content_ref()), multipliers);
        }
    }
    pub fn control_unit(
        world: &World,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        building_id: EntityId,
    ) -> EntityId {
        let building = &world.buildings[&building_id];
        world.defense.turrets.states[&building_id].sync_control_unit(building, world, units)
    }
    pub fn control_shoot_target(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &CombatWorld,
        rules: &crate::game::Rules,
        reference: &crate::world::BuildingRef,
        target: Option<WeaponTargetRef>,
        shooting: f64,
        delta: f32,
    ) -> bool {
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
        with_building_ref(world, units, reference, |receiver, world, units| {
            match receiver {
                BuildingRefTarget::Live(id) => {
                    let building = &world.buildings[&id];
                    let Some(definition) = world
                        .defense
                        .turrets
                        .blocks
                        .get(&building.block.object_id())
                        .cloned()
                    else {
                        return false;
                    };
                    let mut state = world.defense.turrets.states.remove(&id).unwrap();
                    Self::control_shoot_target_state(
                        world,
                        units,
                        combat,
                        rules,
                        building,
                        &definition.borrow(),
                        &mut state,
                        target.as_ref(),
                        shooting,
                        delta,
                    );
                    world.defense.turrets.states.insert(id, state);
                }
                BuildingRefTarget::Payload(payload) => {
                    let building = &payload.build;
                    let Some(definition) = world
                        .defense
                        .turrets
                        .blocks
                        .get(&building.block.object_id())
                    else {
                        return false;
                    };
                    let state = payload.defense.as_mut().unwrap().turret.as_mut().unwrap();
                    Self::control_shoot_target_state(
                        world,
                        units,
                        combat,
                        rules,
                        building,
                        &definition.borrow(),
                        state,
                        target.as_ref(),
                        shooting,
                        delta,
                    );
                }
            }
            true
        })
    }
    fn control_shoot_target_state(
        world: &World,
        units: &UnitWorld,
        combat: &CombatWorld,
        rules: &crate::game::Rules,
        building: &Building,
        config: &TurretDefinition,
        state: &mut TurretBuild,
        target: Option<&WeaponTargetRef>,
        shooting: f64,
        delta: f32,
    ) {
        if !state.begin_logic_shoot(units, shooting) {
            return;
        }
        let cheating = rules.teams.get(building.team).cheat;
        let bullet = if target.is_some() && state.has_ammo(config, building, combat, cheating) {
            Some(state.peek_ammo(config, building).unwrap())
        } else {
            None
        };
        if let Some((target, bullet)) = target.zip(bullet) {
            // Original control first gates player/ammo, then targetPosition
            // reads the same supplied object. No lookup occurs on gated paths.
            let target =
                entity_target_snapshot(target, world, units, combat, None, Some(building), None);
            let speed = combat.bullet_types[bullet as usize].speed;
            state.aim_at(config, building, target, speed, delta);
        }
    }
    pub fn sense(&self, building: &Building, sensor: crate::logic::LAccess) -> Option<f64> {
        let config = &*self.blocks.get(&building.block.object_id())?.borrow();
        let state = &self.states[&building.id];
        Self::sense_state(config, building, state, sensor)
    }
    pub fn sense_state(
        config: &TurretDefinition,
        building: &Building,
        state: &TurretBuild,
        sensor: crate::logic::LAccess,
    ) -> Option<f64> {
        use crate::logic::LAccess;
        Some(match sensor {
            LAccess::Ammo => match config {
                TurretDefinition::Power(config) => config.ammo_fraction(building) as f64,
                TurretDefinition::Laser(config) => config.ammo_fraction(building) as f64,
                _ => state.total_ammo as f64,
            },
            LAccess::AmmoCapacity => {
                if matches!(
                    config,
                    TurretDefinition::Power(_) | TurretDefinition::Laser(_)
                ) {
                    1.0
                } else {
                    config.max_ammo as f64
                }
            }
            LAccess::Heat
                if matches!(
                    config,
                    TurretDefinition::Power(_) | TurretDefinition::Laser(_)
                ) =>
            {
                if config.heat_requirement > 0.0 {
                    state.heat_req as f64
                } else {
                    f64::NAN
                }
            }
            LAccess::Rotation => state.rotation as f64,
            LAccess::ShootX => (state.target_pos.x / 8.0) as f64,
            LAccess::ShootY => (state.target_pos.y / 8.0) as f64,
            LAccess::Shooting => {
                if state.is_shooting {
                    1.0
                } else {
                    0.0
                }
            }
            LAccess::Progress => state.progress(config) as f64,
            _ => return None,
        })
    }
    pub fn ammo_content(&self, building: &Building) -> Option<crate::logic::LogicObject> {
        let config = &*self.blocks.get(&building.block.object_id())?.borrow();
        let state = &self.states[&building.id];
        Self::ammo_content_state(config, building, state)
    }
    pub fn ammo_content_state(
        config: &TurretDefinition,
        building: &Building,
        state: &TurretBuild,
    ) -> Option<crate::logic::LogicObject> {
        use crate::logic::LogicObject;
        // currentAmmoType reads senseObject, not the drawer's getAmmoContent.
        match config {
            TurretDefinition::Item(_) => state.current_item().map(|id| LogicObject::Content {
                kind: ContentType::Item as u8,
                id,
            }),
            TurretDefinition::Liquid(_) | TurretDefinition::ContinuousLiquid(_) => {
                Some(LogicObject::Content {
                    kind: ContentType::Liquid as u8,
                    id: building.liquids.as_ref().unwrap().current(),
                })
            }
            _ => None,
        }
    }
    pub fn draw_building(
        world: &World,
        building: &Building,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut crate::graphics::draw::DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::lod::Lod,
    ) -> bool {
        if let Some(config) = world
            .defense
            .turrets
            .tractor_blocks
            .get(&building.block.object_id())
        {
            world.defense.turrets.tractor_states[&building.id].draw(
                world.resolve_block(&building.block),
                &config.borrow(),
                building,
                regions,
                draw,
                &lod,
                world.time,
                false,
            );
            return true;
        }
        if let Some(config) = world
            .defense
            .turrets
            .point_blocks
            .get(&building.block.object_id())
        {
            world.defense.turrets.point_states[&building.id].draw(
                world.resolve_block(&building.block),
                &config.borrow(),
                building,
                regions,
                draw,
            );
            return true;
        }
        let Some(config) = world
            .defense
            .turrets
            .blocks
            .get(&building.block.object_id())
        else {
            return false;
        };
        let state = &world.defense.turrets.states[&building.id];
        Self::draw_turret_fields(
            world,
            building,
            &config.borrow(),
            state,
            regions,
            draw,
            random,
            lod,
        );
        true
    }
    pub fn draw_turret_fields(
        world: &World,
        building: &Building,
        config: &TurretDefinition,
        state: &TurretBuild,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut crate::graphics::draw::DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::lod::Lod,
    ) {
        config.drawer.draw_with_turret(
            &crate::world::draw::DrawContext {
                warmup: state.shoot_warmup,
                progress: state.progress(config),
                draw_rotation: state.rotation - 90.0,
                ..crate::world::draw::DrawContext::new(world, building, lod)
            },
            config,
            state,
            regions,
            draw,
            random,
        );
    }
    pub fn register(&mut self, reference: &ContentRef, definition: TurretDefinition) {
        self.blocks.insert(
            reference.object_id(),
            Definition::new(reference.clone(), definition),
        );
    }
    pub fn register_base(&mut self, reference: &ContentRef, definition: super::BaseTurret) {
        self.base_blocks.insert(
            reference.object_id(),
            Definition::new(reference.clone(), definition),
        );
    }
    pub fn register_reload(&mut self, reference: &ContentRef, definition: super::ReloadTurret) {
        self.reload_blocks.insert(
            reference.object_id(),
            Definition::new(reference.clone(), definition),
        );
    }
    pub fn register_point(&mut self, reference: &ContentRef, definition: PointDefenseTurret) {
        self.point_blocks.insert(
            reference.object_id(),
            Definition::new(reference.clone(), definition),
        );
    }
    pub fn register_tractor(
        &mut self,
        reference: &ContentRef,
        definition: super::TractorBeamTurret,
    ) {
        self.tractor_blocks.insert(
            reference.object_id(),
            Definition::new(reference.clone(), definition),
        );
    }
    pub fn handles(&self, block: &ContentRef) -> bool {
        self.blocks.contains_key(&block.object_id())
            || self.point_blocks.contains_key(&block.object_id())
            || self.tractor_blocks.contains_key(&block.object_id())
            || self.base_blocks.contains_key(&block.object_id())
            || self.reload_blocks.contains_key(&block.object_id())
    }
    pub fn remove(&mut self, id: EntityId) {
        self.standalone_states.remove(&id);
        self.states.remove(&id);
        self.point_states.remove(&id);
        self.tractor_states.remove(&id);
    }
    pub fn initialize_new_state(&mut self, building: &Building, block: &Block) {
        let object_id = building.block.object_id();
        if self.tractor_blocks.contains_key(&object_id) {
            self.tractor_states
                .insert(building.id, super::TractorBeamBuild::default());
        } else if self.point_blocks.contains_key(&object_id) {
            self.point_states
                .insert(building.id, PointDefenseBuild::default());
        } else if let Some(definition) = self.blocks.get(&object_id) {
            self.states
                .insert(building.id, TurretBuild::new(&definition.borrow(), block));
        } else if let Some(state) = self.new_standalone(object_id) {
            self.standalone_states.insert(building.id, state);
        }
    }
    /// Subclass continuation after the original Building.placed callback.
    pub fn placed_ref(
        world: &mut World,
        reference: &crate::world::BuildingRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) {
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref_detached};
        with_building_ref_detached(
            world,
            access.world,
            reference,
            detached_unit,
            |target, world, _, _| match target {
                BuildingRefTarget::Live(id) => {
                    let building = &world.buildings[&id];
                    world.defense.turrets.placed(building);
                }
                BuildingRefTarget::Payload(payload) => {
                    let block = &payload.build.block;
                    let runtime = &world.defense.turrets;
                    if let Some(config) = runtime.standalone(block) {
                        payload
                            .defense
                            .as_mut()
                            .unwrap()
                            .standalone
                            .as_mut()
                            .unwrap()
                            .placed(&config);
                    } else if let Some(config) = runtime.tractor_blocks.get(&block.object_id()) {
                        payload
                            .defense
                            .as_mut()
                            .unwrap()
                            .tractor
                            .as_mut()
                            .unwrap()
                            .base
                            .placed(&config.borrow().base);
                    } else if let Some(config) = runtime.point_blocks.get(&block.object_id()) {
                        payload
                            .defense
                            .as_mut()
                            .unwrap()
                            .point
                            .as_mut()
                            .unwrap()
                            .base
                            .base
                            .placed(&config.borrow().base.base);
                    } else if let Some(definition) = runtime.blocks.get(&block.object_id()) {
                        let config = &*definition.borrow();
                        let state = payload.defense.as_mut().unwrap().turret.as_mut().unwrap();
                        state.activation_timer = config.activation_time;
                        if matches!(config, TurretDefinition::Laser(_)) {
                            state.reload_counter = config.reload;
                        }
                    }
                }
            },
        );
    }
    /// Turret.placeEnded is a Block callback: rotate belongs to the requested
    /// definition, while rotation comes from the actual original Tile occupant.
    pub fn place_ended_ref(
        world: &mut World,
        requested_block: &ContentRef,
        tile: &crate::world::TileRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) {
        if !world
            .defense
            .turrets
            .blocks
            .contains_key(&requested_block.object_id())
        {
            return;
        }
        if !world.resolve_block(requested_block).rotate {
            return;
        }
        let Some(reference) = world.resolve_tile(tile).build.clone() else {
            return;
        };
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref_detached};
        with_building_ref_detached(
            world,
            access.world,
            &reference,
            detached_unit,
            |target, world, _, _| match target {
                BuildingRefTarget::Live(id) => {
                    if let Some(state) = world.defense.turrets.states.get_mut(&id) {
                        state.rotation = world.buildings[&id].rotation as f32 * 90.0;
                    }
                }
                BuildingRefTarget::Payload(payload) => {
                    if let Some(state) = payload
                        .defense
                        .as_mut()
                        .and_then(|state| state.turret.as_mut())
                    {
                        state.rotation = payload.build.rotation as f32 * 90.0;
                    }
                }
            },
        );
    }
    pub fn placed(&mut self, building: &Building) {
        if let Some(state) = self.standalone_states.get_mut(&building.id) {
            let key = building.block.object_id();
            match state {
                StandaloneTurretBuild::Base(base) => base.placed(&self.base_blocks[&key].borrow()),
                StandaloneTurretBuild::Reload(reload) => {
                    reload.placed(&self.reload_blocks[&key].borrow().base);
                }
            }
            return;
        }
        if let Some(config) = self.tractor_blocks.get(&building.block.object_id()) {
            self.tractor_states
                .get_mut(&building.id)
                .unwrap()
                .base
                .placed(&config.borrow().base);
            return;
        }
        if let Some(config) = self.point_blocks.get(&building.block.object_id()) {
            self.point_states
                .get_mut(&building.id)
                .unwrap()
                .base
                .base
                .placed(&config.borrow().base.base);
        } else if let Some(definition) = self.blocks.get(&building.block.object_id()) {
            let config = &*definition.borrow();
            self.states.get_mut(&building.id).unwrap().activation_timer = config.activation_time;
            if matches!(config, TurretDefinition::Laser(_)) {
                self.states.get_mut(&building.id).unwrap().reload_counter = config.reload;
            }
        }
    }
    pub fn place_ended(&mut self, building: &Building, block: &Block) {
        if self.blocks.contains_key(&building.block.object_id()) && block.rotate {
            self.states.get_mut(&building.id).unwrap().rotation = building.rotation as f32 * 90.0;
        }
    }
    pub fn accept_item(&self, building: &Building, item: ContentId) -> Option<bool> {
        let config = &*self.blocks.get(&building.block.object_id())?.borrow();
        Some(match config {
            TurretDefinition::Item(config) => config.accept_item(&self.states[&building.id], item),
            TurretDefinition::Liquid(_) | TurretDefinition::ContinuousLiquid(_) => false,
            _ => return None,
        })
    }
    pub fn range(
        &self,
        building: &Building,
        bullets: &[crate::entities::bullet::BulletDefinition],
    ) -> Option<f32> {
        if let Some(config) = self.blocks.get(&building.block.object_id()) {
            return Some(self.states[&building.id].range(&config.borrow(), building, bullets));
        }
        self.base_config(&building.block).map(|config| config.range)
    }
    /// ItemTurretBuild.onProximityAdded seeds a cheating turret once, via the
    /// same synchronous item callbacks as a transfer, never in updateTile.
    pub(crate) fn item_proximity_added(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
    ) -> std::io::Result<()> {
        let building = world.resolve_building_ref(access.world, reference, None);
        let Some(definition) = world.defense.turrets.blocks.get(&building.block.object_id()) else {
            return Ok(());
        };
        let item = {
            let config = definition.borrow();
            let TurretDefinition::Item(turret) = &*config else {
                return Ok(());
            };
            let cheating = frame.state.rules.teams.get(building.team).cheat;
            let state = if world
                .buildings
                .get(&building.id)
                .is_some_and(|live| live.reference == *reference)
            {
                &world.defense.turrets.states[&building.id]
            } else {
                let payload = world
                    .building_ref_parts(access.world)
                    .find_payload(reference)
                    .unwrap();
                payload.defense.as_ref().unwrap().turret.as_ref().unwrap()
            };
            if state.has_ammo(&config, building, combat, cheating) || !cheating {
                return Ok(());
            }
            turret.ammo_types.first().map(|&(item, _)| item)
        };
        if let Some(item) = item {
            crate::world::blocks::distribution::transfer_refs::handle_item_ref(
                world, combat, access, frame, reference, reference, item, None, None,
            )?;
        }
        Ok(())
    }
    pub fn handle_item(&mut self, building: &Building, item: ContentId, pyratite: bool) -> bool {
        let Some(definition) = self.blocks.get(&building.block.object_id()) else {
            return false;
        };
        let config = &*definition.borrow();
        let TurretDefinition::Item(config) = config else {
            return false;
        };
        let state = self.states.get_mut(&building.id).unwrap();
        config.handle_item(state, item, pyratite);
        true
    }
    pub fn accept_stack(&self, building: &Building, item: ContentId, amount: i32) -> Option<i32> {
        let config = &*self.blocks.get(&building.block.object_id())?.borrow();
        Some(match config {
            TurretDefinition::Item(config) => {
                config.accept_stack(&self.states[&building.id], item, amount)
            }
            _ => return None,
        })
    }
    pub fn accept_liquid(&self, building: &Building, liquid: ContentId) -> Option<bool> {
        match &*self.blocks.get(&building.block.object_id())?.borrow() {
            TurretDefinition::Liquid(config) => Some(config.accept_liquid(building, liquid)),
            TurretDefinition::ContinuousLiquid(config) => {
                Some(config.accept_liquid(building, liquid))
            }
            _ => None,
        }
    }
    pub fn handle_liquid(
        &mut self,
        building: &mut Building,
        liquid: ContentId,
        amount: f32,
    ) -> bool {
        let Some(definition) = self.blocks.get(&building.block.object_id()) else {
            return false;
        };
        let config = &*definition.borrow();
        if config.coolant.is_some() && building.liquids.as_ref().unwrap().current_amount() <= 0.001
        {
            self.events.push(TurretEvent::Trigger("turretCool".into()));
        }
        building.handle_liquid(liquid, amount);
        true
    }
    pub fn accept_payload(
        &self,
        building: &Building,
        payload: &crate::world::blocks::payloads::Payload,
    ) -> Option<bool> {
        let config = &*self.blocks.get(&building.block.object_id())?.borrow();
        let TurretDefinition::PayloadAmmo(config) = config else {
            return None;
        };
        let TurretSpecialState::PayloadAmmo(state) = &self.states[&building.id].special else {
            unreachable!()
        };
        Some(state.accept_payload(config, &payload_content(payload)))
    }
    pub fn handle_payload(
        &mut self,
        building: &Building,
        payload: &crate::world::blocks::payloads::Payload,
    ) -> bool {
        if !matches!(
            self.blocks
                .get(&building.block.object_id())
                .map(Definition::borrow)
                .as_deref(),
            Some(TurretDefinition::PayloadAmmo(_))
        ) {
            return false;
        }
        let TurretSpecialState::PayloadAmmo(state) =
            &mut self.states.get_mut(&building.id).unwrap().special
        else {
            unreachable!()
        };
        state.handle_payload(payload_content(payload));
        true
    }
    pub fn get_payloads(&self, building: &Building) -> Option<&crate::type_::PayloadSeq> {
        let state = self.states.get(&building.id)?;
        Self::get_payloads_state(state)
    }
    pub fn get_payloads_state(state: &TurretBuild) -> Option<&crate::type_::PayloadSeq> {
        if let TurretSpecialState::PayloadAmmo(state) = &state.special {
            Some(&state.payloads)
        } else {
            None
        }
    }
    pub fn read_state<R: Read>(
        &mut self,
        id: EntityId,
        block: &Block,
        input: &mut R,
        revision: i8,
        resolve_payload: impl FnMut(
            ContentType,
            ContentId,
        ) -> Option<crate::world::blocks::payloads::PayloadContent>,
    ) -> std::io::Result<bool> {
        self.read_state_mapped(id, block, input, revision, Some, resolve_payload)
    }
    pub fn read_state_mapped<R: Read>(
        &mut self,
        id: EntityId,
        block: &Block,
        input: &mut R,
        revision: i8,
        resolve_item: impl FnMut(ContentId) -> Option<ContentId>,
        resolve_payload: impl FnMut(
            ContentType,
            ContentId,
        ) -> Option<crate::world::blocks::payloads::PayloadContent>,
    ) -> std::io::Result<bool> {
        let object_id = block.reference().object_id();
        if let Some(state) = self.new_standalone(object_id) {
            self.standalone_states.entry(id).or_insert(state);
            return Ok(true);
        }
        if self.tractor_blocks.contains_key(&object_id) {
            self.tractor_states
                .entry(id)
                .or_default()
                .read_state(input)?;
            return Ok(true);
        }
        if self.point_blocks.contains_key(&object_id) {
            self.point_states.entry(id).or_default().read_state(input)?;
            return Ok(true);
        }
        let Some(definition) = self.blocks.get(&object_id) else {
            return Ok(false);
        };
        let config = &*definition.borrow();
        let state = self
            .states
            .entry(id)
            .or_insert_with(|| TurretBuild::new(config, block));
        state.read_state_mapped(config, input, revision, resolve_item, resolve_payload)?;
        Ok(true)
    }
    pub fn write_state<W: Write>(
        &self,
        building: &Building,
        output: &mut W,
    ) -> std::io::Result<bool> {
        let id = building.id;
        if self.standalone_states.contains_key(&id) {
            return Ok(true);
        }
        if let Some(state) = self.tractor_states.get(&id) {
            state.write_state(output)?;
            return Ok(true);
        }
        if let Some(state) = self.point_states.get(&id) {
            state.write_state(output)?;
            return Ok(true);
        }
        let Some(definition) = self.blocks.get(&building.block.object_id()) else {
            return Ok(false);
        };
        self.states[&id].write_state(&definition.borrow(), output)?;
        Ok(true)
    }
    pub fn version(&self, block: &ContentRef) -> Option<i8> {
        if self.point_blocks.contains_key(&block.object_id())
            || self.tractor_blocks.contains_key(&block.object_id())
            || self.base_blocks.contains_key(&block.object_id())
            || self.reload_blocks.contains_key(&block.object_id())
        {
            return Some(0);
        }
        self.blocks.get(&block.object_id()).map(|definition| {
            let config = &*definition.borrow();
            if matches!(config, TurretDefinition::Item(_)) {
                2
            } else if matches!(
                config,
                TurretDefinition::Continuous(_) | TurretDefinition::ContinuousLiquid(_)
            ) {
                3
            } else {
                1
            }
        })
    }
    pub fn remap_item_ids(&mut self, id: EntityId, mapping: &BTreeMap<ContentId, ContentId>) {
        if let Some(state) = self.states.get_mut(&id) {
            for entry in state.ammo.get_mut() {
                entry.item = mapping[&entry.item];
            }
        }
    }
    pub fn update_one_world(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        delta: f32,
    ) -> std::io::Result<()> {
        if world.buildings[&id].sleeping {
            return Ok(());
        }
        let mut building = world.buildings.remove(&id).unwrap();
        let mut state = world.defense.detach_payload_state(id);
        let result = Self::update_detached(
            world, combat, units, frame, &mut building, &mut state, delta, None,
        );
        world.defense.restore_payload_state(id, state);
        super::super::runtime::finish_building_update(world, building);
        result
    }

    /// The same concrete subclass fields move with a carried turret. A payload
    /// updates in place, without entering the world's building or update groups.
    pub(crate) fn update_detached(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        building: &mut Building,
        state: &mut super::super::runtime::DefensePayloadState,
        delta: f32,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        if let Some(turret) = &mut state.turret {
            return Self::update_turret(
                world, combat, units, frame, building, turret, delta, detached_unit,
            );
        }

        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(building);
        consumption.should_consume = state.should_consume(world, units, building);
        consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
        let block = world.resolve_block(&building.block);
        if let Some(pass) = building.update_consumption(
            block,
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        ) {
            pass.finish(
                world,
                combat,
                &mut crate::entities::UnitCombatAccess::new(units),
                frame,
                detached_unit.as_deref_mut(),
                Some(building),
            )?;
        }
        if !building.enabled && world.resolve_block(&building.block).no_update_disabled {
            return Ok(());
        }
        Self::update_tile_detached(
            world, combat, units, frame, building, state, delta, detached_unit,
        )
    }

    pub(crate) fn update_tile_detached(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        building: &mut Building,
        state: &mut super::super::runtime::DefensePayloadState,
        delta: f32,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        if let Some(turret) = &mut state.turret {
            let definition = world.defense.turrets.blocks[&building.block.object_id()].clone();
            let cheating = frame.state.rules.teams.get(building.team).cheat;
            return Self::run_turret_tile(
                world, combat, units, frame, building, turret, &definition, delta, cheating,
                detached_unit,
            );
        }
        if state.standalone.is_some() {
            return Ok(());
        }
        let mut events = Vec::new();
        let key = building.block.object_id();
        let result = if let Some(point) = &mut state.point {
            let config = world.defense.turrets.point_blocks[&key].clone();
            point.update_tile(
                &config, building, world, combat, units, frame, delta, &mut events, detached_unit,
            )
        } else {
            let config = world.defense.turrets.tractor_blocks[&key].clone();
            state.tractor.as_mut().unwrap().update_tile(
                &config, building, world, combat, units, frame, delta, &mut events, detached_unit,
            )
        };
        world.defense.turrets.events.append(&mut events);
        result
    }

    fn update_turret(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        building: &mut Building,
        state: &mut TurretBuild,
        delta: f32,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let definition = world.defense.turrets.blocks[&building.block.object_id()].clone();
        let config_guard = definition.borrow();
        let config = &*config_guard;
        let cheating = frame.state.rules.teams.get(building.team).cheat;
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(building);
        consumption.should_consume = state.should_consume(config, building);
        consumption.cheating = cheating;
        let content = ConsumerContext {
            items: &world.items,
            liquids: &world.liquids,
        };
        let mut inputs = crate::world::consumers::ConsumptionInputs::default();
        if let TurretSpecialState::PayloadAmmo(payload) = &state.special {
            inputs.payload_inventory = Some(payload.payloads.clone());
            consumption.turret_ammo_ready = payload.payloads.any();
        } else if matches!(config, TurretDefinition::Item(_)) {
            consumption.turret_ammo_ready = state
                .ammo
                .borrow()
                .last()
                .is_some_and(|entry| entry.amount >= config.ammo_per_shot || cheating);
        }
        let pass = building.update_consumption_inputs_with_multiplier(
            world.resolve_block(&building.block),
            delta,
            consumption,
            content,
            inputs,
            None,
            |building| {
                // TurretBuild.updateEfficiencyMultiplier leaves optionalEfficiency unchanged.
                if config.heat_requirement > 0.0 {
                    building.efficiency *= Mathf::min(
                        Mathf::max(
                            state.heat_req / config.heat_requirement,
                            if cheating { 1.0 } else { 0.0 },
                        ),
                        config.max_heat_efficiency,
                    );
                }
            },
        );
        drop(config_guard);
        if let Some(pass) = pass {
            pass.finish(
                world,
                combat,
                &mut crate::entities::UnitCombatAccess::new(units),
                frame,
                detached_unit.as_deref_mut(),
                Some(building),
            )?;
        }
        if !building.enabled && world.resolve_block(&building.block).no_update_disabled {
            world.defense.turrets.events.append(&mut state.events);
            return Ok(());
        }
        Self::run_turret_tile(
            world, combat, units, frame, building, state, &definition, delta, cheating,
            detached_unit,
        )
    }

    fn run_turret_tile(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        building: &mut Building,
        state: &mut TurretBuild,
        definition: &Definition<TurretDefinition>,
        delta: f32,
        cheating: bool,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let mut context = TurretContext {
            detached_unit,
            world,
            combat,
            units,
            frame,
            delta,
            cheating,
        };

        let result = state
            .update_tile(definition, building, &mut context)
            .map(|()| state.update_special(definition, building, &mut context));
        context
            .world
            .defense
            .turrets
            .events
            .append(&mut state.events);
        result
    }
}

struct TurretContext<'a, 'frame, 'services> {
    detached_unit: Option<&'a mut crate::entities::Unit>,
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    units: &'a mut UnitWorld,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    delta: f32,
    cheating: bool,
}

/// Matches UnitComp.inFogTo: large units remain targetable when any of their
/// eight edge samples is visible. Checking only the center hides large units
/// too aggressively near fog boundaries.
pub(super) fn unit_in_fog(
    unit: &crate::entities::Unit,
    viewer: TeamId,
    fog: &crate::game::fog_control::FogControl,
    rules: &crate::game::Rules,
    campaign: bool,
) -> bool {
    if unit.team == viewer || !rules.fog {
        return false;
    }
    let visible = |x: f32, y: f32| fog.is_visible(Some(viewer), x, y, rules, campaign);
    if unit.hit_size <= 16.0 {
        !visible(unit.x, unit.y)
    } else {
        let translation = unit.hit_size / 2.0;
        !Geometry::D8.iter().any(|point| {
            visible(
                unit.x + point.x as f32 * translation,
                unit.y + point.y as f32 * translation,
            )
        })
    }
}

#[derive(Clone, Copy)]
struct TargetSnapshot {
    position: Vec2,
    delta: Option<Vec2>,
    hit_size: f32,
    team: Option<TeamId>,
    valid: bool,
}
/// Snapshot only the fields used by this synchronous targeting operation.
/// Entity identity is retained by the target handle, including after removal.
fn entity_target_snapshot(
    target: &WeaponTargetRef,
    world: &World,
    units: &UnitWorld,
    combat: &CombatWorld,
    viewer: Option<TeamId>,
    detached: Option<&Building>,
    detached_unit: Option<&crate::entities::Unit>,
) -> TargetSnapshot {
    let resolve_building = |reference: &crate::world::BuildingRef| {
        world.resolve_building_ref_with_detached(
            units,
            reference,
            detached.as_slice(),
            detached_unit.as_slice(),
            &[],
        )
    };
    match target {
        WeaponTargetRef::Bullet(reference) => {
            let bullet = combat.captured_bullet_ref(reference);
            TargetSnapshot {
                position: Vec2::new(bullet.x, bullet.y),
                delta: Some(Vec2::new(bullet.delta_x, bullet.delta_y)),
                hit_size: bullet.hit_size,
                team: Some(bullet.team),
                valid: true,
            }
        }
        WeaponTargetRef::Unit(reference) => {
            let unit = units.resolve_ref(world, reference, detached_unit);
            let valid = if unit.entity_kind == crate::type_::UnitEntityKind::Block {
                let proxy = units
                    .block_units
                    .values()
                    .find(|proxy| proxy.unit.reference == *reference)
                    .unwrap();
                proxy.tile.as_ref().is_some_and(|reference| {
                    world.building_is_valid(resolve_building(reference))
                })
            } else {
                unit.is_valid()
            };
            TargetSnapshot {
                position: Vec2::new(unit.x, unit.y),
                delta: Some(Vec2::new(unit.delta_x, unit.delta_y)),
                hit_size: unit.hit_size,
                team: Some(unit.team),
                valid: valid
                    && viewer.is_none_or(|viewer| {
                        unit.targetable(units.unit_type(unit.type_id), viewer)
                    }),
            }
        }
        WeaponTargetRef::Building(reference) => {
            let building = resolve_building(reference);
            TargetSnapshot {
                position: Vec2::new(building.x, building.y),
                delta: None,
                hit_size: world
                    .resolve_block(&world.resolve_tile(building.tile_ref()).block)
                    .size as f32
                    * 8.0,
                team: Some(building.team),
                valid: world.building_is_valid(building),
            }
        }
        WeaponTargetRef::Position {
            team,
            x_bits,
            y_bits,
        } => TargetSnapshot {
            position: Vec2::new(f32::from_bits(*x_bits), f32::from_bits(*y_bits)),
            delta: None,
            hit_size: 0.0,
            team: Some(*team),
            valid: true,
        },
    }
}
impl TurretContext<'_, '_, '_> {
    fn target(
        &self,
        target: &TurretTargetId,
        viewer: TeamId,
        detached: &Building,
    ) -> TargetSnapshot {
        match target {
            TurretTargetId::Entity(reference) => entity_target_snapshot(
                reference,
                self.world,
                self.units,
                self.combat,
                Some(viewer),
                Some(detached),
                self.detached_unit.as_deref(),
            ),
            TurretTargetId::Fire(reference) => {
                // Fire is neither Teamc nor Healthc. Units.invalidateTarget
                // keeps the captured object until the next targeting scan.
                let fire = self.world.fires.resolve(reference);
                TargetSnapshot {
                    position: Vec2::new(fire.x, fire.y),
                    delta: None,
                    hit_size: 0.0,
                    team: None,
                    valid: true,
                }
            }
        }
    }
    fn find_enemy(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        bullet: ContentId,
        range: f32,
    ) -> Option<TurretTargetId> {
        if building.team == 0 {
            return None;
        }
        let ammo = &self.combat.bullet_types[bullet as usize];
        let sort = if ammo.unit_sort != UnitSort::Closest {
            ammo.unit_sort
        } else {
            config.unit_sort
        };
        let mut result = None;
        let (mut distance, mut priority) = (0.0, -99999.0);
        for reference in self.units.enemy_units_in_rect(
            self.world,
            building.team,
            Rect::new(
                building.x - range,
                building.y - range,
                range * 2.0,
                range * 2.0,
            ),
            self.detached_unit.as_deref(),
        ) {
            let unit = self.units.resolve_ref(self.world, &reference, self.detached_unit.as_deref());
            let def = self.units.unit_type(unit.type_id);
            if unit.dead
                || unit.team == building.team
                || unit.team == 0
                || !unit.targetable(def, building.team)
                || !(config.unit_filter)(unit)
                || (unit.is_grounded() && !config.target_ground)
                || (!unit.is_grounded() && !config.target_air)
                || (!(config.target_air && !config.target_ground)
                    && !ammo.target_missiles
                    && def.constructor == crate::type_::UnitEntityKind::TimedKill)
                || !unit.within(building.x, building.y, range + unit.hit_size / 2.0)
                || unit_in_fog(
                    unit,
                    building.team,
                    &self.frame.fog,
                    &self.frame.state.rules,
                    self.frame.state.is_campaign(),
                )
            {
                continue;
            }
            let clustered = if matches!(sort, UnitSort::Grouped { .. }) {
                self.frame.state.teams.get_mut(unit.team).get_clustered(
                    unit.x,
                    unit.y,
                    self.world.time,
                    |reference| {
                        let other = self.units.resolve_ref(self.world, reference, self.detached_unit.as_deref());
                        (other.x, other.y, other.is_flying())
                    },
                ) as f32
            } else {
                0.0
            };
            let cost = sort.cost(unit, building.x, building.y, clustered);
            if (result.is_none() || cost < distance || def.target_priority > priority)
                && def.target_priority >= priority
            {
                result = Some(TurretTargetId::Entity(WeaponTargetRef::Unit(reference)));
                distance = cost;
                priority = def.target_priority;
            }
        }
        if result.is_some() || !config.target_ground || !config.target_blocks || !ammo.target_blocks
        {
            return result;
        }
        self.world
            .block_indexer
            .find_enemy_tile(
                self.world,
                building.team,
                building.x,
                building.y,
                range,
                self.frame.state.rules.core_capture,
                |other| self.world.resolve_block(&other.block).priority,
                |other| {
                    (config.building_filter)(other)
                        && (config.target_under_blocks
                            || !self.world.resolve_block(&other.block).under_bullets)
                },
                |other| {
                    self.frame.fog.is_discovered(
                        Some(building.team),
                        other.tile_x(),
                        other.tile_y(),
                        &self.frame.state.rules,
                        self.frame.state.is_campaign(),
                    )
                },
                None,
            )
            .map(|id| {
                TurretTargetId::Entity(WeaponTargetRef::Building(
                    self.world.buildings[&id].object_ref(),
                ))
            })
    }
}

impl TurretBuild {
    fn update_special(
        &mut self,
        definition: &Definition<TurretDefinition>,
        building: &mut Building,
        context: &mut TurretContext<'_, '_, '_>,
    ) {
        let config_guard = definition.borrow();
        let config = &*config_guard;
        let delta = context.delta;
        let rotation = self.rotation;
        match (&mut self.special, config) {
            (TurretSpecialState::Continuous(state), TurretDefinition::Continuous(config)) => {
                state.retain_bullets(building, context.combat);
                let has_ammo = !(config.heat_requirement > 0.0 && self.heat_req <= 0.0)
                    && building.potential_efficiency > 0.0;
                if state.update_bullets(
                    config,
                    building,
                    context.combat,
                    rotation,
                    self.target_pos,
                    self.shoot_warmup,
                    self.is_shooting,
                    has_ammo,
                    delta,
                    &context.frame.state.rules,
                ) {
                    self.was_shooting = true;
                    self.heat = 1.0;
                    self.cur_recoil = config.recoil;
                }
            }
            (
                TurretSpecialState::ContinuousLiquid(state),
                TurretDefinition::ContinuousLiquid(config),
            ) => {
                state.continuous.retain_bullets(building, context.combat);
                let has_ammo = state.has_ammo(config, building, context.combat);
                if state.continuous.update_bullets(
                    &config.continuous,
                    building,
                    context.combat,
                    rotation,
                    self.target_pos,
                    self.shoot_warmup,
                    self.is_shooting,
                    has_ammo,
                    delta,
                    &context.frame.state.rules,
                ) {
                    self.was_shooting = true;
                    self.heat = 1.0;
                    self.cur_recoil = config.recoil;
                }
                state.update_activation(config, building);
            }
            (TurretSpecialState::Laser(state), TurretDefinition::Laser(config)) => {
                if state.update_bullets(config, building, context.combat, rotation, delta) {
                    self.was_shooting = true;
                    self.heat = 1.0;
                    self.cur_recoil = 1.0;
                } else {
                    drop(config_guard);
                    state.cool_reload(
                        definition,
                        building,
                        context.world,
                        &mut self.base.reload_counter,
                        delta,
                        context.cheating,
                        context.frame,
                    );
                }
            }
            _ => {}
        }
    }
    pub fn sync_control_unit(
        &self,
        building: &Building,
        world: &World,
        units: &mut crate::entities::UnitCombatAccess<'_>,
    ) -> EntityId {
        let definition = units.unit_types[&crate::content::unit_types::UnitTypes::BLOCK].clone();
        let proxy = units
            .block_units
            .entry(self.control_unit_id)
            .or_insert_with(|| {
                crate::entities::comp::block_unit_comp::BlockUnitComp::new(
                    self.control_unit_id,
                    &definition,
                    building.team,
                )
            });
        proxy.tile(building, world.resolve_block(&building.block));
        proxy.unit.team = building.team;
        proxy.unit.dead = building.dead;
        proxy.unit.added = !building.dead
            && world
                .tile_at(building.tile)
                .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference));
        self.control_unit_id
    }
    pub fn ammo_fraction(
        &self,
        config: &TurretDefinition,
        block: &Block,
        building: &Building,
    ) -> f32 {
        match config {
            TurretDefinition::Item(config) => self.total_ammo as f32 / config.max_ammo as f32,
            TurretDefinition::Power(config) => config.ammo_fraction(building),
            TurretDefinition::Liquid(config) => config.ammo_fraction(block, building),
            TurretDefinition::Continuous(config) => config.ammo_fraction(block, building),
            TurretDefinition::ContinuousLiquid(config) => config.ammo_fraction(block, building),
            TurretDefinition::Laser(config) => config.ammo_fraction(building),
            TurretDefinition::PayloadAmmo(config) => config.ammo_fraction(self.total_ammo),
            TurretDefinition::Base(_) => 1.0,
        }
    }
    fn refresh_player_control(
        &mut self,
        context: &mut TurretContext<'_, '_, '_>,
        building: &Building,
    ) {
        let id = self.sync_control_unit(
            building,
            context.world,
            &mut crate::entities::UnitCombatAccess::new(context.units),
        );
        let proxy = &context.units.block_units[&id].unit;
        self.player_control = match &proxy.controller {
            crate::entities::units::unit_controller::UnitControllerKind::Player(player) => {
                Some(super::turret::TurretPlayerControl {
                    player: player.id(),
                    aim: Vec2::new(proxy.aim_x, proxy.aim_y),
                    shooting: proxy.is_shooting,
                })
            }
            _ => None,
        };
    }
    fn can_heal(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        context: &TurretContext<'_, '_, '_>,
    ) -> bool {
        config.target_healing
            && self.has_ammo(config, building, context.combat, context.cheating)
            && self.peek_ammo(config, building).is_some_and(|id| {
                let bullet = &context.combat.bullet_types[id as usize];
                bullet.collides_team && bullet.heals()
            })
    }
    fn validate_target(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        context: &TurretContext<'_, '_, '_>,
    ) -> bool {
        let team = if self.can_heal(config, building, context) {
            0
        } else {
            building.team
        };
        let valid = self.target.as_ref().is_some_and(|target| {
            let target = context.target(target, team, building);
            target.team != Some(team) && target.valid
        });
        valid || self.controlled() || self.logic_controlled()
    }
    fn target_position(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        target: &TurretTargetId,
        context: &TurretContext<'_, '_, '_>,
    ) {
        if !self.has_ammo(config, building, context.combat, context.cheating) {
            return;
        }
        let bullet =
            &context.combat.bullet_types[self.peek_ammo(config, building).unwrap() as usize];
        let target = context.target(target, building.team, building);
        self.aim_at(config, building, target, bullet.speed, context.delta);
    }
    fn aim_at(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        target: TargetSnapshot,
        speed: f32,
        delta: f32,
    ) {
        let offset = match target.delta {
            Some(motion) if config.accurate_delay && !config.move_while_charging => {
                let scale = config.shoot.base().first_shot_delay / delta;
                Vec2::new(motion.x * scale, motion.y * scale)
            }
            _ => Vec2::ZERO,
        };
        self.target_pos = if config.predict_target && speed >= 0.01 {
            Predict::intercept_moving(
                Vec2::new(building.x, building.y),
                Vec2::ZERO,
                target.position,
                target.delta.unwrap_or(Vec2::ZERO),
                offset,
                true,
                speed,
                delta,
            )
        } else {
            target.position
        };
        if self.target_pos.x == 0.0 && self.target_pos.y == 0.0 {
            self.target_pos = target.position;
        }
    }
    fn find_target(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        context: &mut TurretContext<'_, '_, '_>,
    ) {
        if let TurretDefinition::Liquid(liquid) = config {
            let current = building.liquids.as_ref().unwrap().current();
            if liquid.extinguish && context.world.liquids[current as usize].can_extinguish() {
                let (tx, ty) = (World::to_tile(building.x), World::to_tile(building.y));
                let range = config.range;
                let radius = (range / 8.0) as i32;
                let mut result = None;
                let mut nearest = 0.0;
                for x in -radius..=radius {
                    for y in -radius..=radius {
                        let Some(tile) = context.world.tile(tx + x, ty + y) else {
                            continue;
                        };
                        let Some(fire) =
                            crate::entities::fires::Fires::get_xy(context.world, tx + x, ty + y)
                        else {
                            continue;
                        };
                        let distance = Mathf::dst2(building.x, building.y, fire.x, fire.y);
                        if tile.build.as_ref() != Some(&building.reference)
                            && crate::entities::fires::Fires::has(context.world, tx + x, ty + y)
                            && distance <= range * range
                            && (result.is_none() || distance < nearest)
                            && tile
                                .build_id()
                                .is_none_or(|id| context.world.buildings[&id].team == building.team)
                        {
                            result = Some(fire.identity.clone());
                            nearest = distance;
                        }
                    }
                }
                if let Some(fire) = result {
                    self.target = Some(TurretTargetId::Fire(fire));
                    return;
                }
            }
        }
        let bullet = self.peek_ammo(config, building).unwrap();
        let range = self.range(config, building, &context.combat.bullet_types);
        let tracking_range = range + config.tracking_range - config.range;
        self.target = context.find_enemy(config, building, bullet, range);
        if !Mathf::equal(tracking_range, range) && self.target.is_none() {
            self.target = context.find_enemy(config, building, bullet, tracking_range);
        }
        if self.target.is_none() && self.can_heal(config, building, context) {
            self.target = context
                .world
                .block_indexer
                .find_tile_with(
                    context.world,
                    building.team,
                    building.x,
                    building.y,
                    range,
                    |other| other.damaged() && other.reference != building.reference,
                    false,
                    None,
                    Some(building),
                )
                .map(|id| {
                    TurretTargetId::Entity(WeaponTargetRef::Building(
                        context.world.buildings[&id].object_ref(),
                    ))
                });
        }
    }
    fn update_tile(
        &mut self,
        definition: &Definition<TurretDefinition>,
        building: &mut Building,
        context: &mut TurretContext<'_, '_, '_>,
    ) -> std::io::Result<()> {
        if let TurretSpecialState::PayloadAmmo(state) = &self.special {
            self.total_ammo = state.payloads.total();
        }
        self.refresh_player_control(context, building);
        let delta = context.delta;
        if !self.validate_target(&definition.borrow(), building, context) {
            self.target = None;
        }
        self.is_shooting = definition.borrow().always_shooting
            || if let Some(player) = &self.player_control {
                player.shooting
            } else if self.logic_controlled() {
                self.logic_shooting
            } else {
                self.target.is_some()
            };
        if self.player_control.is_some() {
            let ammo = self.ammo_fraction(
                &definition.borrow(),
                context.world.resolve_block(&building.block),
                building,
            );
            context
                .units
                .block_units
                .get_mut(&self.control_unit_id)
                .unwrap()
                .unit
                .ammo = ammo;
        }
        if let Some(source) = &self.sound_loop {
            let (playing, volume_scl) = match &self.special {
                TurretSpecialState::Continuous(state) => {
                    (state.should_active_sound(), state.active_sound_volume())
                }
                TurretSpecialState::ContinuousLiquid(state) => (
                    state.should_active_sound(self.was_shooting, building),
                    state.continuous.active_sound_volume(),
                ),
                TurretSpecialState::Laser(state) => {
                    (state.should_active_sound(), state.active_sound_volume())
                }
                _ if matches!(&*definition.borrow(), TurretDefinition::Liquid(_)) => {
                    (self.was_shooting && building.enabled, self.shoot_warmup)
                }
                _ => (
                    self.shoot_warmup > 0.01 && definition.borrow().loop_sound != "none",
                    self.shoot_warmup,
                ),
            };
            // A callback later in this update may destroy the turret. Publish
            // this update before that callback's immediate stop, in call order.
            context.world.defense.turrets.events.push(TurretEvent::Loop {
                object: building.object_id,
                source: source.clone(),
                x: building.x,
                y: building.y,
                playing,
                volume_scl,
            });
        }
        let mut warmup_target = if (self.is_shooting
            && self.can_consume(&definition.borrow(), building, context.combat))
            || self.charging(&definition.borrow())
        {
            1.0
        } else {
            0.0
        };
        if warmup_target > 0.0 && !self.controlled() {
            self.warmup_hold = 1.0;
        }
        if self.warmup_hold > 0.0 {
            self.warmup_hold -= delta / definition.borrow().warmup_maintain_time;
            warmup_target = 1.0;
        }
        let warmup_speed = definition.borrow().shoot_warmup_speed
            * if warmup_target > 0.0 {
                building.efficiency
            } else {
                1.0
            };
        self.shoot_warmup = if definition.borrow().linear_warmup {
            Mathf::approach_delta(self.shoot_warmup, warmup_target, warmup_speed, delta)
        } else {
            Mathf::lerp_delta(self.shoot_warmup, warmup_target, warmup_speed, delta)
        };
        self.was_shooting = false;
        self.cur_recoil = Mathf::approach_delta(
            self.cur_recoil,
            0.0,
            1.0 / definition.borrow().recoil_time,
            delta,
        );
        if definition.borrow().recoils > 0 {
            for recoil in self
                .cur_recoils
                .get_or_insert_with(|| vec![0.0; definition.borrow().recoils as usize])
            {
                *recoil = Mathf::approach_delta(
                    *recoil,
                    0.0,
                    1.0 / definition.borrow().recoil_time,
                    delta,
                );
            }
        }
        self.heat = Mathf::approach_delta(
            self.heat,
            0.0,
            1.0 / definition.borrow().cooldown_time,
            delta,
        );
        self.charge = if self.charging(&definition.borrow()) {
            Mathf::approach_delta(
                self.charge,
                1.0,
                1.0 / definition.borrow().shoot.base().first_shot_delay,
                delta,
            )
        } else {
            0.0
        };
        self.recoil_offset.trns(
            self.rotation,
            -Mathf::pow(self.cur_recoil, definition.borrow().recoil_pow)
                * definition.borrow().recoil,
        );
        let unit = &mut context
            .units
            .block_units
            .get_mut(&self.control_unit_id)
            .unwrap()
            .unit;
        unit.rotation = self.rotation;
        if self.logic_control_time > 0.0 {
            self.logic_control_time -= delta;
        }
        if definition.borrow().heat_requirement > 0.0 {
            let (heat, side_heat, _) = crate::world::blocks::heat::runtime::calculate_heat(
                context.world,
                &mut crate::entities::UnitCombatAccess::new(context.units),
                building,
                false,
                context.detached_unit.as_deref_mut(),
            );
            self.heat_req = heat;
            self.side_heat = side_heat;
        }
        if context.world.resolve_block(&building.block).rotate {
            building.rotation = ((self.rotation / 90.0 + 0.5).floor() as i32).rem_euclid(4);
        }
        if !matches!(
            &*definition.borrow(),
            TurretDefinition::Continuous(_)
                | TurretDefinition::ContinuousLiquid(_)
                | TurretDefinition::Laser(_)
        ) && (definition.borrow().reload_while_charging || !self.charging(&definition.borrow()))
            && self.reload_counter < definition.borrow().reload
        {
            let multiplier = if self.has_ammo(
                &definition.borrow(),
                building,
                context.combat,
                context.cheating,
            ) {
                context.combat.bullet_types
                    [self.peek_ammo(&definition.borrow(), building).unwrap() as usize]
                    .reload_multiplier
            } else {
                1.0
            };
            self.reload_counter += building.delta(delta) * multiplier * building.efficiency;
            let config_guard = definition.borrow();
            let config = &*config_guard;
            if let Some(coolant) = &config.coolant {
                if coolant.efficiency(building, delta, &context.world.liquids) > 0.0
                    && building.efficiency > 0.0
                {
                    let capacity = coolant.heat_capacity(building, &context.world.liquids);
                    let amount = coolant.amount()
                        * coolant.efficiency(building, delta, &context.world.liquids);
                    coolant.update(building, delta, &context.world.liquids);
                    let cooling =
                        amount * building.edelta(delta) * capacity * config.coolant_multiplier;
                    let cooling_multiplier =
                        if self.has_ammo(config, building, context.combat, context.cheating) {
                            context.combat.bullet_types
                                [self.peek_ammo(config, building).unwrap() as usize]
                                .reload_multiplier
                        } else {
                            1.0
                        };
                    self.reload_counter += cooling * cooling_multiplier;
                    if context.world.rng.chance(0.06 * amount as f64) {
                        let name = config.cool_effect.clone();
                        let size = context.world.resolve_block(&building.block).size as f32 * 4.0;
                        let x = building.x + context.world.rng.range(size);
                        let y = building.y + context.world.rng.range(size);
                        drop(config_guard);
                        context.frame.emit_plain_effect(
                            &context.world.timers,
                            &name,
                            x,
                            y,
                            0.0,
                            Color::WHITE,
                        );
                    }
                }
            }
        }
        if context.frame.state.rules.fog {
            let config = definition.borrow();
            let change = self.fog_range_change(&config, building, context.combat, context.cheating);
            if change != self.last_range_change {
                self.last_range_change = change;
                context.frame.force_fog_update(
                    building,
                    (config.range + change) / 8.0 * config.fog_radius_multiplier,
                );
            }
        }
        if self.activation_timer > 0.0 {
            self.activation_timer -= delta;
            return Ok(());
        }
        if self.has_ammo(
            &definition.borrow(),
            building,
            context.combat,
            context.cheating,
        ) {
            if self.reload_counter.is_nan() {
                self.reload_counter = 0.0;
            }
            if building.timer(
                definition.borrow().timer_target as usize,
                if self.target.is_some() {
                    definition.borrow().new_target_interval
                } else {
                    definition.borrow().target_interval
                },
                context.world.time,
            ) {
                self.find_target(&definition.borrow(), building, context);
            }
            if self.validate_target(&definition.borrow(), building, context) {
                let can_shoot = if let Some(player) = &self.player_control {
                    self.target_pos = player.aim;
                    player.shooting
                } else if self.logic_controlled() {
                    self.logic_shooting
                } else {
                    let reference = self.target.as_ref().unwrap().clone();
                    self.target_position(&definition.borrow(), building, &reference, context);
                    if self.rotation.is_nan() {
                        self.rotation = 0.0;
                    }
                    let target = context.target(&reference, building.team, building);
                    Mathf::within(
                        building.x,
                        building.y,
                        target.position.x,
                        target.position.y,
                        self.range(&definition.borrow(), building, &context.combat.bullet_types)
                            + target.hit_size / 1.9,
                    )
                };
                let target_rotation = Angles::angle_between(
                    building.x,
                    building.y,
                    self.target_pos.x,
                    self.target_pos.y,
                );
                if !self.controlled() {
                    let unit = &mut context
                        .units
                        .block_units
                        .get_mut(&self.control_unit_id)
                        .unwrap()
                        .unit;
                    unit.aim_x = self.target_pos.x;
                    unit.aim_y = self.target_pos.y;
                }
                if definition.borrow().move_while_charging || !self.charging(&definition.borrow()) {
                    self.rotation = Angles::move_toward(
                        self.rotation,
                        target_rotation,
                        definition.borrow().rotate_speed
                            * building.delta(delta)
                            * match (&self.special, &*definition.borrow()) {
                                (
                                    TurretSpecialState::Continuous(_)
                                    | TurretSpecialState::ContinuousLiquid(_),
                                    _,
                                ) => building.efficiency,
                                (
                                    TurretSpecialState::Laser(state),
                                    TurretDefinition::Laser(laser),
                                ) => {
                                    building.efficiency
                                        * if state.bullets.is_empty() {
                                            1.0
                                        } else {
                                            laser.firing_move_fract
                                        }
                                }
                                _ => building.potential_efficiency,
                            },
                    );
                }
                if !definition.borrow().always_shooting
                    && Angles::angle_dist(self.rotation, target_rotation)
                        < definition.borrow().shoot_cone
                    && can_shoot
                {
                    self.was_shooting = true;
                    self.update_shooting(definition, building, context)?;
                }
            } else {
                self.target = None;
            }
            if definition.borrow().always_shooting {
                self.was_shooting = true;
                self.update_shooting(definition, building, context)?;
            }
        }
        Ok(())
    }
    fn update_shooting(
        &mut self,
        definition: &Definition<TurretDefinition>,
        building: &mut Building,
        context: &mut TurretContext<'_, '_, '_>,
    ) -> std::io::Result<()> {
        let config_guard = definition.borrow();
        let config = &*config_guard;
        if matches!(
            config,
            TurretDefinition::Continuous(_) | TurretDefinition::ContinuousLiquid(_)
        ) {
            let empty = match &self.special {
                TurretSpecialState::Continuous(state) => state.bullets.is_empty(),
                TurretSpecialState::ContinuousLiquid(state) => state.continuous.bullets.is_empty(),
                _ => unreachable!(),
            };
            if empty
                && self.can_consume(config, building, context.combat)
                && !self.charging(config)
                && self.shoot_warmup >= config.min_warmup
            {
                let bullet = self.peek_ammo(config, building).unwrap();
                drop(config_guard);
                self.shoot(definition, building, bullet, context)?;
            }
            return Ok(());
        }
        if let TurretSpecialState::Laser(state) = &self.special {
            if state.bullets.is_empty()
                && self.reload_counter <= 0.0
                && building.efficiency > 0.0
                && !self.charging(config)
                && self.shoot_warmup >= config.min_warmup
            {
                let bullet = self.peek_ammo(config, building).unwrap();
                drop(config_guard);
                self.shoot(definition, building, bullet, context)?;
                self.reload_counter = definition.borrow().reload;
            }
            return Ok(());
        }
        if self.reload_counter >= config.reload
            && !self.charging(config)
            && self.shoot_warmup >= config.min_warmup
        {
            let bullet = self.peek_ammo(config, building).unwrap();
            drop(config_guard);
            self.shoot(definition, building, bullet, context)?;
            self.reload_counter %= definition.borrow().reload;
        }
        Ok(())
    }
    fn shoot(
        &mut self,
        config_handle: &Definition<TurretDefinition>,
        building: &mut Building,
        bullet: ContentId,
        context: &mut TurretContext<'_, '_, '_>,
    ) -> std::io::Result<()> {
        let mut config_guard = config_handle.borrow();
        let config = &*config_guard;
        let (x, y) = (
            building.x + Angles::trnsx_xy(self.rotation - 90.0, config.shoot_x, config.shoot_y),
            building.y + Angles::trnsy_xy(self.rotation - 90.0, config.shoot_x, config.shoot_y),
        );
        let definition = context.combat.bullet_types[bullet as usize].clone();
        if config.shoot.base().first_shot_delay > 0.0 {
            self.events.push(TurretEvent::Sound {
                name: config.charge_sound.clone(),
                x,
                y,
                pitch: context
                    .world
                    .rng
                    .random(config.sound_pitch_min, config.sound_pitch_max),
                volume: 1.0,
            });
            drop(config_guard);
            context.frame.emit_plain_effect(
                &context.world.timers,
                &definition.charge_effect,
                x,
                y,
                self.rotation,
                Color::WHITE,
            );
            config_guard = config_handle.borrow();
        }
        // ShootPattern still has the pre-existing value representation. Capture
        // that nested value, never the canonical turret configuration or Block.
        let pattern = definition
            .shoot_pattern
            .as_ref()
            .unwrap_or(&config_guard.shoot)
            .clone();
        drop(config_guard);
        let mut random = context.world.rng.clone();
        let barrel = Cell::new(self.barrel_counter);
        let result = pattern.try_shoot(
            self.barrel_counter,
            &mut random,
            &mut |shot, random| {
                self.queued_bullets += 1;
                self.barrel_counter = barrel.get();
                if shot.delay > 0.0 {
                    context.world.timers.schedule(
                        shot.delay,
                        crate::entities::simulation_timers::SimulationTask::Turret(
                            TurretShotTask {
                                building: building.object_ref(),
                                barrel: barrel.get(),
                                bullet,
                                shot,
                            },
                        ),
                    );
                    Ok(())
                } else {
                    std::mem::swap(&mut context.world.rng, random);
                    let result = self.fire_bullet(
                        config_handle,
                        building,
                        bullet,
                        &shot,
                        context.world,
                        context.combat,
                        context.units,
                        context.frame,
                        context.cheating,
                        context.detached_unit.as_deref_mut(),
                    );
                    std::mem::swap(&mut context.world.rng, random);
                    result
                }
            },
            Some(&mut || barrel.set(barrel.get().wrapping_add(1))),
        );
        self.barrel_counter = barrel.get();
        context.world.rng = random;
        result?;
        let config_guard = config_handle.borrow();
        let config = &*config_guard;
        if config.consume_ammo_once {
            self.use_ammo(
                config,
                building,
                &context.combat.bullet_types,
                context.cheating,
            );
        }
        Ok(())
    }
    fn fire_bullet(
        &mut self,
        config_handle: &Definition<TurretDefinition>,
        building: &mut Building,
        bullet: ContentId,
        shot: &Shot,
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        cheating: bool,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let config_guard = config_handle.borrow();
        let config = &*config_guard;
        self.queued_bullets -= 1;
        if building.dead
            || (!config.consume_ammo_once && !self.has_ammo(config, building, combat, cheating))
        {
            return Ok(());
        }
        let definition = combat.bullet_types[bullet as usize].clone();
        let spread = world.rng.range(config.x_rand);
        let x = building.x
            + Angles::trnsx_xy(
                self.rotation - 90.0,
                config.shoot_x + shot.x + spread,
                config.shoot_y + shot.y,
            );
        let y = building.y
            + Angles::trnsy_xy(
                self.rotation - 90.0,
                config.shoot_x + shot.x + spread,
                config.shoot_y + shot.y,
            );
        let angle = self.rotation
            + shot.rotation
            + world.rng.range(config.inaccuracy + definition.inaccuracy);
        let base_life =
            1.0 - config.life_rnd + world.rng.random_max(config.life_rnd) + config.extra_life;
        let life = if definition.scale_life {
            ((base_life + config.scale_lifetime_offset)
                * Mathf::dst(x, y, self.target_pos.x, self.target_pos.y)
                / definition.range)
                .clamp(
                    self.min_range(config, building, &combat.bullet_types) / definition.range,
                    self.range(config, building, &combat.bullet_types) / definition.range,
                )
        } else {
            base_life
        };
        let mut spawn = BulletSpawn::new(bullet, building.team, x, y, angle);
        // BulletType.create(owner, team, ...) keeps the building as shooter.
        // Only a spawned MissileAI resolves a ControlBlock to its unit.
        spawn.set_owner(Some(building.object_ref().into()));
        spawn.velocity_scale = 1.0 - config.velocity_rnd
            + world.rng.random_max(config.velocity_rnd)
            + config.extra_velocity;
        spawn.lifetime_scale = life;
        spawn.mover = shot.mover.clone();
        spawn.aim = self.target_pos;
        drop(config_guard);
        let created = combat.create_with_detached(
            world,
            spawn,
            &mut crate::entities::UnitCombatAccess::new(units),
            detached_unit,
            Some(building),
            frame,
        )?;
        let config_guard = config_handle.borrow();
        let config = &*config_guard;
        let rotation = self.rotation;
        match (&mut self.special, config) {
            (TurretSpecialState::Continuous(state), TurretDefinition::Continuous(config)) => state
                .handle_bullet(
                    config,
                    building,
                    combat,
                    created,
                    rotation,
                    shot.x,
                    shot.y,
                    angle - rotation,
                ),
            (
                TurretSpecialState::ContinuousLiquid(state),
                TurretDefinition::ContinuousLiquid(config),
            ) => state.continuous.handle_bullet(
                &config.continuous,
                building,
                combat,
                created,
                rotation,
                shot.x,
                shot.y,
                angle - rotation,
            ),
            (TurretSpecialState::Laser(state), TurretDefinition::Laser(config)) => {
                state.handle_bullet(config, created, shot.x, shot.y, angle - rotation)
            }
            _ => {}
        }
        let effect = config
            .shoot_effect
            .as_ref()
            .unwrap_or(&definition.shoot_effect)
            .clone();
        drop(config_guard);
        frame.emit_plain_effect(
            &world.timers,
            &effect,
            x,
            y,
            self.rotation + shot.rotation,
            definition.hit_color,
        );
        let effect = config_handle
            .borrow()
            .smoke_effect
            .as_ref()
            .unwrap_or(&definition.smoke_effect)
            .clone();
        frame.emit_plain_effect(
            &world.timers,
            &effect,
            x,
            y,
            self.rotation + shot.rotation,
            definition.hit_color,
        );
        let config_guard = config_handle.borrow();
        let config = &*config_guard;
        self.events.push(TurretEvent::Sound {
            name: if definition.shoot_sound != "none" {
                definition.shoot_sound.clone()
            } else {
                config.shoot_sound.clone()
            },
            x,
            y,
            pitch: world
                .rng
                .random(config.sound_pitch_min, config.sound_pitch_max),
            volume: config.shoot_sound_volume,
        });
        let effect = config.ammo_use_effect.clone();
        let eject_x = building.x - Angles::trnsx(self.rotation, config.ammo_eject_back);
        let eject_y = building.y - Angles::trnsy(self.rotation, config.ammo_eject_back);
        let eject_rotation = self.rotation * if shot.x < 0.0 { -1.0 } else { 1.0 };
        drop(config_guard);
        frame.emit_plain_effect(
            &world.timers,
            &effect,
            eject_x,
            eject_y,
            eject_rotation,
            Color::WHITE,
        );
        let config_guard = config_handle.borrow();
        let config = &*config_guard;
        if config.shake > 0.0 {
            self.events.push(TurretEvent::Shake {
                x: building.x,
                y: building.y,
                intensity: config.shake,
            });
        }
        self.cur_recoil = 1.0;
        if config.recoils > 0 {
            self.cur_recoils.as_mut().unwrap()[(self.barrel_counter % config.recoils) as usize] =
                1.0;
        }
        self.heat = 1.0;
        self.total_shots = self.total_shots.wrapping_add(1);
        if !config.consume_ammo_once {
            self.use_ammo(config, building, &combat.bullet_types, cheating);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::blocks::defense::{
        runtime::DefenseRuntime,
        turrets::{BaseTurret, ItemTurret, ReloadTurret, item_turret::ItemEntry},
    };

    #[test]
    fn logic_shoot_checks_current_controller_and_leads_a_moving_bullet() {
        use crate::{
            content::UnitTypes,
            core::Logic,
            entities::{
                bullet::{BasicBulletType, Bullet},
                comp::block_unit_comp::BlockUnitComp,
                pattern::{Pattern, ShootPattern},
                units::unit_controller::UnitControllerKind,
            },
            type_::UnitType,
            world::{BlockClass, BlockStore, blocks::defense::turrets::PowerTurret},
        };
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "power-turret");
        let mut config = PowerTurret::new(&mut block);
        config.move_while_charging = false;
        config.shoot = Pattern::Single(ShootPattern {
            first_shot_delay: 2.0,
            ..Default::default()
        });
        let reference = blocks.declare(block, BlockClass::PowerTurret);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 0);
        let world = &mut logic.world;
        world
            .defense
            .turrets
            .register(&reference, TurretDefinition::Power(config));
        let building = Building::new(world.resolve_block(&reference), 1, (0, 0), 0);
        let id = building.id;
        let receiver = building.object_ref();
        let mut turret = TurretBuild::default();
        let proxy_id = turret.control_unit_id;
        let mut proxy = BlockUnitComp::new(proxy_id, &UnitType::new(UnitTypes::BLOCK, "block"), 1);
        proxy.unit.controller = UnitControllerKind::Player(crate::entities::entity_pool::EntityHandle::new(7));
        logic.units.block_units.insert(proxy_id, proxy);
        turret.control_shoot(&logic.units, 1.0, 2.0, 1.0);
        assert!(!turret.logic_controlled());
        let proxy = logic.units.block_units.get_mut(&proxy_id).unwrap();
        proxy.unit.controller = UnitControllerKind::Ai;
        turret.control_shoot(&logic.units, 1.0, 2.0, 0.000005);
        assert!(turret.logic_shooting);
        assert_eq!(turret.target_pos, Vec2::new(8.0, 16.0));
        world.buildings.insert(id, building);
        world.defense.turrets.states.insert(id, turret);
        logic
            .combat
            .allocate_definition(BasicBulletType::new(2.0, 1.0).into());
        let mut bullet = Bullet::new(81, 0, 2);
        bullet.x = 10.0;
        bullet.delta_x = 1.0;
        let target = WeaponTargetRef::Bullet(bullet.identity.clone());
        logic.combat.bullets.insert(bullet.id, bullet);
        TurretRuntime::control_shoot_target(
            world,
            &mut logic.units,
            &logic.combat,
            &logic.state.rules,
            &receiver,
            Some(target),
            0.0000005,
            1.0,
        );
        let turret = &world.defense.turrets.states[&id];
        assert!(!turret.logic_shooting);
        assert_eq!(turret.target_pos, Vec2::new(24.0, 0.0));
    }

    #[test]
    fn status_promotes_usable_ammo_before_activation_and_reload_checks() {
        use crate::world::{BlockClass, BlockStore, meta::BlockStatus};

        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "item-turret");
        let mut config = ItemTurret::new(&mut block);
        config.ammo_per_shot = 2;
        config.ammo_types = vec![(0, 0), (1, 1)];
        let reload = config.reload;
        let block = blocks.declare(block, BlockClass::ItemTurret);
        let mut world = World::new(blocks, 2, 0);
        world
            .defense
            .turrets
            .register(&block, TurretDefinition::Item(config));
        let mut building = Building::new(world.resolve_block(&block), 1, (2, 0), 0);
        building.potential_efficiency = 1.0;
        building.efficiency = 1.0;
        let mut turret = TurretBuild::default();
        turret.activation_timer = 10.0;
        turret.reload_counter = reload;
        turret.ammo.get_mut().push(ItemEntry { item: 0, amount: 3 });
        turret.ammo.get_mut().push(ItemEntry { item: 1, amount: 1 });
        turret.total_ammo = 4;
        let id = building.id;
        world.defense.turrets.states.insert(id, turret);
        let units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let combat = CombatWorld::default();
        let rules = crate::game::Rules::default();
        let status = |world: &World| {
            DefenseRuntime::build_turret_status(world, &units, &combat, &rules, &building, 0.0)
                .unwrap()
        };
        assert_eq!(status(&world), BlockStatus::Inactive);
        assert_eq!(world.defense.turrets.states[&id].current_item(), Some(0));
        let turret = world.defense.turrets.states.get_mut(&id).unwrap();
        turret.activation_timer = 0.0;
        assert_eq!(status(&world), BlockStatus::NoOutput);
        let turret = world.defense.turrets.states.get_mut(&id).unwrap();
        turret.activation_timer = 10.0;
        turret.ammo.get_mut().pop();
        turret.total_ammo = 1;
        assert_eq!(status(&world), BlockStatus::NoInput);
    }

    #[test]
    fn standalone_turret_selects_and_moves_without_serialized_fields() {
        for reload in [false, true] {
            let mut defense = DefenseRuntime::default();
            let mut block = Block::new(1, "standalone");
            let mut config = BaseTurret::new(&mut block);
            config.activation_time = 15.0;
            config.range = 124.0;
            config.init(&mut block);
            if reload {
                defense.turrets.register_reload(
                    &block.reference(),
                    ReloadTurret {
                        base: config,
                        reload: 10.0,
                    },
                );
            } else {
                defense.turrets.register_base(&block.reference(), config);
            }
            let building = Building::new(&block, 1, (0, 0), 0);
            let id = building.id;
            defense.turrets.initialize_new_state(&building, &block);
            defense.turrets.placed(&building);
            assert_eq!(defense.turrets.range(&building, &[]), Some(124.0));
            assert_eq!(defense.turrets.build_rotation(id, &building), Some(90.0));
            assert!(!defense.turrets.is_control_block(&building.block));
            assert_eq!(defense.turrets.version(&building.block), Some(0));
            let mut data = Vec::new();
            assert!(defense.write_state(&building, &mut data).unwrap());
            assert!(data.is_empty());
            let payload = defense.take_payload_state(id);
            assert!(defense.turrets.base_state(id).is_none());
            assert_eq!(payload.base_turret().unwrap().activation_timer, 15.0);
            defense.restore_payload_state(id, payload);
            assert!(defense.turrets.read_state(id, &block, &mut &data[..], 0, |_, _| None).unwrap());
            assert_eq!(defense.turrets.base_state(id).unwrap().activation_timer, 15.0);
        }
    }
}
