// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
use super::{
    runtime::{LogicRuntime, LogicState},
    tileable_logic_display::{MergeBuffer, TileableLogicDisplayBuild},
};
use crate::{EntityId, arc::math::geom::Geometry, core::World, world::Building};
use std::collections::HashSet;

impl LogicRuntime {
    pub fn update_tileable(&mut self, id: EntityId, world: &World) {
        let LogicState::TileableDisplay(display) = &self.states[&id] else {
            unreachable!()
        };
        if display.needs_update {
            self.link_tileable_displays(id, world);
        }
    }
    /// The source uses a stack and selects a root when *either* coordinate is
    /// smaller, not lexicographic ordering. Proximity already enforces teams.
    pub fn link_tileable_displays(&mut self, start: EntityId, world: &World) {
        let start_building = &world.buildings[&start];
        let (mut top_x, mut top_y) = (start_building.tile_x(), start_building.tile_y());
        let (mut bottom_x, mut bottom_y) = (top_x, top_y);
        let mut queue = vec![start];
        let mut displays = vec![start];
        let mut processed = HashSet::new();
        let mut root = None;
        while let Some(next) = queue.pop() {
            processed.insert(next);
            let building = &world.buildings[&next];
            if root.is_none_or(|root| {
                let root = &world.buildings[&root];
                building.tile_x() < root.tile_x() || building.tile_y() < root.tile_y()
            }) {
                root = Some(next);
            }
            top_x = top_x.max(building.tile_x());
            top_y = top_y.max(building.tile_y());
            bottom_x = bottom_x.min(building.tile_x());
            bottom_y = bottom_y.min(building.tile_y());
            for &position in &building.proximity {
                let neighbor = world.build_at(position).unwrap();
                if matches!(
                    self.states.get(&neighbor.id),
                    Some(LogicState::TileableDisplay(_))
                ) && processed.insert(neighbor.id)
                {
                    queue.push(neighbor.id);
                    displays.push(neighbor.id);
                }
            }
        }
        let root = root.unwrap();
        let mut buffers = HashSet::new();
        let mut previous = Vec::new();
        for &id in &displays {
            let LogicState::TileableDisplay(display) = &self.states[&id] else {
                unreachable!()
            };
            if let Some(buffer) = display.buffer {
                if buffers.insert(buffer.id) {
                    previous.push(MergeBuffer {
                        buffer,
                        x: display.origin_x,
                        y: display.origin_y,
                        width: display.tiles_width,
                        height: display.tiles_height,
                    });
                }
            }
        }
        let LogicState::TileableDisplay(root_display) = self.states.get_mut(&root).unwrap() else {
            unreachable!()
        };
        root_display.prev_buffers.extend(previous);
        let width = top_x - bottom_x + 1;
        let height = top_y - bottom_y + 1;
        let rectangular = width * height == displays.len() as i32;
        for id in displays {
            let LogicState::TileableDisplay(display) = self.states.get_mut(&id).unwrap() else {
                unreachable!()
            };
            display.needs_update = false;
            display.rectangular = rectangular;
            display.display.root = root;
            display.tiles_width = width;
            display.tiles_height = height;
            display.origin_x = bottom_x;
            display.origin_y = bottom_y;
            display.buffer = None;
        }
    }
    pub fn tileable_proximity_update(world: &mut World, id: EntityId) {
        let bits = TileableLogicDisplayBuild::proximity_bits(&world.buildings[&id], world);
        let LogicState::TileableDisplay(display) = world.processors.states.get_mut(&id).unwrap()
        else {
            unreachable!()
        };
        display.bits = bits;
    }
    fn tileable_diagonal_neighbors(building: &Building, world: &World) -> Vec<EntityId> {
        let mut result = Vec::new();
        for direction in Geometry::D8_EDGE {
            if let Some(neighbor) = world.build(
                building.tile_x() + direction.x,
                building.tile_y() + direction.y,
            ) {
                if neighbor.block == building.block && neighbor.team == building.team {
                    result.push(neighbor.id);
                }
            }
        }
        result
    }
    pub fn tileable_proximity_added(world: &mut World, id: EntityId) {
        let LogicState::TileableDisplay(display) = world.processors.states.get_mut(&id).unwrap()
        else {
            unreachable!()
        };
        display.needs_update = true;
        let others = Self::tileable_diagonal_neighbors(&world.buildings[&id], world);
        for other in others {
            Self::tileable_proximity_update(world, other);
        }
    }
    /// Receives the removed building with its old proximity list, before the
    /// base tile is discarded; this is the source onProximityRemoved phase.
    pub fn tileable_proximity_removed(world: &mut World, building: &Building) {
        for &position in &building.proximity {
            let neighbor = world.build_at(position).unwrap().id;
            if let Some(LogicState::TileableDisplay(display)) =
                world.processors.states.get_mut(&neighbor)
            {
                display.needs_update = true;
            }
        }
        let others = Self::tileable_diagonal_neighbors(building, world);
        for other in others {
            Self::tileable_proximity_update(world, other);
        }
    }
}
