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
        consumers::ConsumerContext,
    },
};

/// Each phase borrows the original Building and its canonical subclass state.
/// A listener may move that object into a payload or retire it; the next phase
/// resolves the same BuildingRef instead of writing into its former tile.
pub(crate) fn with_reactor<R>(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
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
    with_reactor_detached(world, access, reference, None, visit)
}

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

pub fn update_nuclear(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    position: TilePosition,
    delta: f32,
) -> io::Result<()> {
    let reference = world.build_at(position).unwrap().object_ref();
    let smoke = with_reactor(
        world,
        access,
        &reference,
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
    let overheated = with_reactor(
        world,
        access,
        &reference,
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
        frame.fire_trigger(world, access, combat, Trigger::ThoriumReactorOverheat)?;
        block_unit_world::kill_building_ref(world, combat, access, frame, &reference, None, None)?;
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
    let update = with_reactor(
        world,
        access,
        &reference,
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
        frame.fire_trigger(world, access, combat, Trigger::ImpactPower)?;
    }
    with_reactor(
        world,
        access,
        &reference,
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
