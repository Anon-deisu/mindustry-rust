// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
use super::{
    runtime::{LogicRuntime, LogicState},
    tileable_logic_display::MergeBuffer,
};
use crate::{EntityId, core::World, entities::UnitWorld, world::BuildingRef};
use std::collections::HashSet;

impl LogicRuntime {
    pub fn update_tileable(&mut self, id: EntityId, world: &mut World, units: &mut UnitWorld) {
        let LogicState::TileableDisplay(display) = &self.states[&id] else {
            unreachable!()
        };
        if display.needs_update {
            let LogicState::TileableDisplay(display) = self.states.get_mut(&id).unwrap() else {
                unreachable!()
            };
            display.needs_update = false;
            self.link_tileable_displays(id, world, units);
        }
    }
    /// A carried display has no slot in the live display registry. Resolve its
    /// original state through the holder before walking the same proximity graph.
    pub fn update_tileable_payload(
        world: &mut World,
        units: &mut UnitWorld,
        receiver: &BuildingRef,
    ) {
        let LogicState::TileableDisplay(display) =
            world.processors.tileable_state_ref(world, units, receiver)
        else {
            unreachable!()
        };
        if display.needs_update {
            let mut runtime = std::mem::take(&mut world.processors);
            runtime.link_tileable_group(receiver.clone(), world, units);
            world.processors = runtime;
        }
    }
    pub fn link_tileable_displays(
        &mut self,
        start: EntityId,
        world: &mut World,
        units: &mut UnitWorld,
    ) {
        self.link_tileable_group(world.buildings[&start].object_ref(), world, units);
    }
    /// The source uses a stack and selects a root when *either* coordinate is
    /// smaller, not lexicographic ordering. Proximity already enforces teams.
    fn link_tileable_group(
        &mut self,
        start: BuildingRef,
        world: &mut World,
        units: &mut UnitWorld,
    ) {
        let start_building = world.resolve_building_ref(units, &start, None);
        let (mut top_x, mut top_y) = (start_building.tile_x(), start_building.tile_y());
        let (mut bottom_x, mut bottom_y) = (top_x, top_y);
        let mut queue = vec![start.clone()];
        let mut displays = vec![start];
        let mut processed = HashSet::new();
        let mut root: Option<BuildingRef> = None;
        while let Some(next) = queue.pop() {
            let building = world.resolve_building_ref(units, &next, None);
            processed.insert(building.id);
            if root.as_ref().is_none_or(|root| {
                let root = world.resolve_building_ref(units, root, None);
                building.tile_x() < root.tile_x() || building.tile_y() < root.tile_y()
            }) {
                root = Some(next.clone());
            }
            top_x = top_x.max(building.tile_x());
            top_y = top_y.max(building.tile_y());
            bottom_x = bottom_x.min(building.tile_x());
            bottom_y = bottom_y.min(building.tile_y());
            for neighbor in &building.proximity {
                let other = world.resolve_building_ref(units, neighbor, None);
                if matches!(
                    self.definitions
                        .get(&other.block.object_id())
                        .map(|definition| definition.borrow())
                        .as_deref(),
                    Some(super::runtime::LogicDefinition::TileableDisplay(_))
                ) && processed.insert(other.id)
                {
                    queue.push(neighbor.clone());
                    displays.push(neighbor.clone());
                }
            }
        }
        let root = root.unwrap();
        let mut buffers = HashSet::new();
        let mut previous = Vec::new();
        for reference in &displays {
            let LogicState::TileableDisplay(display) =
                self.tileable_state_ref(world, units, reference)
            else {
                unreachable!()
            };
            if let Some(buffer) = display.buffer.as_ref() {
                if buffers.insert(buffer.id) {
                    previous.push(MergeBuffer {
                        buffer: buffer.clone(),
                        x: display.origin_x,
                        y: display.origin_y,
                        width: display.tiles_width,
                        height: display.tiles_height,
                    });
                }
            }
        }
        let LogicState::TileableDisplay(root_display) =
            self.tileable_state_mut(world, units, &root)
        else {
            unreachable!()
        };
        root_display.prev_buffers.extend(previous);
        let width = top_x - bottom_x + 1;
        let height = top_y - bottom_y + 1;
        let rectangular = width * height == displays.len() as i32;
        for reference in displays {
            let LogicState::TileableDisplay(display) =
                self.tileable_state_mut(world, units, &reference)
            else {
                unreachable!()
            };
            display.needs_update = false;
            display.rectangular = rectangular;
            display.display.root = root.clone();
            display.tiles_width = width;
            display.tiles_height = height;
            display.origin_x = bottom_x;
            display.origin_y = bottom_y;
            display.buffer = None;
        }
    }
    fn tileable_state_ref<'a>(
        &'a self,
        world: &'a World,
        units: &'a UnitWorld,
        reference: &BuildingRef,
    ) -> &'a LogicState {
        if world
            .buildings
            .get(&reference.id())
            .is_some_and(|building| building.reference == *reference)
        {
            &self.states[&reference.id()]
        } else {
            world
                .building_ref_parts(units)
                .find_payload(reference)
                .unwrap()
                .logic
                .as_deref()
                .unwrap()
        }
    }
    fn tileable_state_mut<'a>(
        &'a mut self,
        world: &'a mut World,
        units: &'a mut UnitWorld,
        reference: &BuildingRef,
    ) -> &'a mut LogicState {
        if world
            .buildings
            .get(&reference.id())
            .is_some_and(|building| building.reference == *reference)
        {
            self.states.get_mut(&reference.id()).unwrap()
        } else {
            world
                .building_ref_parts_mut(units)
                .find_payload(reference, None, None)
                .unwrap()
                .logic
                .as_deref_mut()
                .unwrap()
        }
    }
}
