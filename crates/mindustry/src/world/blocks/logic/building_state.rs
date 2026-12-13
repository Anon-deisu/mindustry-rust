// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
use super::runtime::{LogicRuntime, LogicState};
use crate::{core::World, entities::UnitWorld, world::BuildingRef};

/// Borrow the logic subclass state owned by this original Building object.
pub(crate) fn logic_state<'a>(
    runtime: &'a LogicRuntime,
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> Option<&'a LogicState> {
    if let Some(building) = world
        .buildings
        .values()
        .find(|building| building.reference == *reference)
    {
        runtime.states.get(&building.id)
    } else {
        world
            .building_ref_parts(units)
            .find_payload(reference)
            .unwrap()
            .logic
            .as_deref()
    }
}

/// Mutably borrow the same state bundle after map removal or payload transfer.
pub(crate) fn logic_state_mut<'a>(
    runtime: &'a mut LogicRuntime,
    world: &'a mut World,
    units: &'a mut UnitWorld,
    reference: &BuildingRef,
) -> Option<&'a mut LogicState> {
    let live = world
        .buildings
        .values()
        .find(|building| building.reference == *reference)
        .map(|building| building.id);
    if let Some(id) = live {
        runtime.states.get_mut(&id)
    } else {
        world
            .building_ref_parts_mut(units)
            .find_payload(reference, None, None)
            .unwrap()
            .logic
            .as_deref_mut()
    }
}
