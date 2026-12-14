// Source: core/src/mindustry/editor/DrawOperation.java
use super::{EditorInvalidations, EditorOperationTarget, OperationType, TileOpData};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
};

/// Concrete undo target using the same World used by the running game.
pub struct WorldOperationTarget<'a, 'units, 'frame, 'services> {
    pub world: &'a mut World,
    pub combat: &'a mut CombatWorld,
    pub access: &'a mut UnitCombatAccess<'units>,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub invalidations: &'a mut EditorInvalidations,
    pub loading: &'a mut bool,
}

impl EditorInvalidations {
    pub(crate) fn invalidate_linked(&mut self, world: &World, x: i32, y: i32) {
        let tile = world.tiles.getn(x, y).object_ref();
        self.invalidate_linked_ref(world, &tile);
    }
    pub(crate) fn invalidate_linked_ref(
        &mut self,
        world: &World,
        reference: &crate::world::TileRef,
    ) {
        let tile = world.resolve_tile(reference);
        let (x, y) = (tile.x as i32, tile.y as i32);
        let block = world.resolve_block(&tile.block);
        if block.is_multiblock() {
            for dx in 0..block.size {
                for dy in 0..block.size {
                    if let Some(linked) =
                        world.tile(x + dx + block.size_offset, y + dy + block.size_offset)
                    {
                        self.block_tiles.insert(linked.pos());
                        self.static_tiles.insert(linked.pos());
                    }
                }
            }
        } else {
            self.block_tiles.insert(tile.pos());
            self.static_tiles.insert(tile.pos());
        }
    }
}

impl EditorOperationTarget for WorldOperationTarget<'_, '_, '_, '_> {
    fn get_tile_value(&self, x: i32, y: i32, operation: OperationType) -> i32 {
        let tile = self.world.tiles.getn(x, y);
        match operation {
            OperationType::Floor => self.world.resolve_block(&tile.floor).id() as i32,
            OperationType::Block => self.world.resolve_block(&tile.block).id() as i32,
            OperationType::Overlay => self.world.resolve_block(&tile.overlay).id() as i32,
            OperationType::Rotation => tile.build.as_ref().map_or(0, |reference| {
                self.world.resolve_building_ref(self.access.world, reference, None).rotation as i8 as i32
            }),
            OperationType::Team => tile.build.as_ref().map_or(0, |reference| {
                self.world.resolve_building_ref(self.access.world, reference, None).team as i32
            }),
            OperationType::Data => TileOpData::get(tile.data, tile.floor_data, tile.overlay_data),
            OperationType::DataExtra => tile.extra_data,
        }
    }

    fn set_tile_value(
        &mut self,
        x: i32,
        y: i32,
        operation: OperationType,
        value: i32,
    ) -> std::io::Result<()> {
        let tile_ref = self.world.tiles.getn(x, y).object_ref();
        let linked = matches!(
            operation,
            OperationType::Block | OperationType::Team | OperationType::Rotation
        );
        if linked {
            self.invalidations.invalidate_linked_ref(self.world, &tile_ref);
        } else {
            self.invalidations
                .static_tiles
                .insert(self.world.resolve_tile(&tile_ref).pos());
        }
        *self.loading = true;
        match operation {
            OperationType::Floor => {
                // ContentLoader.block takes the full int and returns null for
                // negative or out-of-range IDs, which do not match Floor.
                if let Some(floor) = self.world.blocks
                    .get(value as usize)
                    .filter(|block| block.is_floor())
                    .map(|block| block.reference())
                {
                    self.world.set_floor_on_tile(&tile_ref, floor, self.access, self.combat, self.frame, None)?;
                }
            }
            OperationType::Overlay => {
                if let Some(overlay) = self.world.blocks
                    .get(value as usize)
                    .filter(|block| block.is_floor())
                    .map(|block| block.reference())
                {
                    self.world.set_overlay_on_tile(&tile_ref, overlay, self.access, self.combat, self.frame, None)?;
                }
            }
            OperationType::Block => {
                let block = self.world.blocks[value as usize].reference();
                let (team, rotation) = self.world.resolve_tile(&tile_ref).build.as_ref()
                    .map_or((0, 0), |reference| {
                        let building = self.world.resolve_building_ref(self.access.world, reference, None);
                        (building.team, building.rotation)
                    });
                self.world.set_block_on_tile(
                    &tile_ref,
                    block,
                    team,
                    rotation,
                    self.combat,
                    self.access,
                    self.frame,
                    None,
                )?;
                if let Some(reference) = self.world.resolve_tile(&tile_ref).build.clone() {
                    self.world.resolve_building_ref_mut(self.access.world, &reference, None).enabled = true;
                }
            }
            OperationType::Rotation => {
                if let Some(reference) = self.world.resolve_tile(&tile_ref).build.clone() {
                    self.world.resolve_building_ref_mut(self.access.world, &reference, None).rotation = value;
                }
            }
            OperationType::Team => {
                if let Some(reference) = self.world.resolve_tile(&tile_ref).build.clone() {
                    self.world.resolve_building_ref_mut(self.access.world, &reference, None).team = value as u8;
                }
            }
            OperationType::Data => {
                let tile = self.world.resolve_tile_mut(&tile_ref);
                tile.data = TileOpData::data(value);
                tile.floor_data = TileOpData::floor_data(value);
                tile.overlay_data = TileOpData::overlay_data(value);
            }
            OperationType::DataExtra => self.world.resolve_tile_mut(&tile_ref).extra_data = value,
        }
        *self.loading = false;
        if linked {
            self.invalidations.invalidate_linked_ref(self.world, &tile_ref);
        }
        Ok(())
    }
}
