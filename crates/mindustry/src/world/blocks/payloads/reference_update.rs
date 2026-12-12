// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
use super::{Payload, PayloadRef};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        BuildingRef,
        blocks::{
            defense::block_unit_world,
            distribution::runtime::{LogisticsBlock, LogisticsBlockKind},
            power::{consume_runtime, reactor_runtime, variable_runtime},
        },
    },
};
use std::io;

/// These updates invoke synchronous lifecycle callbacks. Keep the full payload
/// in its original holder rather than taking its Building away from its state.
pub(crate) fn needs_reference_update(
    payload: &PayloadRef, world: &World, units: &crate::entities::UnitWorld,
    detached: Option<&Unit>,
) -> Option<BuildingRef> {
    let reference = match &*payload.borrow() {
        Payload::Build(payload) => payload.build.clone(),
        Payload::Unit(_) => return None,
    };
    let building = world.resolve_building_ref_with_detached(units, &reference, &[], detached.as_slice(), &[]);
    world.logistics.definitions.get(&building.block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(),
            LogisticsBlock::VariableReactor(_) | LogisticsBlock::NuclearReactor(_)
            | LogisticsBlock::ImpactReactor(_) | LogisticsBlock::ConsumeGenerator(_)
            | LogisticsBlock::HeaterGenerator(_) | LogisticsBlock::ThermalGenerator(_)))
        .then_some(reference)
}

pub(crate) fn update_power_payload_ref(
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
