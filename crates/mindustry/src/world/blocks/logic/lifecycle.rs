// Source: core/src/mindustry/world/blocks/logic/CanvasBlock.java
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: core/src/mindustry/world/blocks/logic/SwitchBlock.java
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
    pub fn can_break(&self, block: &crate::world::Block, rules: &crate::game::Rules) -> Option<bool> {
        match self
            .definitions
            .get(&block.reference().object_id())
            .map(|definition| definition.borrow())
            .as_deref()
        {
            Some(LogicDefinition::Processor(_)) => Some(super::LogicBlock::accessible(block, rules)),
            Some(LogicDefinition::Memory(_)) => Some(super::MemoryBlock::accessible(block, rules)),
            Some(LogicDefinition::Message(_)) => Some(super::MessageBlock::accessible(block, rules)),
            _ if block.switch.is_some() => Some(super::SwitchBlock::accessible(block, rules)),
            _ => None,
        }
    }
    pub fn proximity_update_ref(
        world: &mut World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        reference: &crate::world::BuildingRef,
        detached_unit: Option<&mut crate::entities::Unit>,
        detached_payload: Option<&mut crate::world::blocks::payloads::BuildPayload>,
    ) {
        Self::proximity_update_ref_with_building(
            world,
            access,
            reference,
            detached_unit,
            detached_payload,
            None,
        );
    }
    fn proximity_update_ref_with_building(
        world: &mut World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        reference: &crate::world::BuildingRef,
        detached_unit: Option<&mut crate::entities::Unit>,
        detached_payload: Option<&mut crate::world::blocks::payloads::BuildPayload>,
        detached_building: Option<&Building>,
    ) {
        let detached_units: Vec<_> = detached_unit.as_deref().into_iter().collect();
        let detached_payloads: Vec<_> = detached_payload.as_deref().into_iter().collect();
        let detached_buildings: Vec<_> = detached_building.into_iter().collect();
        let parts = world.building_ref_parts(access.world);
        let building = parts.resolve(
            reference,
            &detached_buildings,
            &detached_units,
            &detached_payloads,
        );
        let bits = match world
            .processors
            .definitions
            .get(&building.block.object_id())
            .map(|definition| definition.borrow())
            .as_deref()
        {
            Some(LogicDefinition::Canvas(_)) => {
                CanvasBuild::proximity_blending_with(building, world, |neighbor| {
                    let neighbor = parts.resolve(
                        neighbor,
                        &detached_buildings,
                        &detached_units,
                        &detached_payloads,
                    );
                    (neighbor.block.clone(), neighbor.tile_x(), neighbor.tile_y())
                })
            }
            Some(LogicDefinition::TileableDisplay(_)) => {
                super::TileableLogicDisplayBuild::proximity_bits_with(building, world, |neighbor| {
                    parts
                        .resolve(
                            neighbor,
                            &detached_buildings,
                            &detached_units,
                            &detached_payloads,
                        )
                        .team
                })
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
        mut detached_unit: Option<&mut crate::entities::Unit>,
        mut detached_payload: Option<&mut crate::world::blocks::payloads::BuildPayload>,
    ) {
        let detached_units: Vec<_> = detached_unit.as_deref().into_iter().collect();
        let detached_payloads: Vec<_> = detached_payload.as_deref().into_iter().collect();
        let parts = world.building_ref_parts(access.world);
        let building = parts.resolve(reference, &[], &detached_units, &detached_payloads);
        if !matches!(
            world
                .processors
                .definitions
                .get(&building.block.object_id())
                .map(|definition| definition.borrow())
                .as_deref(),
            Some(LogicDefinition::TileableDisplay(_))
        ) {
            return;
        }
        let (x, y, block, team) = (
            building.tile_x(),
            building.tile_y(),
            building.block.clone(),
            building.team,
        );
        let LogicState::TileableDisplay(display) = state_for_reference(
            world,
            access.world,
            reference,
            detached_unit.as_deref_mut(),
            detached_payload.as_deref_mut(),
        ) else {
            unreachable!()
        };
        display.needs_update = true;
        Self::update_tileable_others(
            world,
            access,
            x,
            y,
            block,
            team,
            detached_unit,
            detached_payload,
            None,
        );
    }
    pub fn proximity_update(
        world: &mut World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        id: EntityId,
    ) {
        let reference = world.buildings[&id].object_ref();
        Self::proximity_update_ref(world, access, &reference, None, None);
    }
    pub fn proximity_added(
        world: &mut World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        id: EntityId,
    ) {
        let reference = world.buildings[&id].object_ref();
        Self::proximity_added_ref(world, access, &reference, None, None);
    }
    pub fn proximity_removed(
        world: &mut World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        building: &Building,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) {
        if !matches!(
            world
                .processors
                .definitions
                .get(&building.block.object_id())
                .map(|definition| definition.borrow())
                .as_deref(),
            Some(LogicDefinition::TileableDisplay(_))
        ) {
            return;
        }
        for neighbor in &building.proximity {
            let other = crate::world::blocks::defense::block_unit_world::resolve_building(
                world,
                access,
                neighbor,
                detached_unit.as_deref(),
                Some(building),
            );
            if matches!(
                world
                    .processors
                    .definitions
                    .get(&other.block.object_id())
                    .map(|definition| definition.borrow())
                    .as_deref(),
                Some(LogicDefinition::TileableDisplay(_))
            ) {
                let LogicState::TileableDisplay(display) = state_for_reference(
                    world,
                    access.world,
                    neighbor,
                    detached_unit.as_deref_mut(),
                    None,
                ) else {
                    unreachable!()
                };
                display.needs_update = true;
            }
        }
        Self::update_tileable_others(
            world,
            access,
            building.tile_x(),
            building.tile_y(),
            building.block.clone(),
            building.team,
            detached_unit,
            None,
            Some(building),
        );
    }
    fn update_tileable_others(
        world: &mut World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        x: i32,
        y: i32,
        block: crate::ctype::ContentRef,
        team: crate::TeamId,
        mut detached_unit: Option<&mut crate::entities::Unit>,
        mut detached_payload: Option<&mut crate::world::blocks::payloads::BuildPayload>,
        detached_building: Option<&Building>,
    ) {
        // updateOthers reads each current-world tile immediately before that
        // original neighbor's callback; it does not snapshot all four first.
        for direction in crate::arc::math::geom::Geometry::D8_EDGE {
            let neighbor = world
                .tile(x + direction.x, y + direction.y)
                .filter(|tile| tile.block == block)
                .and_then(|tile| tile.build.clone());
            if let Some(neighbor) = neighbor {
                let detached_units: Vec<_> = detached_unit.as_deref().into_iter().collect();
                let detached_payloads: Vec<_> = detached_payload.as_deref().into_iter().collect();
                let detached_buildings: Vec<_> = detached_building.into_iter().collect();
                let parts = world.building_ref_parts(access.world);
                if parts
                    .resolve(
                        &neighbor,
                        &detached_buildings,
                        &detached_units,
                        &detached_payloads,
                    )
                    .team
                    == team
                {
                    Self::proximity_update_ref_with_building(
                        world,
                        access,
                        &neighbor,
                        detached_unit.as_deref_mut(),
                        detached_payload.as_deref_mut(),
                        detached_building,
                    );
                }
            }
        }
    }
    pub fn dropped_payload(world: &mut World, id: EntityId) -> Result<bool, PayloadRuntimeError> {
        if matches!(
            world.processors.states.get(&id),
            Some(LogicState::Canvas(_))
        ) {
            let blending = CanvasBuild::proximity_blending(&world.buildings[&id], world);
            let LogicState::Canvas(canvas) = world.processors.states.get_mut(&id).unwrap() else {
                unreachable!()
            };
            canvas.blending = blending;
            Ok(true)
        } else if world
            .resolve_block(&world.buildings[&id].block)
            .subclass
            .as_deref()
            == Some("CanvasBlock")
        {
            Err(PayloadRuntimeError::RuntimeUnavailable(
                world.buildings[&id].block.id(),
            ))
        } else {
            Ok(false)
        }
    }
}

pub(super) fn state_for_reference<'a>(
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
