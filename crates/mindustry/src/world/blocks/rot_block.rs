// Source: core/src/mindustry/world/blocks/RotBlock.java
// Source: core/src/mindustry/entities/comp/ChildComp.java
use super::{
    defense::runtime::DefenseState,
    distribution::runtime::LogisticsState,
    payloads::{PayloadState, extra_runtime::PayloadExtraState},
};
use crate::{
    core::World,
    entities::{Unit, UnitWorld},
    world::{Building, BuildingRef, building_ref::find_in_unit},
};

/// Any block that has 360-degree rotation.
///
/// `PayloadDriverStateData` obtains its rotation from the owning Building, so
/// the receiver is supplied explicitly.  Other implementations ignore it and
/// return their retained continuous rotation field.
pub trait RotBlock {
    fn build_rotation(&self, building: &Building) -> f32;
}

/// ChildComp.add and update read the same RotBlock, even when the original
/// building has moved into a transport or left its tile since the last tick.
pub(crate) fn rotation(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) -> Option<f32> {
    let defense_rotation = |state: &DefenseState, building: &Building| match state {
        DefenseState::RepairTurret(turret) => Some(turret.build_rotation(building)),
        // BuildTurretBuild overrides BaseTurretBuild with its proxy's current angle.
        DefenseState::BuildTurret(turret) => {
            Some(units.resolve_ref(world, &turret.unit, detached_unit).rotation)
        }
        _ => None,
    };
    let placed = detached_building
        .filter(|build| build.reference == *reference)
        .or_else(|| {
            world.buildings.get(&reference.id())
                .filter(|build| build.reference == *reference)
        });
    if let Some(building) = placed {
        if let Some(state) = world.defense.states.get(&building.id) {
            return defense_rotation(state, building);
        }
        return world.defense.turrets.build_rotation(building.id, building)
            .or_else(|| world.logistics.build_rotation(building))
            .or_else(|| world.payloads.build_rotation(building));
    }

    let body = detached_unit
        .and_then(|unit| find_in_unit(unit, reference))
        .or_else(|| world.building_ref_parts(units).find_payload(reference))
        .unwrap();
    if let Some(defense) = body.defense.as_deref() {
        if let Some(state) = &defense.defense {
            return defense_rotation(state, &body.build);
        }
        if let Some(base) = defense.base_turret() {
            return Some(base.build_rotation());
        }
    }
    if let Some(LogisticsState::MassDriver(driver)) = body.logistics.as_deref() {
        return Some(driver.build_rotation());
    }
    if let Some(PayloadState::Extra(PayloadExtraState::MassDriver(driver))) = body.payloads.as_deref() {
        return Some(driver.build_rotation(&body.build));
    }
    None
}
