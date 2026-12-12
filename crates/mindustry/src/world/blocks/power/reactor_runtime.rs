// Source: core/src/mindustry/world/blocks/power/NuclearReactor.java
// Source: core/src/mindustry/world/blocks/power/ImpactReactor.java

use std::io;

use crate::{
    TilePosition,
    arc::{graphics::Color, math::Rand},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    game::event_type::Trigger,
    world::{
        Block, Building, BuildingRef,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::{LogisticsBlock, LogisticsState},
        },
        building_ref::BuildingRefPartsMut,
        consumers::{ConsumerContext, ConsumptionState},
    },
};

/// The carrier remains the original Unit while its update is detached from
/// Groups.unit; its complete BuildPayload stays in the original payload slot.
pub(crate) fn with_reactor_detached<R>(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    visit: impl FnOnce(
        &mut Building,
        &mut LogisticsState,
        &Block,
        &LogisticsBlock,
        ConsumerContext<'_>,
        f32,
        &mut Rand,
    ) -> R,
) -> R {
    let live = world
        .buildings
        .values()
        .find(|building| building.reference == *reference)
        .map(|building| building.id);
    if let Some(id) = live {
        let building = world.buildings.get_mut(&id).unwrap();
        let block = building.block.clone();
        let definition = world.logistics.definitions[&block.object_id()].borrow();
        return visit(
            building,
            world.logistics.states.get_ref_mut(reference).unwrap(),
            world.blocks.resolve(&block),
            &definition,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
            world.time,
            &mut world.rng,
        );
    }
    let units = &mut *access.world;
    let payload = BuildingRefPartsMut {
        buildings: &mut world.buildings,
        retired_buildings: &mut world.retired_buildings,
        payloads: &mut world.payloads.states,
        units: &mut units.units,
        block_units: &mut units.block_units,
        retired_units: &mut units.retired_units,
    }
    .find_payload(reference, detached_unit, None)
    .unwrap();
    let block = payload.build.block.clone();
    let definition = world.logistics.definitions[&block.object_id()].borrow();
    visit(
        &mut payload.build,
        payload.logistics.as_deref_mut().unwrap(),
        world.blocks.resolve(&block),
        &definition,
        ConsumerContext {
            items: &world.items,
            liquids: &world.liquids,
        },
        world.time,
        &mut world.rng,
    )
}

/// Building.updatePayload runs consumption before the reactor's updateTile.
/// Its Building and subclass state remain visible to synchronous callbacks.
fn prepare_payload_update(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    delta: f32,
    detached_unit: Option<&mut Unit>,
) -> bool {
    with_reactor_detached(
        world,
        access,
        reference,
        detached_unit,
        |building, _, block, _, content, _, _| {
            building.update_time_scale(delta);
            let mut consumption = ConsumptionState::base(building);
            consumption.cheating = frame.state.rules.borrow().teams.get(building.team).cheat;
            building.update_consumption(block, delta, consumption, content);
            building.enabled || !block.no_update_disabled
        },
    )
}

pub fn update_nuclear(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    position: TilePosition,
    delta: f32,
) -> io::Result<()> {
    let reference = world.build_at(position).unwrap().object_ref();
    update_nuclear_ref(world, combat, access, frame, &reference, delta, None)
}

pub fn update_nuclear_payload_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    if prepare_payload_update(world, access, frame, reference, delta, detached_unit.as_deref_mut()) {
        update_nuclear_ref(world, combat, access, frame, reference, delta, detached_unit)?;
    }
    Ok(())
}

/// Both placed and carried reactors execute the same phases on the original
/// BuildingRef. A listener can move/remove it before the next phase resolves it.
fn update_nuclear_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let smoke = with_reactor_detached(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        |building, state, block, config, content, time, random| {
            let LogisticsBlock::NuclearReactor(config) = config else {
                unreachable!()
            };
            let LogisticsState::NuclearReactor(state) = state else {
                unreachable!()
            };
            state.begin_update(config, building, block, content, time, delta, random)
        },
    );
    if let Some([x, y]) = smoke {
        frame.emit_plain_effect(&world.timers, "reactorsmoke", x, y, 0.0, Color::WHITE);
    }
    let overheated = with_reactor_detached(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        |building, state, _, config, _, _, _| {
            let LogisticsBlock::NuclearReactor(config) = config else {
                unreachable!()
            };
            let LogisticsState::NuclearReactor(state) = state else {
                unreachable!()
            };
            state.finish_update(config, building, delta)
        },
    );
    if overheated {
        frame.fire_trigger_with_detached(
            world, access, combat, Trigger::ThoriumReactorOverheat,
            detached_unit.as_deref_mut(), None,
        )?;
        block_unit_world::kill_building_ref(
            world, combat, access, frame, reference, detached_unit, None,
        )?;
    }
    Ok(())
}

pub fn update_impact(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    position: TilePosition,
    delta: f32,
) -> io::Result<()> {
    let reference = world.build_at(position).unwrap().object_ref();
    update_impact_ref(world, combat, access, frame, &reference, delta, None)
}

pub fn update_impact_payload_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    if prepare_payload_update(world, access, frame, reference, delta, detached_unit.as_deref_mut()) {
        update_impact_ref(world, combat, access, frame, reference, delta, detached_unit)?;
    }
    Ok(())
}

fn update_impact_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let update = with_reactor_detached(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        |building, state, block, config, _, _, _| {
            let LogisticsBlock::ImpactReactor(config) = config else {
                unreachable!()
            };
            let LogisticsState::ImpactReactor(state) = state else {
                unreachable!()
            };
            state.begin_update(config, building, block, delta)
        },
    );
    if update.impact_power {
        frame.fire_trigger_with_detached(
            world, access, combat, Trigger::ImpactPower,
            detached_unit.as_deref_mut(), None,
        )?;
    }
    with_reactor_detached(
        world,
        access,
        reference,
        detached_unit,
        |building, state, block, config, content, time, _| {
            let LogisticsBlock::ImpactReactor(config) = config else {
                unreachable!()
            };
            let LogisticsState::ImpactReactor(state) = state else {
                unreachable!()
            };
            state.finish_update(config, building, block, content, time, delta, update.active);
        },
    );
    Ok(())
}
