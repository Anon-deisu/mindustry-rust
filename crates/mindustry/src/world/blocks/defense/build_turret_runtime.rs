// Source: core/src/mindustry/world/blocks/defense/BuildTurret.java
use super::{
    block_unit_world::BlockUnitWorldContext,
    build_turret_context::BuildTurretRuntimeContext,
    runtime::{DefenseRuntime, DefenseState},
};
use crate::{
    EntityId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld},
    world::consumers::{ConsumerContext, ConsumptionState},
};

impl DefenseRuntime {
    pub fn build_turret_placed_ref(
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
            |target, world, _, _| {
                let (building, state) = match target {
                    BuildingRefTarget::Live(id) => {
                        (&world.buildings[&id], world.defense.states.get_mut(&id))
                    }
                    BuildingRefTarget::Payload(payload) => (
                        &payload.build,
                        payload
                            .defense
                            .as_mut()
                            .and_then(|state| state.defense.as_mut()),
                    ),
                };
                if let Some(DefenseState::BuildTurret(state)) = state {
                    let definition = world.defense.blocks[&building.block.object_id()].borrow();
                    let super::runtime::DefenseBlock::BuildTurret(config) = &*definition else {
                        unreachable!()
                    };
                    state.base.placed(&config.base);
                }
            },
        );
    }

    pub fn update_build_turret_payload(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        building: &mut crate::world::Building,
        state: &mut super::build_turret::BuildTurretBuild,
        delta: f32,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let reference = building.object_ref();
        let definition = world.defense.blocks[&building.block.object_id()].clone();
        let block = world.resolve_block(&building.block);
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(building);
        consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
        consumption.should_consume = !units
            .resolve_ref(world, &state.unit, detached_unit.as_deref())
            .plans
            .is_empty()
            && !building.is_heal_suppressed(block.suppressable, world.time);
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
        let mut core = BlockUnitWorldContext {
            world,
            combat,
            units,
            frame,
        };
        state.update_tile(
            &reference,
            &definition,
            delta,
            &mut BuildTurretRuntimeContext {
                core: &mut core,
                delta,
                detached_building: Some(building),
                detached_unit,
            },
        )
    }

    pub(super) fn update_build_turret(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        delta: f32,
    ) -> std::io::Result<()> {
        let reference = world.buildings[&id].object_ref();
        let definition = world.defense.blocks[&world.buildings[&id].block.object_id()].clone();
        let DefenseState::BuildTurret(state) = &world.defense.states[&id] else {
            unreachable!()
        };
        let should_consume = !units.resolve_ref(world, &state.unit, None).plans.is_empty()
            && !world.buildings[&id].is_heal_suppressed(
                world
                    .resolve_block(&world.buildings[&id].block)
                    .suppressable,
                world.time,
            );
        let building = world.buildings.get_mut(&id).unwrap();
        let block = world.blocks.resolve(&building.block);
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(building);
        consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
        consumption.should_consume = should_consume;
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
                None,
                None,
            )?;
        }
        let building = world.resolve_building_ref(units, &reference, None);
        if !building.enabled && world.resolve_block(&building.block).no_update_disabled {
            return Ok(());
        }
        Self::update_build_turret_tile(world, combat, units, frame, reference, definition, delta)
    }

    pub(super) fn update_build_turret_tile(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: crate::world::BuildingRef,
        definition: crate::world::Definition<super::runtime::DefenseBlock>,
        delta: f32,
    ) -> std::io::Result<()> {
        // Build/BuilderComp validation must see the actual building in World.
        let mut state = crate::world::building_ref::with_building_ref(
            world,
            units,
            &reference,
            |target, world, _| match target {
                crate::world::building_ref::BuildingRefTarget::Live(id) => {
                    world.defense.states.remove(&id).unwrap()
                }
                crate::world::building_ref::BuildingRefTarget::Payload(payload) => {
                    payload.defense.as_mut().unwrap().defense.take().unwrap()
                }
            },
        );
        let DefenseState::BuildTurret(turret) = &mut state else {
            unreachable!()
        };
        let mut core = BlockUnitWorldContext {
            world,
            combat,
            units,
            frame,
        };
        let result = turret.update_tile(
            &reference,
            &definition,
            delta,
            &mut BuildTurretRuntimeContext {
                core: &mut core,
                delta,
                detached_building: None,
                detached_unit: None,
            },
        );
        crate::world::building_ref::with_building_ref(
            world,
            units,
            &reference,
            |target, world, _| match target {
                crate::world::building_ref::BuildingRefTarget::Live(id) => {
                    world.defense.states.insert(id, state);
                }
                crate::world::building_ref::BuildingRefTarget::Payload(payload) => {
                    payload.defense.as_mut().unwrap().defense = Some(state);
                }
            },
        );
        result
    }
}
