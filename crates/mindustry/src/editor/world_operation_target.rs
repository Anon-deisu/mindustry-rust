// Source: core/src/mindustry/editor/DrawOperation.java
use crate::core::World;
use super::{EditorInvalidations, EditorOperationTarget, OperationType, TileOpData};

/// Concrete undo target using the same World used by the running game.
pub struct WorldOperationTarget<'a> {
    pub world: &'a mut World,
    pub invalidations: &'a mut EditorInvalidations,
}

impl WorldOperationTarget<'_> {
    pub(crate) fn invalidate_linked(&mut self, x: i32, y: i32) {
        let tile = self.world.tiles.getn(x, y);
        let block = &self.world.blocks[tile.block as usize];
        if block.is_multiblock() {
            for dx in 0..block.size {
                for dy in 0..block.size {
                    if let Some(linked) = self.world.tile(x + dx + block.size_offset, y + dy + block.size_offset) {
                        self.invalidations.block_tiles.insert(linked.pos());
                        self.invalidations.static_tiles.insert(linked.pos());
                    }
                }
            }
        } else {
            self.invalidations.block_tiles.insert(tile.pos());
            self.invalidations.static_tiles.insert(tile.pos());
        }
    }
}

impl EditorOperationTarget for WorldOperationTarget<'_> {
    fn get_tile_value(&self, x: i32, y: i32, operation: OperationType) -> i32 {
        let tile = self.world.tiles.getn(x, y);
        match operation {
            OperationType::Floor => tile.floor as i32,
            OperationType::Block => tile.block as i32,
            OperationType::Overlay => tile.overlay as i32,
            OperationType::Rotation => self.world.build(x, y).map_or(0, |build| build.rotation as i8 as i32),
            OperationType::Team => self.world.build(x, y).map_or(0, |build| build.team as i32),
            OperationType::Data => TileOpData::get(tile.data, tile.floor_data, tile.overlay_data),
            OperationType::DataExtra => tile.extra_data,
        }
    }

    fn set_tile_value(&mut self, x: i32, y: i32, operation: OperationType, value: i32) {
        let linked = matches!(operation, OperationType::Block | OperationType::Team | OperationType::Rotation);
        if linked { self.invalidate_linked(x, y); } else {
            self.invalidations.static_tiles.insert(self.world.tiles.getn(x, y).pos());
        }
        match operation {
            OperationType::Floor => {
                if self.world.blocks[value as usize].is_floor() { self.world.set_floor(x, y, value as i16); }
            }
            OperationType::Overlay => {
                if self.world.blocks[value as usize].is_floor() { self.world.set_overlay(x, y, value as i16); }
            }
            OperationType::Block => {
                let (team, rotation) = self.world.build(x, y).map_or((0, 0), |build| (build.team, build.rotation));
                self.world.set_block(x, y, value as i16, team, rotation);
                if let Some(building) = self.world.build_mut(x, y) { building.enabled = true; }
            }
            OperationType::Rotation => {
                if let Some(building) = self.world.build_mut(x, y) { building.rotation = value; }
            }
            OperationType::Team => {
                if let Some(building) = self.world.build_mut(x, y) { building.team = value as u8; }
            }
            OperationType::Data => {
                let tile = self.world.tiles.getn_mut(x, y);
                tile.data = TileOpData::data(value);
                tile.floor_data = TileOpData::floor_data(value);
                tile.overlay_data = TileOpData::overlay_data(value);
            }
            OperationType::DataExtra => self.world.tiles.getn_mut(x, y).extra_data = value,
        }
        if linked { self.invalidate_linked(x, y); }
    }
}
