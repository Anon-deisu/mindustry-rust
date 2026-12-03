// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
use super::{
    CanvasBuild, LogicDisplayBuild,
    runtime::{LogicDefinition, LogicRuntime, LogicState},
};
use crate::{
    EntityId,
    core::World,
    world::{Building, blocks::payloads::PayloadRuntimeError},
};

impl LogicState {
    pub fn display(&self) -> Option<&LogicDisplayBuild> {
        match self {
            Self::Display(display) => Some(display),
            Self::TileableDisplay(display) => Some(&display.display),
            _ => None,
        }
    }
    pub fn display_mut(&mut self) -> Option<&mut LogicDisplayBuild> {
        match self {
            Self::Display(display) => Some(display),
            Self::TileableDisplay(display) => Some(&mut display.display),
            _ => None,
        }
    }
    pub fn after_picked_up(&mut self) {
        if let Self::Canvas(canvas) = self {
            canvas.after_picked_up();
        }
    }
}
impl LogicRuntime {
    pub fn proximity_update_ref(
        world: &mut World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        reference: &crate::world::BuildingRef,
        detached_unit: Option<&mut crate::entities::Unit>,
        detached_payload: Option<&mut crate::world::blocks::payloads::BuildPayload>,
    ) {
        let detached_units: Vec<_> = detached_unit.as_deref().into_iter().collect();
        let detached_payloads: Vec<_> = detached_payload.as_deref().into_iter().collect();
        let parts = world.building_ref_parts(access.world);
        let building = parts.resolve(reference, &[], &detached_units, &detached_payloads);
        let bits = match world.processors.definitions.get(&building.block) {
            Some(LogicDefinition::Canvas(_)) => CanvasBuild::proximity_blending(building, world),
            Some(LogicDefinition::TileableDisplay(_)) => {
                super::TileableLogicDisplayBuild::proximity_bits(building, world)
            }
            _ => return,
        };
        match state_for_reference(
            world,
            access.world,
            reference,
            detached_unit,
            detached_payload,
        ) {
            LogicState::Canvas(canvas) => canvas.blending = bits,
            LogicState::TileableDisplay(display) => display.bits = bits,
            _ => unreachable!("proximity override belongs to its registered logic state"),
        }
    }
    pub fn proximity_added_ref(
        world: &mut World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        reference: &crate::world::BuildingRef,
        detached_unit: Option<&mut crate::entities::Unit>,
        detached_payload: Option<&mut crate::world::blocks::payloads::BuildPayload>,
    ) {
        let detached_units: Vec<_> = detached_unit.as_deref().into_iter().collect();
        let detached_payloads: Vec<_> = detached_payload.as_deref().into_iter().collect();
        let parts = world.building_ref_parts(access.world);
        let building = parts.resolve(reference, &[], &detached_units, &detached_payloads);
        if !matches!(
            world.processors.definitions.get(&building.block),
            Some(LogicDefinition::TileableDisplay(_))
        ) {
            return;
        }
        let neighbors: Vec<_> = crate::arc::math::geom::Geometry::D8_EDGE
            .iter()
            .filter_map(|direction| {
                world
                    .build(
                        building.tile_x() + direction.x,
                        building.tile_y() + direction.y,
                    )
                    .filter(|other| other.block == building.block && other.team == building.team)
                    .map(Building::object_ref)
            })
            .collect();
        let LogicState::TileableDisplay(display) = state_for_reference(
            world,
            access.world,
            reference,
            detached_unit,
            detached_payload,
        ) else {
            unreachable!()
        };
        display.needs_update = true;
        for neighbor in neighbors {
            Self::proximity_update_ref(world, access, &neighbor, None, None);
        }
    }
    pub fn proximity_update(world: &mut World, id: EntityId) {
        match world.processors.states.get(&id) {
            Some(LogicState::Canvas(_)) => {
                let blending = CanvasBuild::proximity_blending(&world.buildings[&id], world);
                let LogicState::Canvas(canvas) = world.processors.states.get_mut(&id).unwrap()
                else {
                    unreachable!()
                };
                canvas.blending = blending;
            }
            Some(LogicState::TileableDisplay(_)) => Self::tileable_proximity_update(world, id),
            _ => {}
        }
    }
    pub fn proximity_added(world: &mut World, id: EntityId) {
        if matches!(
            world.processors.states.get(&id),
            Some(LogicState::TileableDisplay(_))
        ) {
            Self::tileable_proximity_added(world, id);
        }
    }
    pub fn proximity_removed(world: &mut World, building: &Building) {
        if matches!(
            world.processors.definitions.get(&building.block),
            Some(LogicDefinition::TileableDisplay(_))
        ) {
            Self::tileable_proximity_removed(world, building);
        }
    }
    pub fn dropped_payload(world: &mut World, id: EntityId) -> Result<bool, PayloadRuntimeError> {
        if matches!(
            world.processors.states.get(&id),
            Some(LogicState::Canvas(_))
        ) {
            Self::proximity_update(world, id);
            Ok(true)
        } else if world.block(world.buildings[&id].block).subclass.as_deref() == Some("CanvasBlock")
        {
            Err(PayloadRuntimeError::RuntimeUnavailable(
                world.buildings[&id].block,
            ))
        } else {
            Ok(false)
        }
    }
}

fn state_for_reference<'a>(
    world: &'a mut World,
    units: &'a mut crate::entities::UnitWorld,
    reference: &crate::world::BuildingRef,
    detached_unit: Option<&'a mut crate::entities::Unit>,
    detached_payload: Option<&'a mut crate::world::blocks::payloads::BuildPayload>,
) -> &'a mut LogicState {
    if let Some(payload) = detached_payload {
        if let Some(payload) =
            crate::world::building_ref::find_in_build_payload_mut(payload, reference)
        {
            return payload.logic.as_deref_mut().unwrap();
        }
    }
    if let Some(unit) = detached_unit {
        if let Some(payload) = crate::world::building_ref::find_in_unit_mut(unit, reference) {
            return payload.logic.as_deref_mut().unwrap();
        }
    }
    if world
        .buildings
        .get(&reference.current_id())
        .is_some_and(|building| building.reference == *reference)
    {
        return world
            .processors
            .states
            .get_mut(&reference.current_id())
            .unwrap();
    }
    world
        .building_ref_parts_mut(units)
        .find_payload(reference, None, None)
        .unwrap()
        .logic
        .as_deref_mut()
        .unwrap()
}
