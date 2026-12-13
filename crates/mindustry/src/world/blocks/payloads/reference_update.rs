// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/liquid/LiquidRouter.java
// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        BuildingRef, consumers::ConsumptionState,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::{LogisticsBlock, LogisticsBlockKind, transport_update_refs},
            liquid::{transfer_refs::dump_liquid_ref, update_refs::conduit},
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
            LogisticsBlockKind::LiquidRouter
                | LogisticsBlockKind::Conduit
                | LogisticsBlockKind::ArmoredConduit
                | LogisticsBlockKind::StackConveyor
                | LogisticsBlockKind::VariableReactor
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
    mut detached_unit: Option<&mut Unit>,
) -> io::Result<()> {
    let building =
        block_unit_world::resolve_building(world, access, receiver, detached_unit.as_deref(), None);
    let definition = world.logistics.definitions[&building.block.object_id()].clone();

    // Retain the same configuration handle, but no RefCell guard across the
    // synchronous update. The family helper reborrows its original receiver.
    let kind = definition.borrow().kind();
    match kind {
        kind if kind.is_bridge() || matches!(
            kind,
            LogisticsBlockKind::LiquidRouter
                | LogisticsBlockKind::Conduit
                | LogisticsBlockKind::ArmoredConduit
                | LogisticsBlockKind::StackConveyor
        ) => {
            // The carried building runs updateTile before the loader asks it to
            // accept input. Keep the receiver visible during transfer callbacks.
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
            if !update_tile {
                return Ok(());
            }
            match kind {
                LogisticsBlockKind::StackConveyor => transport_update_refs::stack_conveyor(
                    world, combat, access, frame, receiver, &definition, delta,
                ),
                LogisticsBlockKind::LiquidRouter => {
                    let liquid = block_unit_world::resolve_building(
                        world, access, receiver, detached_unit.as_deref(), None,
                    ).liquids.as_ref().unwrap().current().clone();
                    dump_liquid_ref(
                        world, combat, access, frame, receiver, &liquid, 2.0, -1, detached_unit, None,
                    )
                }
                LogisticsBlockKind::Conduit | LogisticsBlockKind::ArmoredConduit => {
                    let leaks = match &*definition.borrow() {
                        LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => config.leaks,
                        _ => unreachable!(),
                    };
                    conduit(world, combat, access, frame, receiver, leaks, delta)
                }
                _ => kind.update_bridge_ref(
                    world, combat, access, frame, receiver, &definition, delta, detached_unit,
                ),
            }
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
