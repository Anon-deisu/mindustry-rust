//! Read-only UI access to the same live, retired or carried building subtype.
use crate::{
    core::World,
    entities::UnitWorld,
    world::{BuildingRef, blocks::logic::runtime::LogicState},
};

pub(crate) fn logic_state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> &'a LogicState {
    if let Some(payload) = world.building_ref_parts(units).find_payload(reference) {
        payload.logic.as_deref().unwrap()
    } else {
        let building = world.resolve_building_ref(units, reference, None);
        &world.processors.states[&building.id]
    }
}

pub(crate) fn payload_state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> &'a crate::world::blocks::payloads::PayloadState {
    if let Some(payload) = world.building_ref_parts(units).find_payload(reference) {
        payload.payloads.as_deref().unwrap()
    } else {
        let building = world.resolve_building_ref(units, reference, None);
        &world.payloads.states[&building.id]
    }
}
pub(crate) fn defense_state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> &'a crate::world::blocks::defense::runtime::DefenseState {
    if let Some(payload) = world.building_ref_parts(units).find_payload(reference) {
        payload.defense.as_ref().unwrap().defense.as_ref().unwrap()
    } else {
        let building = world.resolve_building_ref(units, reference, None);
        &world.defense.states[&building.id]
    }
}
