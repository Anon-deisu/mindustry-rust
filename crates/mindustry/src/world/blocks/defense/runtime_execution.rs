// Source: core/src/mindustry/entities/comp/BuildingComp.java (defense execution)
use super::{
    ForceBuild, ForceProjector, MendBuild, OverdriveBuild, ShieldWallBuild, Wall, WallBuild,
    force_projector::{ForceContext, ShieldBulletSnapshot},
    mend_projector::MendContext,
    overdrive_projector::OverdriveContext,
    runtime::{DefenseBlock, DefenseEvent, DefenseRuntime, DefenseState, finish_building_update},
    runtime_projectors::{ForceRuntimeContext, RuntimeContext},
    turrets::runtime::TurretRuntime,
};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{graphics::Color, math::Mathf},
    core::{runtime_context::UnitFrameContext, world::World},
    entities::{
        CombatWorld, UnitWorld,
        bullet::{Bullet, BulletType, defense_adapter::WallBulletRef},
    },
    world::{
        Block, Building, Definition,
        consumers::{ConsumerContext, ConsumptionState},
    },
};

macro_rules! definition_reader {
    ($method:ident, $variant:ident, $type:ty) => {
        pub(super) fn $method<R>(&self, read: impl FnOnce(&$type) -> R) -> R {
            let definition = self.borrow();
            let DefenseBlock::$variant(config) = &*definition else {
                unreachable!()
            };
            read(config)
        }
    };
}

impl Definition<DefenseBlock> {
    definition_reader!(with_door, Door, super::door::Door);
    definition_reader!(with_shock_mine, ShockMine, super::shock_mine::ShockMine);
    definition_reader!(with_mend, Mend, super::MendProjector);
    definition_reader!(with_overdrive, Overdrive, super::OverdriveProjector);
    definition_reader!(with_force, Force, super::ForceProjector);
    definition_reader!(with_base_shield, BaseShield, super::base_shield::BaseShield);
    definition_reader!(with_regen, Regen, super::regen_projector::RegenProjector);
    definition_reader!(
        with_shockwave,
        Shockwave,
        super::shockwave_tower::ShockwaveTower
    );
    definition_reader!(with_radar, Radar, super::radar::Radar);
    definition_reader!(
        with_target_dummy,
        TargetDummy,
        super::target_dummy::TargetDummy
    );
    pub(super) fn with_wall<R>(&self, read: impl FnOnce(&Wall) -> R) -> R {
        let definition = self.borrow();
        let wall = match &*definition {
            DefenseBlock::Wall(wall) => wall,
            DefenseBlock::Thruster(thruster) => &thruster.wall,
            DefenseBlock::ShieldWall(shield) => &shield.wall,
            _ => unreachable!(),
        };
        read(wall)
    }
}

#[derive(Clone, Copy)]
enum ExecutionKind {
    BuildTurret,
    RepairTurret,
    RepairTower,
    Door,
    AutoDoor,
    ShockMine,
    Thruster,
    Radar,
    BaseShield,
    Regen,
    Shockwave,
    TargetDummy,
    Wall,
    ShieldWall,
    Mend,
    Overdrive,
    Force,
}
fn config_kind(definition: &Definition<DefenseBlock>) -> ExecutionKind {
    match &*definition.borrow() {
        DefenseBlock::BuildTurret(_) => ExecutionKind::BuildTurret,
        DefenseBlock::RepairTurret(_) => ExecutionKind::RepairTurret,
        DefenseBlock::RepairTower(_) => ExecutionKind::RepairTower,
        DefenseBlock::Door(_) => ExecutionKind::Door,
        DefenseBlock::AutoDoor(_) => ExecutionKind::AutoDoor,
        DefenseBlock::ShockMine(_) => ExecutionKind::ShockMine,
        DefenseBlock::Thruster(_) => ExecutionKind::Thruster,
        DefenseBlock::Radar(_) => ExecutionKind::Radar,
        DefenseBlock::BaseShield(_) => ExecutionKind::BaseShield,
        DefenseBlock::Regen(_) => ExecutionKind::Regen,
        DefenseBlock::Shockwave(_) => ExecutionKind::Shockwave,
        DefenseBlock::TargetDummy(_) => ExecutionKind::TargetDummy,
        DefenseBlock::Wall(_) => ExecutionKind::Wall,
        DefenseBlock::ShieldWall(_) => ExecutionKind::ShieldWall,
        DefenseBlock::Mend(_) => ExecutionKind::Mend,
        DefenseBlock::Overdrive(_) => ExecutionKind::Overdrive,
        DefenseBlock::Force(_) => ExecutionKind::Force,
    }
}

impl DefenseRuntime {
    pub fn unit_on(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        owner: &mut crate::entities::Unit,
    ) -> std::io::Result<()> {
        let building =
            super::block_unit_world::resolve_building(world, units, reference, Some(owner), None);
        let Some(config) = world
            .defense
            .blocks
            .get(&building.block.object_id())
            .cloned()
        else {
            return Ok(());
        };
        if !matches!(&*config.borrow(), DefenseBlock::ShockMine(_)) {
            return Ok(());
        }
        crate::world::building_ref::with_building_ref_detached(
            world,
            units.world,
            reference,
            Some(owner),
            |target, world, units, owner| {
                let owner = owner.unwrap();
                let team = owner.team;
                match target {
                    crate::world::building_ref::BuildingRefTarget::Live(id) => {
                        let mut building = world.buildings.remove(&id).unwrap();
                        let state = world.defense.states.remove(&id).unwrap();
                        let DefenseState::ShockMine(mine) = &state else {
                            unreachable!()
                        };
                        let result = mine.unit_on(
                            &mut building,
                            &config,
                            team,
                            &mut super::leaf_context::ShockMineOwnerContext {
                                world,
                                combat,
                                units: &mut crate::entities::UnitCombatAccess::new(units),
                                frame,
                                owner,
                            },
                        );
                        world.defense.states.insert(id, state);
                        finish_building_update(world, building);
                        result
                    }
                    crate::world::building_ref::BuildingRefTarget::Payload(payload) => {
                        let DefenseState::ShockMine(mine) =
                            payload.defense.as_ref().unwrap().defense.as_ref().unwrap()
                        else {
                            unreachable!()
                        };
                        mine.unit_on(
                            &mut payload.build,
                            &config,
                            team,
                            &mut super::leaf_context::ShockMineOwnerContext {
                                world,
                                combat,
                                units: &mut crate::entities::UnitCombatAccess::new(units),
                                frame,
                                owner,
                            },
                        )
                    }
                }
            },
        )
    }
    pub fn post_wall_collision(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        bullet: &mut Bullet,
        definition: &BulletType,
        detached_unit: Option<&mut crate::entities::Unit>,
        detached_building: Option<&mut Building>,
    ) -> std::io::Result<Option<bool>> {
        let building = super::block_unit_world::resolve_building(
            world,
            units,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let Some(config) = world
            .defense
            .blocks
            .get(&building.block.object_id())
            .cloned()
        else {
            return Ok(None);
        };
        if !matches!(
            &*config.borrow(),
            DefenseBlock::Wall(_) | DefenseBlock::Thruster(_) | DefenseBlock::ShieldWall(_)
        ) {
            return Ok(None);
        }
        let mut context = WallPostRuntimeContext {
            world,
            combat,
            units,
            frame,
            reference,
            detached_unit,
            detached_building,
        };
        Wall::post_collision(
            &config,
            &mut WallBulletRef { bullet, definition },
            &mut context,
        )
        .map(Some)
    }
    pub fn configured_door(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        open: bool,
    ) -> std::io::Result<()> {
        Self::configured_door_detached(world, units, combat, frame, reference, open, None)
    }
    pub fn configured_door_detached(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        open: bool,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let block = world
            .resolve_building_ref_with_detached(
                units,
                reference,
                &[],
                detached_unit.as_deref().as_slice(),
                &[],
            )
            .block
            .clone();
        let config = world.defense.blocks[&block.object_id()].clone();
        let mut core = super::block_unit_world::BlockUnitWorldContext {
            world,
            combat,
            units,
            frame,
        };
        super::door::Door::configure(
            &config,
            reference,
            open,
            &mut super::door_context::DoorRuntimeContext {
                core: &mut core,
                detached: None,
                detached_unit,
            },
        );
        Ok(())
    }
    pub fn control_door(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        access: crate::logic::LAccess,
        p1: f64,
    ) -> std::io::Result<bool> {
        let block = &world.resolve_building_ref(units, reference, None).block;
        let Some(config) = world.defense.blocks.get(&block.object_id()).cloned() else {
            return Ok(false);
        };
        if !matches!(&*config.borrow(), DefenseBlock::Door(_)) {
            return Ok(false);
        }
        if access == crate::logic::LAccess::Enabled {
            let mut core = super::block_unit_world::BlockUnitWorldContext {
                world,
                combat,
                units,
                frame,
            };
            super::door::Door::control_enabled(
                &config,
                reference,
                p1,
                &mut super::door_context::DoorRuntimeContext {
                    core: &mut core,
                    detached: None,
                    detached_unit: None,
                },
            )?;
        }
        Ok(true)
    }
    pub fn tapped_door(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
    ) -> std::io::Result<bool> {
        let block = &world.resolve_building_ref(units, reference, None).block;
        let Some(config) = world.defense.blocks.get(&block.object_id()).cloned() else {
            return Ok(false);
        };
        if !matches!(&*config.borrow(), DefenseBlock::Door(_)) {
            return Ok(false);
        }
        let mut core = super::block_unit_world::BlockUnitWorldContext {
            world,
            combat,
            units,
            frame,
        };
        super::door::Door::tapped(
            &config,
            reference,
            &mut super::door_context::DoorRuntimeContext {
                core: &mut core,
                detached: None,
                detached_unit: None,
            },
        )?;
        Ok(true)
    }
    pub fn auto_door_toggle(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        tile: Option<i32>,
        open: bool,
    ) -> std::io::Result<()> {
        let Some(id) = tile
            .and_then(|position| world.tile_at(position))
            .and_then(|tile| tile.build_id())
        else {
            return Ok(());
        };
        let block = &world.buildings[&id].block;
        let Some(config) = world.defense.blocks.get(&block.object_id()).cloned() else {
            return Ok(());
        };
        if !matches!(&*config.borrow(), DefenseBlock::AutoDoor(_)) {
            return Ok(());
        }
        let building = world.buildings.remove(&id).unwrap();
        let mut state = world.defense.states.remove(&id).unwrap();
        let DefenseState::AutoDoor(door) = &mut state else {
            unreachable!()
        };
        let mut core = super::block_unit_world::BlockUnitWorldContext {
            world,
            combat,
            units,
            frame,
        };
        door.set_open(
            &building,
            &config,
            open,
            &mut super::door_context::AutoDoorRuntimeContext {
                core: &mut core,
                detached_unit: None,
            },
        );
        world.defense.states.insert(id, state);
        finish_building_update(world, building);
        Ok(())
    }
    pub fn update_one(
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
        if matches!(
            world.defense.states.get(&id),
            Some(DefenseState::BuildTurret(_))
        ) {
            return Self::update_build_turret(world, combat, units, frame, id, delta);
        }
        if world.defense.turrets.handles(&world.buildings[&id].block) {
            return TurretRuntime::update_one_world(world, combat, units, frame, id, delta);
        }
        let building = world.buildings.remove(&id).unwrap();
        let mut state = world.defense.states.remove(&id).unwrap();
        let (building, result) = Self::update_defense_fields(
            world, combat, units, frame, building, &mut state, delta, None,
        );
        world.defense.states.insert(id, state);
        finish_building_update(world, building);
        result
    }

    /// PayloadConveyor calls next.updateTile() before offering its payload.
    /// Do not repeat Building.update's sleep, time-scale or consumer passes.
    pub(crate) fn update_tile_ref(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &crate::world::BuildingRef,
        delta: f32,
    ) -> std::io::Result<()> {
        let building = world.resolve_building_ref(units, receiver, None);
        let id = building.id;
        let config = world.defense.blocks.get(&building.block.object_id()).cloned();
        if let Some(config) = &config
            && matches!(&*config.borrow(), DefenseBlock::BuildTurret(_))
        {
            return Self::update_build_turret_tile(
                world, combat, units, frame, receiver.clone(), config.clone(), delta,
            );
        }

        let update = |world: &mut World,
                      units: &mut UnitWorld,
                      mut building: Building,
                      state: &mut super::runtime::DefensePayloadState| {
            if let Some(defense) = &mut state.defense {
                Self::update_defense_tile(
                    world, combat, units, frame, building, defense, config.unwrap(), delta, None,
                )
            } else {
                let result = TurretRuntime::update_tile_detached(
                    world, combat, units, frame, &mut building, state, delta, None,
                );
                (building, result)
            }
        };
        if world
            .buildings
            .get(&id)
            .is_some_and(|b| b.reference == *receiver)
        {
            let building = world.buildings.remove(&id).unwrap();
            let mut state = world.defense.detach_payload_state(id);
            let (building, result) = update(world, units, building, &mut state);
            world.defense.restore_payload_state(id, state);
            finish_building_update(world, building);
            result
        } else {
            let (mut payload, location) =
                crate::world::building_ref::take_carried(world, units, receiver).unwrap();
            let (building, result) = update(
                world,
                units,
                payload.build,
                payload.defense.as_deref_mut().unwrap(),
            );
            payload.build = building;
            location.restore(world, units, payload);
            result
        }
    }

    /// BuildPayload.update sets the empty tile first. Building.updatePayload then
    /// runs the usual consumption and updateTile on the original subclass state.
    pub(crate) fn update_payload(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        mut building: Building,
        state: &mut super::runtime::DefensePayloadState,
        delta: f32,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> (Building, std::io::Result<()>) {
        let result = match &mut state.defense {
            Some(DefenseState::BuildTurret(turret)) => Self::update_build_turret_payload(
                world, combat, units, frame, &mut building, turret, delta, detached_unit,
            ),
            Some(defense) => {
                return Self::update_defense_fields(
                    world, combat, units, frame, building, defense, delta, detached_unit,
                );
            }
            None => TurretRuntime::update_detached(
                world, combat, units, frame, &mut building, state, delta, detached_unit,
            ),
        };
        (building, result)
    }

    fn update_defense_fields(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        mut building: Building,
        state: &mut DefenseState,
        delta: f32,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> (Building, std::io::Result<()>) {
        let config = world.defense.blocks[&building.block.object_id()].clone();
        let block = world.resolve_block(&building.block);
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&building);
        consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
        match (&*config.borrow(), &*state) {
            (DefenseBlock::RepairTurret(_), DefenseState::RepairTurret(state)) => {
                consumption.should_consume = state.should_consume(&building)
            }
            (DefenseBlock::RepairTower(_), DefenseState::RepairTower(state)) => {
                consumption.should_consume = state.should_consume()
            }
            (DefenseBlock::Regen(_), DefenseState::Regen(state)) => {
                consumption.should_consume = state.should_consume()
            }
            (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                consumption.should_consume = state.should_consume(config)
            }
            _ => {}
        }
        if let Some(pass) = building.update_consumption(
            block,
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        ) {
            if let Err(error) = pass.finish_with_defense(
                world,
                combat,
                &mut crate::entities::UnitCombatAccess::new(units),
                frame,
                detached_unit.as_deref_mut(),
                Some(&mut building),
                Some(state),
            ) {
                return (building, Err(error));
            }
        }
        if !building.enabled && world.resolve_block(&building.block).no_update_disabled {
            return (building, Ok(()));
        }
        Self::update_defense_tile(
            world, combat, units, frame, building, state, config, delta, detached_unit,
        )
    }

    fn update_defense_tile(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        building: Building,
        state: &mut DefenseState,
        config: Definition<DefenseBlock>,
        delta: f32,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> (Building, std::io::Result<()>) {
        let mut events = Vec::new();
        let mut context = RuntimeContext {
            world,
            frame,
            delta,
            events: &mut events,
        };
        let mut result = Ok(());
        let kind = config_kind(&config);
        let building = match (kind, state) {
            (ExecutionKind::RepairTurret, DefenseState::RepairTurret(state)) => {
                let mut building = building;
                state.update_tile(
                    &mut building,
                    context.world,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    delta,
                    detached_unit,
                );
                building
            }
            (ExecutionKind::RepairTower, DefenseState::RepairTower(state)) => {
                state.update_tile(
                    &building,
                    context.world,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    context.frame,
                    delta,
                    detached_unit,
                );
                building
            }
            (ExecutionKind::Door, DefenseState::Door(_)) => building,
            (ExecutionKind::AutoDoor, DefenseState::AutoDoor(state)) => {
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::door_context::AutoDoorRuntimeContext {
                    core: &mut core,
                    detached_unit,
                };
                result = state.update_tile(&mut building, &config, &mut leaf);
                building
            }
            (ExecutionKind::ShockMine, DefenseState::ShockMine(_)) => building,
            (ExecutionKind::Thruster, DefenseState::Wall { bits, .. }) => {
                if config.with_wall(|wall| wall.autotile) {
                    *bits = neighbor_bits(
                        context.world,
                        &building,
                        context.world.resolve_block(&building.block).size,
                    )
                    .into_iter()
                    .enumerate()
                    .fold(0, |bits, (i, same)| bits | ((same as u8) << i));
                }
                building
            }
            (ExecutionKind::Radar, DefenseState::Radar(state)) => {
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    detached_unit,
                    delta,
                };
                state.update_tile(&building, &config, delta, &mut leaf);
                building
            }
            (ExecutionKind::BaseShield, DefenseState::BaseShield(state)) => {
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    detached_unit,
                    delta,
                };
                result = state.update_tile(&mut building, &config, delta, &mut leaf);
                building
            }
            (ExecutionKind::Shockwave, DefenseState::Shockwave(state)) => {
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    detached_unit,
                    delta,
                };
                result = state.update_tile(&mut building, &config, delta, &mut leaf);
                building
            }
            (ExecutionKind::Regen, DefenseState::Regen(state)) => {
                let shared = context.world.defense.regen_shared.clone();
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    detached_unit,
                    delta,
                };
                result = state.update_tile(
                    &mut building,
                    &config,
                    &mut shared.borrow_mut(),
                    delta,
                    &mut leaf,
                );
                building
            }
            (ExecutionKind::TargetDummy, DefenseState::TargetDummy(state)) => {
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    detached_unit,
                    delta,
                };
                result = state.update_tile(&mut building, &config, delta, &mut leaf);
                building
            }
            (ExecutionKind::Wall, DefenseState::Wall { bits, hit }) => {
                let mut build = WallBuild {
                    base: building,
                    autotile_bits: *bits,
                    hit: *hit,
                };
                if config.with_wall(|wall| wall.autotile) {
                    build.update_autotile_bits(neighbor_bits(
                        context.world,
                        &build.base,
                        context.world.resolve_block(&build.base.block).size,
                    ));
                }
                *bits = build.autotile_bits;
                *hit = build.hit;
                build.base
            }
            (
                ExecutionKind::ShieldWall,
                DefenseState::ShieldWall {
                    bits,
                    hit,
                    shield,
                    radius,
                    break_timer,
                },
            ) => {
                let mut build = ShieldWallBuild {
                    wall: WallBuild {
                        base: building,
                        autotile_bits: *bits,
                        hit: *hit,
                    },
                    shield: *shield,
                    shield_radius: *radius,
                    break_timer: *break_timer,
                };
                let can_consume = build.wall.base.potential_efficiency > 0.0;
                {
                    let definition = config.borrow();
                    let DefenseBlock::ShieldWall(shield) = &*definition else {
                        unreachable!()
                    };
                    build.update_tile(shield, delta, can_consume);
                }
                if config.with_wall(|wall| wall.autotile) {
                    build.wall.update_autotile_bits(neighbor_bits(
                        context.world,
                        &build.wall.base,
                        context.world.resolve_block(&build.wall.base.block).size,
                    ));
                }
                *bits = build.wall.autotile_bits;
                *hit = build.wall.hit;
                *shield = build.shield;
                *radius = build.shield_radius;
                *break_timer = build.break_timer;
                build.wall.base
            }
            (
                ExecutionKind::Mend,
                DefenseState::Mend {
                    heat,
                    charge,
                    phase_heat,
                    smooth_efficiency,
                },
            ) => {
                let mut build = MendBuild {
                    base: building,
                    heat: *heat,
                    charge: *charge,
                    phase_heat: *phase_heat,
                    smooth_efficiency: *smooth_efficiency,
                };
                build.update_tile(&config, delta, &mut context);
                *heat = build.heat;
                *charge = build.charge;
                *phase_heat = build.phase_heat;
                *smooth_efficiency = build.smooth_efficiency;
                build.base
            }
            (
                ExecutionKind::Overdrive,
                DefenseState::Overdrive {
                    heat,
                    charge,
                    phase_heat,
                    smooth_efficiency,
                    use_progress,
                },
            ) => {
                let mut build = OverdriveBuild {
                    base: building,
                    heat: *heat,
                    charge: *charge,
                    phase_heat: *phase_heat,
                    smooth_efficiency: *smooth_efficiency,
                    use_progress: *use_progress,
                };
                build.update_tile(&config, delta, &mut context);
                *heat = build.heat;
                *charge = build.charge;
                *phase_heat = build.phase_heat;
                *smooth_efficiency = build.smooth_efficiency;
                *use_progress = build.use_progress;
                build.base
            }
            (
                ExecutionKind::Force,
                DefenseState::Force {
                    broken,
                    buildup,
                    radscl,
                    hit,
                    warmup,
                    phase_heat,
                },
            ) => {
                let mut build = ForceBuild {
                    base: building,
                    broken: *broken,
                    buildup: *buildup,
                    radscl: *radscl,
                    hit: *hit,
                    warmup: *warmup,
                    phase_heat: *phase_heat,
                };
                let mut force_context = ForceRuntimeContext {
                    common: &mut context,
                    combat,
                    units,
                    config: &config,
                    detached_unit,
                };
                result = build.update_tile(&config, delta, &mut force_context);
                *broken = build.broken;
                *buildup = build.buildup;
                *radscl = build.radscl;
                *hit = build.hit;
                *warmup = build.warmup;
                *phase_heat = build.phase_heat;
                build.base
            }
            _ => unreachable!("defense configuration changed without replacing its building"),
        };
        context.world.defense.events.append(context.events);
        (building, result)
    }
}

struct WallPostRuntimeContext<'a, 'units, 'frame, 'services> {
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    units: &'a mut crate::entities::UnitCombatAccess<'units>,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    reference: &'a crate::world::BuildingRef,
    detached_unit: Option<&'a mut crate::entities::Unit>,
    detached_building: Option<&'a mut Building>,
}
impl super::wall::WallPostContext for WallPostRuntimeContext<'_, '_, '_, '_> {
    fn building(&self) -> &Building {
        super::block_unit_world::resolve_building(
            self.world,
            self.units,
            self.reference,
            self.detached_unit.as_deref(),
            self.detached_building.as_deref(),
        )
    }
    fn hit(&mut self) {
        crate::world::building_ref::with_building_ref_detached(
            self.world,
            self.units.world,
            self.reference,
            self.detached_unit.as_deref_mut(),
            |target, world, _, _| {
                let state = match target {
                    crate::world::building_ref::BuildingRefTarget::Live(id) => {
                        world.defense.states.get_mut(&id).unwrap()
                    }
                    crate::world::building_ref::BuildingRefTarget::Payload(payload) => {
                        payload.defense.as_mut().unwrap().defense.as_mut().unwrap()
                    }
                };
                match state {
                    DefenseState::Wall { hit, .. } | DefenseState::ShieldWall { hit, .. } => {
                        *hit = 1.0
                    }
                    _ => unreachable!(),
                }
            },
        );
    }
    fn chance(&mut self, probability: f64) -> bool {
        self.world.rng.chance(probability)
    }
    fn lightning(
        &mut self,
        definition: &Definition<DefenseBlock>,
        rotation: f32,
    ) -> std::io::Result<()> {
        let building = self.building();
        let (team, x, y) = (building.team, building.x, building.y);
        let (color, damage, length) = definition.with_wall(|wall| {
            (
                wall.lightning_color,
                wall.lightning_damage,
                wall.lightning_length,
            )
        });
        self.combat.create_lightning_internal(
            self.world,
            self.units,
            self.detached_unit.as_deref_mut(),
            team,
            color,
            damage,
            x,
            y,
            rotation,
            length,
            self.frame,
        )
    }
    fn sound(&mut self, name: &str) {
        let building = self.building();
        let (x, y) = (building.x, building.y);
        self.world.defense.events.push(DefenseEvent::Sound {
            name: name.into(),
            x,
            y,
            pitch: self.world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
    }
}
pub(super) fn neighbor_bits(world: &World, building: &Building, size: i32) -> [bool; 8] {
    let directions = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    std::array::from_fn(|i| {
        let (dx, dy) = directions[i];
        world
            .build(building.tile_x() + dx * size, building.tile_y() + dy * size)
            .is_some_and(|other| other.block == building.block && other.team == building.team)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::settings::Settings,
        content::UnitTypes,
        core::{
            Logic,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices},
        },
        entities::bullet::BasicBulletType,
        game::{Universe, team::SHARDED},
        net::{Net, administration::Administration},
        service::AchievementContext,
        type_::{Item, UnitType},
        world::{
            BlockClass, BlockStore,
            blocks::{
                defense::{
                    ShieldWall,
                    turrets::{
                        ItemTurret, PayloadAmmoTurret, TurretDefinition, TurretSpecialState,
                    },
                },
                environment::{AirBlock, EnvironmentBlock},
                payloads::{BuildPayload, Payload, PayloadContent, PayloadDefinition, PayloadLoader},
            },
        },
    };

    #[test]
    fn carried_defense_updates_shield_and_loaded_turret_without_placing_them() -> std::io::Result<()>
    {
        let mut blocks = BlockStore::new();
        let mut block = Block::new(0, "air");
        let floor = AirBlock::new(&mut block);
        let air = blocks.declare(block, BlockClass::AirBlock);
        let mut block = Block::new(1, "shield");
        let mut wall = ShieldWall::new(&mut block);
        wall.init(&mut block);
        let shield = blocks.declare(block, BlockClass::ShieldWall);
        let mut block = Block::new(2, "turret");
        let mut turret = PayloadAmmoTurret::new(&mut block);
        turret.heat_requirement = 2.0;
        let ammunition = PayloadContent::Unit(0);
        turret.ammo([(ammunition.clone(), 0)]);
        let mut bullet = BasicBulletType::new(2.0, 3.0);
        bullet.range_change = 8.0;
        let bullet = bullet.into();
        turret.init(&mut block, std::slice::from_ref(&bullet));
        block.init_consumers(&[], &[]);
        let gun = blocks.declare(block, BlockClass::PayloadAmmoTurret);
        let items = vec![Item::new(0, "copper", Color::WHITE)];
        let mut block = Block::new(3, "item-turret");
        let mut item_turret = ItemTurret::new(&mut block);
        item_turret.ammo_types = vec![(0, 0)];
        item_turret.init(&mut block, std::slice::from_ref(&bullet));
        block.init_consumers(&items, &[]);
        let item_gun = blocks.declare(block, BlockClass::ItemTurret);
        let mut block = Block::new(4, "loader");
        let mut loader = PayloadLoader::new(&mut block);
        loader.init(&mut block);
        block.init_consumers(&items, &[]);
        let loader_block = blocks.declare(block, BlockClass::PayloadLoader);
        let mut logic = Logic::new(World::new(blocks, items.len(), 0), Vec::new(), 65);
        let world = &mut logic.world;
        world.items = items;
        world.environment.definitions.insert(
            air.object_id(),
            Definition::new(air, EnvironmentBlock::Air(floor)),
        );
        world.resize(1, 1);
        world
            .defense
            .register(&shield, DefenseBlock::ShieldWall(wall));
        world
            .defense
            .turrets
            .register(&gun, TurretDefinition::PayloadAmmo(turret));
        world
            .defense
            .turrets
            .register(&item_gun, TurretDefinition::Item(item_turret));
        world.payloads.definitions.insert(
            loader_block.object_id(),
            Definition::new(loader_block.clone(), PayloadDefinition::Loader(loader)),
        );
        let units = &mut logic.units;
        units.unit_types.insert(
            UnitTypes::BLOCK,
            UnitType::new(UnitTypes::BLOCK, "block").into(),
        );
        logic.combat.allocate_definition(bullet);
        let mut settings = Settings::new();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut Net::default(),
            net_server: &mut NetServer::new(Administration::load(&settings)?, false),
            net_client: None,
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 0),
            registry: &Default::default(),
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        let mut frame = UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut services,
        };
        frame.state.rules.fog = true;
        frame.fog.ensure_team(SHARDED).dynamic_updated = false;
        for block in [&shield, &gun, &item_gun] {
            frame.state.rules.teams.get_mut(SHARDED).cheat = block == &item_gun;
            let mut carried = BuildPayload::new(
                world.resolve_block(block),
                SHARDED,
                (world.item_count, 0),
                0,
                world.empty_tile_ref(),
            );
            carried.initialize_state(world, units);
            let reference = carried.build.object_ref();
            let fields = carried.defense.as_mut().unwrap();
            if block == &gun {
                let turret = fields.turret.as_mut().unwrap();
                turret.heat_req = 3.0;
                let TurretSpecialState::PayloadAmmo(ammo) = &mut turret.special else {
                    unreachable!()
                };
                ammo.handle_payload(ammunition.clone());
            }
            let updated = Payload::Build(carried)
                .update(
                    world,
                    units,
                    &mut logic.combat,
                    &mut frame,
                    None,
                    None,
                    Some(5),
                    1.0,
                )
                .map_err(|(error, _)| std::io::Error::other(error))?;
            let Payload::Build(payload) = updated else {
                unreachable!()
            };
            assert_eq!(payload.build.object_ref(), reference);
            assert_eq!(payload.build.tile_ref(), &world.empty_tile_ref());
            assert_eq!(payload.build.optional_efficiency, 1.0);
            assert_eq!(
                payload.build.efficiency,
                if block == &gun { 1.5 } else { 1.0 }
            );
            assert!(world.buildings.is_empty());
            assert!(world.defense.states.is_empty());
            assert!(world.defense.turrets.states.is_empty());
            if block == &item_gun {
                let fields = payload.defense.as_ref().unwrap();
                assert_eq!(fields.turret.as_ref().unwrap().total_ammo, 0);
                let id = payload.build.id;
                let resupplied = std::rc::Rc::new(std::cell::Cell::new(false));
                let fired = resupplied.clone();
                frame.services.events.run(
                    crate::game::event_type::Trigger::ResupplyTurret,
                    move |_, context| {
                        assert_eq!(context.world.defense.turrets.states[&id].total_ammo, 0);
                        fired.set(true);
                        Ok(())
                    },
                );
                payload.place(
                    world,
                    0,
                    0,
                    0,
                    &mut logic.combat,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    &mut frame,
                )?;
                assert!(resupplied.get());
                assert_eq!(world.buildings[&id].object_ref(), reference);
                assert_eq!(world.defense.turrets.states[&id].total_ammo, 2);
                continue;
            }
            let fields = payload.defense.unwrap();
            if block == &shield {
                let Some(DefenseState::ShieldWall { radius, .. }) = fields.defense else {
                    unreachable!()
                };
                assert_eq!(radius, 0.12);
            } else {
                let turret = fields.turret.unwrap();
                assert_eq!(turret.total_ammo, 1);
                assert_eq!(turret.reload_counter, 1.5);
                assert_eq!(turret.last_range_change, 8.0);
                assert!(frame.fog.data(SHARDED).unwrap().dynamic_updated);
                assert!(!units.block_units[&turret.control_unit_id].unit.added);
            }
        }

        // A loader calls handleItem on its carried turret, before its own item
        // is removed. Both original objects remain visible to the listener.
        let mut loader = BuildPayload::new(
            world.resolve_block(&loader_block),
            SHARDED,
            (world.item_count, 0),
            0,
            world.empty_tile_ref(),
        );
        loader.initialize_state(world, units);
        loader.build.items.as_mut().unwrap().add(0, 1);
        let mut gun = BuildPayload::new(
            world.resolve_block(&item_gun),
            SHARDED,
            (world.item_count, 0),
            0,
            world.empty_tile_ref(),
        );
        gun.initialize_state(world, units);
        let source = loader.build.object_ref();
        let target = gun.build.object_ref();
        loader.payloads.as_mut().unwrap().put(Payload::Build(gun));
        frame.services.events = Default::default();
        let resupplied = std::rc::Rc::new(std::cell::Cell::new(false));
        let fired = resupplied.clone();
        frame.services.events.run(
            crate::game::event_type::Trigger::ResupplyTurret,
            move |_, context| {
                assert_eq!(context.building(&source).items.as_ref().unwrap().get(0), 1);
                let gun = context
                    .world
                    .building_ref_parts(context.units.world)
                    .find_payload(&target)
                    .unwrap();
                let fields = gun.defense.as_ref().unwrap();
                assert_eq!(fields.turret.as_ref().unwrap().total_ammo, 0);
                fired.set(true);
                Ok(())
            },
        );
        world.time = 2.0;
        let updated = Payload::Build(loader)
            .update(
                world,
                units,
                &mut logic.combat,
                &mut frame,
                None,
                None,
                Some(5),
                1.0,
            )
            .map_err(|(error, _)| std::io::Error::other(error))?;
        let Payload::Build(loader) = updated else {
            unreachable!()
        };
        assert!(resupplied.get());
        assert_eq!(loader.build.items.as_ref().unwrap().total(), 0);
        let Payload::Build(gun) = loader.payloads.as_ref().unwrap().payload().unwrap() else {
            unreachable!()
        };
        let fields = gun.defense.as_ref().unwrap();
        assert_eq!(fields.turret.as_ref().unwrap().total_ammo, 2);
        Ok(())
    }
}
