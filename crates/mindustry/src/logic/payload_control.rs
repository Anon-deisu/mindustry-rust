// Source: core/src/mindustry/logic/LExecutor.java, UnitControlI
// Source: core/src/mindustry/entities/Units.java, closest / nearby
// Source: core/src/mindustry/input/InputHandler.java, unitBuildingControlSelect
use super::LogicExecutionError;
use crate::{
    arc::math::Rect, core::World, entities::{UnitRef, UnitWorld},
    input::{remote_control, remote_payload::{self, PayloadCall}},
    world::meta::BuildVisibility,
};

pub(super) fn drop(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    reference: &UnitRef,
) -> Result<(), LogicExecutionError> {
    let unit = units.resolve_ref(world, reference, None);
    let call = PayloadCall::Dropped { unit: Some(unit.unit_ref()), x: unit.x, y: unit.y };
    remote_payload::call(frame, world, units, combat, call).map_err(Into::into)
}

pub(super) fn take_unit(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    reference: &UnitRef,
) -> Result<(), LogicExecutionError> {
    let carrier = units.resolve_ref(world, reference, None);
    let definition = units.resolve_unit_type(carrier.type_ref());
    let range = definition.hit_size * 2.0;
    let mut closest = None;
    let mut closest_distance = 0.0;
    for candidate in units.units_in_rect(
        world,
        Some(carrier.team),
        Rect::new(
            carrier.x - range,
            carrier.y - range,
            range * 2.0,
            range * 2.0,
        ),
    ) {
        let unit = units.resolve_ref(world, &candidate, None);
        if !unit.within(carrier.x, carrier.y, range + unit.hit_size / 2.0)
            || !super::unit_control::unit_valid(world, units, unit)
            || candidate == carrier.reference
            || !unit.is_ai()
            || !unit.is_grounded()
            || !units.can_pickup_unit_payload(world, carrier, definition, unit)
            || !unit.within(carrier.x, carrier.y, unit.hit_size + carrier.hit_size * 1.2)
        {
            continue;
        }
        let dx = unit.x - carrier.x;
        let dy = unit.y - carrier.y;
        let distance = dx * dx + dy * dy;
        if closest.is_none() || distance < closest_distance {
            closest = Some(candidate);
            closest_distance = distance;
        }
    }
    if let Some(target) = closest {
        let call = PayloadCall::PickedUnit { unit: Some(carrier.unit_ref()), target: Some(target) };
        remote_payload::call(frame, world, units, combat, call)?;
    }
    Ok(())
}

pub(super) fn take_building(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    reference: &UnitRef,
) -> Result<(), LogicExecutionError> {
    let carrier = units.resolve_ref(world, reference, None);
    let definition = units.resolve_unit_type(carrier.type_ref());
    let Some(building) = world
        .build_world(carrier.x, carrier.y)
        .filter(|building| building.team == carrier.team)
    else {
        return Ok(());
    };
    let target = building.object_ref();
    let current = world.building_payload_ref(units, &target, None)?;
    let whole_building =
        if current.is_some_and(|payload| carrier.can_pickup_payload(&payload, definition, world, units)) {
            false
        } else {
            let block = world.resolve_block(&building.block);
            if matches!(block.build_visibility, BuildVisibility::Hidden)
                || !world.building_can_pickup_ref(units, &target, None)?
                || carrier.payload_used(world, units) + (block.size * block.size * 64) as f32
                    > definition.payload_capacity + 0.001
            {
                return Ok(());
            }
            true
        };
    let call = PayloadCall::PickedBuild {
        unit: Some(carrier.unit_ref()), build: Some(target), on_ground: whole_building,
    };
    remote_payload::call(frame, world, units, combat, call).map_err(Into::into)
}

pub(super) fn enter(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    reference: &UnitRef,
) -> Result<(), LogicExecutionError> {
    let unit = units.resolve_ref(world, reference, None);
    let Some(building) = world
        .build_world(unit.x, unit.y)
        .filter(|building| building.team == unit.team)
    else {
        return Ok(());
    };
    let building = building.object_ref();
    if remote_control::can_control_select(world, units, &building, reference, frame.state)? {
        remote_control::call_unit_building_control_select(
            frame, world, units, combat, Some(reference), Some(&building), None,
        )?;
    }
    Ok(())
}
