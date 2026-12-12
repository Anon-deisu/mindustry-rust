// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        BuildingRef, consumers::ConsumptionState,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::LogisticsBlockKind,
            power::{consume_runtime, reactor_runtime, variable_runtime},
        },
    },
};
use std::io;

/// These updates invoke synchronous lifecycle callbacks. Keep the full payload
/// in its original holder rather than taking its Building away from its state.
pub(crate) fn needs_reference_update(kind: LogisticsBlockKind) -> bool {
    kind.is_bridge()
        || matches!(
            kind,
            LogisticsBlockKind::VariableReactor
                | LogisticsBlockKind::NuclearReactor
                | LogisticsBlockKind::ImpactReactor
                | LogisticsBlockKind::ConsumeGenerator
                | LogisticsBlockKind::HeaterGenerator
                | LogisticsBlockKind::ThermalGenerator
        )
}

pub(crate) fn update_payload_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
    unit_holder: bool,
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let building =
        block_unit_world::resolve_building(world, access, receiver, detached_unit.as_deref(), None);
    let block = world.resolve_block(&building.block);
    if unit_holder
        && (!block.update_in_units
            || (!frame.state.rules.borrow().unit_payload_update && !block.always_update_in_units))
    {
        return Ok(());
    }
    let definition = world.logistics.definitions[&building.block.object_id()].clone();
    let empty_tile = world.empty_tile_ref();
    block_unit_world::resolve_building_mut(
        world,
        access,
        receiver,
        detached_unit.as_deref_mut(),
        None,
    )
    .bind_tile_ref(empty_tile);

    // Retain the same configuration handle, but no RefCell guard across the
    // synchronous update. The family helper reborrows its original receiver.
    let kind = definition.borrow().kind();
    match kind {
        kind if kind.is_bridge() => {
            // PayloadBlock updates the carried bridge before PayloadLoader asks
            // it to accept its own input. Never look up the bridge by emptyTile.
            let update_tile = reactor_runtime::with_reactor_detached(
                world,
                access,
                receiver,
                detached_unit.as_deref_mut(),
                |building, state, block, _, content, _, _| {
                    building.update_time_scale(delta);
                    let mut consumption = ConsumptionState::base(building);
                    consumption.should_consume = state.should_consume(building);
                    consumption.cheating = frame.state.rules.borrow().teams.get(building.team).cheat;
                    building.update_consumption(block, delta, consumption, content);
                    building.enabled || !block.no_update_disabled
                },
            );
            if update_tile {
                kind.update_bridge_ref(
                    world, combat, access, frame, receiver, &definition, delta, detached_unit,
                )?;
            }
            Ok(())
        }
        LogisticsBlockKind::NuclearReactor => reactor_runtime::update_nuclear_payload_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            delta,
            detached_unit,
        ),
        LogisticsBlockKind::ImpactReactor => reactor_runtime::update_impact_payload_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            delta,
            detached_unit,
        ),
        LogisticsBlockKind::VariableReactor => variable_runtime::update_payload_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            delta,
            detached_unit,
        ),
        LogisticsBlockKind::ConsumeGenerator | LogisticsBlockKind::HeaterGenerator => {
            consume_runtime::update_payload_ref(
                world,
                combat,
                access,
                frame,
                receiver,
                delta,
                detached_unit,
            )
        }
        LogisticsBlockKind::ThermalGenerator => world.update_thermal_generator_payload_ref(
            combat,
            access,
            frame,
            receiver,
            delta,
            detached_unit,
        ),
        _ => unreachable!("reference payload update is dispatched by its canonical type"),
    }
}
