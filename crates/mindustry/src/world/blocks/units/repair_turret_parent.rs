// Source: core/src/mindustry/entities/comp/ChildComp.java
// Source: core/src/mindustry/world/blocks/units/RepairTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/BaseTurret.java
// Source: core/src/mindustry/world/blocks/defense/BuildTurret.java
// Source: core/src/mindustry/world/blocks/distribution/MassDriver.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
use crate::{
    core::World,
    entities::{Unit, UnitWorld},
    world::{
        BuildingRef,
        blocks::{
            defense::runtime::DefenseState,
            distribution::runtime::LogisticsState,
            payloads::{BuildPayload, extra_runtime::PayloadExtraState, runtime::PayloadState},
        },
        building_ref::find_in_unit,
    },
};

/// RotBlock.buildRotation from the same object retained by ChildComp's parent.
/// Subclass state travels with the Building through pickup and removal.
pub(crate) fn rotation(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    detached_unit: Option<&Unit>,
) -> Option<f32> {
    if let Some(payload) = detached_unit.and_then(|unit| find_in_unit(unit, reference)) {
        return payload_rotation(world, units, payload, detached_unit);
    }
    if let Some(building) = world
        .buildings
        .values()
        .find(|building| building.reference == *reference)
    {
        if let Some(rotation) = defense_rotation(
            world, units, world.defense.states.get(&building.id), detached_unit,
        ) {
            return Some(rotation);
        }
        if let Some(rotation) = world.defense.turrets.build_rotation(building.id) {
            return Some(rotation);
        }
        if let Some(LogisticsState::MassDriver(state)) = world.logistics.states.get_ref(reference) {
            return Some(state.build_rotation());
        }
        if let Some(PayloadState::Extra(PayloadExtraState::MassDriver(_))) =
            world.payloads.states.get(&building.id)
        {
            // PayloadDriverBuild deliberately returns Building.rotation, not turretRotation.
            return Some(building.rotation as f32);
        }
        return None;
    }
    let payload = world.building_ref_parts(units).find_payload(reference).unwrap();
    payload_rotation(world, units, payload, detached_unit)
}

fn defense_rotation(
    world: &World,
    units: &UnitWorld,
    state: Option<&DefenseState>,
    detached_unit: Option<&Unit>,
) -> Option<f32> {
    match state {
        Some(DefenseState::RepairTurret(state)) => Some(state.rotation),
        // BuildTurret overrides BaseTurret: read the retained BlockUnit object,
        // not the base rotation last copied by updateTile.
        Some(DefenseState::BuildTurret(state)) => {
            Some(units.resolve_ref(world, &state.unit, detached_unit).rotation)
        }
        _ => None,
    }
}

fn payload_rotation(
    world: &World,
    units: &UnitWorld,
    payload: &BuildPayload,
    detached_unit: Option<&Unit>,
) -> Option<f32> {
    if let Some(defense) = &payload.defense {
        if let Some(rotation) = defense_rotation(
            world, units, defense.defense.as_ref(), detached_unit,
        ) {
            return Some(rotation);
        }
        if let Some(state) = &defense.turret {
            return Some(state.rotation);
        }
        if let Some(state) = &defense.point {
            return Some(state.rotation);
        }
        if let Some(state) = &defense.tractor {
            return Some(state.rotation);
        }
    }
    if let Some(LogisticsState::MassDriver(state)) = payload.logistics.as_deref() {
        return Some(state.build_rotation());
    }
    if let Some(PayloadState::Extra(PayloadExtraState::MassDriver(_))) = payload.payloads.as_deref() {
        return Some(payload.build.rotation as f32);
    }
    None
}
