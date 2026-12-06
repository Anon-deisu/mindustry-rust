// Source: core/src/mindustry/logic/LExecutor.java, UnitControlI
// Source: core/src/mindustry/entities/Units.java, closest / nearby
use super::LogicExecutionError;
use crate::{
    EntityId, arc::math::Rect, core::World, entities::UnitWorld, type_::UnitEntityKind,
    world::meta::BuildVisibility,
};

pub(super) fn is_payload_unit(units: &UnitWorld, id: EntityId) -> bool {
    matches!(
        units.units[&id].entity_kind,
        UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
    )
}

pub(super) fn drop(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    id: EntityId,
) -> Result<(), LogicExecutionError> {
    let mut unit = units.units.remove(&id).unwrap();
    let result = units.drop_last_carried_payload(world, combat, &mut unit, frame);
    units.units.insert(id, unit);
    result.map(|_| ()).map_err(Into::into)
}

pub(super) fn take_unit(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    id: EntityId,
) -> Result<(), LogicExecutionError> {
    let carrier = &units.units[&id];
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
            || !unit.is_valid()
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
        let mut carrier = units.units.remove(&id).unwrap();
        let result = units.pickup_unit_payload_ref(world, combat, &mut carrier, &target, frame);
        units.restore_updated_unit(carrier, true);
        result?;
    }
    Ok(())
}

pub(super) fn take_building(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    id: EntityId,
) -> Result<(), LogicExecutionError> {
    let carrier = &units.units[&id];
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
    let mut carrier = units.units.remove(&id).unwrap();
    let result = units.pickup_build_payload_ref(world, &mut carrier, &target, whole_building, combat, frame);
    units.restore_updated_unit(carrier, true);
    result.map_err(Into::into)
}

pub(super) fn enter(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    id: EntityId,
) -> Result<Option<crate::entities::comp::payload_comp::PayloadUnitIdTask>, LogicExecutionError> {
    let unit = &units.units[&id];
    let Some(building) = world
        .build_world(unit.x, unit.y)
        .filter(|building| building.team == unit.team)
    else {
        return Ok(None);
    };
    if !world.can_enter_unit_payload(
        building.id,
        unit,
        units.resolve_unit_type(unit.type_ref()),
        units,
        frame.state,
    )? {
        return Ok(None);
    }
    let building = building.id;
    let unit = units.units.remove(&id).unwrap();
    let controller = Box::new(units.ai.controllers.remove(&id).unwrap());
    match units.control_select_unit_payload(world, combat, unit, building, controller, frame) {
        Ok(task) => Ok(task),
        Err((error, unit, controller)) => {
            units.units.insert(id, unit);
            units.ai.controllers.insert(id, *controller);
            Err(error.into())
        }
    }
}
