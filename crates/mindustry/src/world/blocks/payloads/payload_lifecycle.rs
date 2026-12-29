// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/world/blocks/payloads/Payload.java
use super::{Payload, PayloadState};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{Building, BuildingRef, blocks::defense::block_unit_world},
};
use std::io;

fn state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
    detached_building: Option<&'a Building>,
) -> Option<&'a PayloadState> {
    let building = block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit,
        detached_building,
    );
    if !world
        .payloads
        .definitions
        .contains_key(&building.block.object_id())
    {
        return None;
    }
    if world
        .buildings
        .get(&building.id)
        .is_some_and(|building| building.reference == *reference)
        || detached_building.is_some_and(|building| building.reference == *reference)
    {
        Some(&world.payloads.states[&building.id])
    } else {
        let payload = detached_unit
            .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
            .or_else(|| block_unit_world::building_ref_parts(world, access).find_payload(reference))
            .unwrap();
        Some(payload.payloads.as_deref().unwrap())
    }
}

/// The inherited payload hook destroys only the source main field; a
/// deconstructor's separate deconstructing field is not part of this method.
pub fn on_destroyed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let child = state(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .and_then(PayloadState::payload)
    .and_then(|payload| match payload {
        Payload::Build(payload) => Some(payload.build.object_ref()),
        // UnitPayload inherits Payload.destroyed's empty body.
        Payload::Unit(_) => None,
    });
    if let Some(child) = child {
        destroy_build_payload(
            world,
            combat,
            access,
            frame,
            &child,
            detached_unit,
            detached_building,
        )?;
    }
    Ok(())
}

/// BuildPayload.destroyed keeps the same building in its owner's payload slot.
pub(crate) fn destroy_build_payload(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    child: &BuildingRef,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    block_unit_world::resolve_building_mut(
        world,
        access,
        child,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )
    .dead = true;
    block_unit_world::on_destroyed(
        world,
        combat,
        access,
        frame,
        child,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    )?;
    block_unit_world::after_destroyed(
        world,
        combat,
        access,
        frame,
        child,
        detached_unit,
        detached_building,
    )
}
