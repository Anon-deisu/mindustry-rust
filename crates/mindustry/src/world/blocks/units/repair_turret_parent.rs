// Source: core/src/mindustry/world/blocks/units/RepairTurret.java
// Source: core/src/mindustry/entities/comp/ChildComp.java
use crate::{
    core::World,
    entities::{Unit, UnitWorld},
    world::{
        BuildingRef,
        blocks::{
            defense::runtime::{DefenseBlock, DefenseState},
            payloads::BuildPayload,
        },
        building_ref::find_in_unit,
    },
};

/// RotBlock.buildRotation from the same object retained by ChildComp's parent.
pub(crate) fn rotation(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    detached_unit: Option<&Unit>,
) -> Option<f32> {
    if let Some(payload) = detached_unit.and_then(|unit| find_in_unit(unit, reference)) {
        return payload_rotation(world, payload);
    }
    if let Some(building) = world
        .buildings
        .values()
        .find(|building| building.reference == *reference)
    {
        if !world
            .defense
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(&*definition.borrow(), DefenseBlock::RepairTurret(_))
            })
        {
            return None;
        }
        let DefenseState::RepairTurret(state) = &world.defense.states[&building.id] else {
            unreachable!()
        };
        return Some(state.rotation);
    }
    let payload = world
        .building_ref_parts(units)
        .find_payload(reference)
        .unwrap();
    payload_rotation(world, payload)
}

fn payload_rotation(world: &World, payload: &BuildPayload) -> Option<f32> {
    if !world
        .defense
        .blocks
        .get(&payload.build.block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), DefenseBlock::RepairTurret(_)))
    {
        return None;
    }
    let DefenseState::RepairTurret(state) =
        payload.defense.as_ref().unwrap().defense.as_ref().unwrap()
    else {
        unreachable!()
    };
    Some(state.rotation)
}
