// Source: core/src/mindustry/editor/MapEditor.java
use std::{collections::{BTreeSet, HashMap}, path::PathBuf};
use crate::{ContentId, TeamId, TilePosition, core::World, maps::Map, world::Tile};
use super::{DrawOperation, EditorTile, OperationStack, OperationType, TileOp, TileOpData, WorldOperationTarget};

/// Renderer dirty queues, consumed by the editor rendering pass.
#[derive(Debug, Default)]
pub struct EditorInvalidations {
    pub static_tiles: BTreeSet<TilePosition>,
    pub block_tiles: BTreeSet<TilePosition>,
    pub resized: Option<(i32, i32)>,
}

#[derive(Debug)]
pub struct MapEditor {
    pub tags: HashMap<String, String>,
    pub invalidations: EditorInvalidations,
    stack: OperationStack,
    current_op: Option<DrawOperation>,
    loading: bool,
    pub brush_size: f32,
    pub rotation: i32,
    pub draw_block: ContentId,
    pub draw_team: TeamId,
    pub show_terrain: bool,
    pub show_floor: bool,
    pub show_buildings: bool,
}

impl MapEditor {
    pub const BRUSH_SIZES: [f32; 9] = [1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 9.0, 15.0, 20.0];

    pub fn new(stone: ContentId) -> Self {
        Self { tags: HashMap::new(), invalidations: EditorInvalidations::default(), stack: OperationStack::new(),
            current_op: None, loading: false, brush_size: 1.0, rotation: 0, draw_block: stone,
            draw_team: 1, show_terrain: true, show_floor: true, show_buildings: true }
    }

    pub fn is_loading(&self) -> bool { self.loading }

    pub fn begin_edit(&mut self, world: &mut World, width: i32, height: i32, stone: ContentId) {
        self.clear_op();
        self.brush_size = 1.0;
        self.draw_block = stone;
        self.tags.clear();
        self.loading = true;
        world.resize(width, height);
        for tile in world.tiles.iter_mut() { *tile = Tile::with_blocks(tile.x as i32, tile.y as i32, stone, 0, 0); }
        self.invalidations.resized = Some((width, height));
        self.loading = false;
    }

    pub fn begin_edit_map(&mut self, world: &mut World, registry: &crate::content::ContentRegistry,
        map: &Map, stone: ContentId) -> std::io::Result<()> {
        self.clear_op();
        self.brush_size = 1.0;
        self.draw_block = stone;
        self.tags = map.tags.clone();
        self.loading = true;
        crate::io::map_io::load_map(&map.file, world, registry)?;
        self.invalidations.resized = Some((world.width(), world.height()));
        self.loading = false;
        Ok(())
    }

    pub fn load(&mut self, action: impl FnOnce(&mut Self)) {
        self.loading = true;
        action(self);
        self.loading = false;
    }

    pub fn create_map(&self, world: &World, file: PathBuf) -> Map {
        Map::new(file, world.tiles.width, world.tiles.height, self.tags.clone(), true, -1, -1)
    }

    pub fn draw_circle(&self, world: &mut World, x: i32, y: i32, mut drawer: impl FnMut(&mut Tile)) {
        let radius = self.brush_size as i32;
        let distance = self.brush_size - 0.5 + 0.0001;
        for rx in -radius..=radius {
            for ry in -radius..=radius {
                if ((rx * rx + ry * ry) as f32) < distance * distance {
                    if let Some(tile) = world.tiles.get_mut(x + rx, y + ry) { drawer(tile); }
                }
            }
        }
    }

    pub fn draw_square(&self, world: &mut World, x: i32, y: i32, mut drawer: impl FnMut(&mut Tile)) {
        let radius = self.brush_size as i32;
        for rx in -radius..=radius {
            for ry in -radius..=radius {
                if let Some(tile) = world.tiles.get_mut(x + rx, y + ry) { drawer(tile); }
            }
        }
    }

    pub fn has_overlap(&self, world: &World, x: i32, y: i32) -> bool {
        let block = &world.blocks[self.draw_block as usize];
        if let Some(tile) = world.tile(x, y) {
            let is_center = world.build(x, y).is_none_or(|building| building.tile == tile.pos());
            if is_center && tile.block != self.draw_block && world.blocks[tile.block as usize].size == block.size {
                return false;
            }
        }
        let offset = -(block.size - 1) / 2;
        for dx in 0..block.size {
            for dy in 0..block.size {
                if world.tile(x + offset + dx, y + offset + dy).is_some_and(|tile| world.blocks[tile.block as usize].is_multiblock()) { return true; }
            }
        }
        false
    }

    /// Paints with the selected block. The content-specific `placeEnded` callback
    /// receives the same tile/rotation when a block has saveConfig enabled.
    pub fn draw_blocks(&mut self, world: &mut World, mut x: i32, mut y: i32, square: bool, force_overlay: bool,
        mut tester: impl FnMut(&Tile) -> bool, mut place_ended: impl FnMut(&mut World, i32, i32, ContentId, i32)) {
        let block = world.blocks[self.draw_block as usize].clone();
        if block.is_multiblock() {
            x = x.clamp((block.size - 1) / 2, world.width() - block.size / 2 - 1);
            y = y.clamp((block.size - 1) / 2, world.height() - block.size / 2 - 1);
            if !self.has_overlap(world, x, y) {
                EditorTile::set_block(self, world, x, y, block.id, self.draw_team, self.rotation, false);
                self.add_tile_op(TileOp::get(x, y, OperationType::Team, self.draw_team as i8 as i32));
            }
            return;
        }
        let is_floor = block.is_floor() && block.id != 0;
        let radius = self.brush_size as i32;
        let distance = self.brush_size - 0.5 + 0.0001;
        for rx in -radius..=radius {
            for ry in -radius..=radius {
                if !square && (rx * rx + ry * ry) as f32 >= distance * distance { continue; }
                let (wx, wy) = (x + rx, y + ry);
                let Some(tile) = world.tile(wx, wy) else { continue; };
                if !tester(tile) { continue; }
                let old_data = TileOpData::get(tile.data, tile.floor_data, tile.overlay_data);
                let old_extra_data = tile.extra_data;
                let record_data = block.save_data || world.blocks[tile.floor as usize].save_data
                    || world.blocks[tile.overlay as usize].save_data || world.blocks[tile.block as usize].save_data;
                if record_data {
                    self.add_tile_op(TileOp::get(wx, wy, OperationType::Data, old_data));
                    self.add_tile_op(TileOp::get(wx, wy, OperationType::DataExtra, old_extra_data));
                }
                let before = self.ops();
                let mut changed = false;
                if is_floor {
                    if force_overlay {
                        EditorTile::set_overlay(self, world, wx, wy, block.id, false);
                        changed = true;
                    } else if !(world.floors[&block.id].wall_ore && !world.blocks[world.tiles.getn(wx, wy).block as usize].solid) {
                        EditorTile::set_floor(self, world, wx, wy, block.id, false);
                        if !world.blocks[world.tiles.getn(wx, wy).overlay as usize].is_overlay() && !world.floors[&block.id].supports_overlay {
                            EditorTile::set_overlay(self, world, wx, wy, 0, false);
                        }
                        changed = true;
                    }
                } else if !(world.blocks[world.tiles.getn(wx, wy).block as usize].is_multiblock() && !block.is_multiblock()) {
                    if block.rotate && world.build(wx, wy).is_some_and(|building| building.rotation != self.rotation) {
                        self.add_tile_op(TileOp::get(wx, wy, OperationType::Rotation, self.rotation as i8 as i32));
                    }
                    EditorTile::set_block(self, world, wx, wy, block.id, self.draw_team, self.rotation, false);
                    changed = !block.synthetic();
                    if block.synthetic() { self.add_tile_op(TileOp::get(wx, wy, OperationType::Team, self.draw_team as i8 as i32)); }
                }
                if changed && block.save_config {
                    place_ended(world, wx, wy, block.id, self.rotation);
                    self.invalidations.static_tiles.insert(world.tiles.getn(wx, wy).pos());
                }
                let tile = world.tiles.getn(wx, wy);
                if record_data && self.ops() == before && old_data == TileOpData::get(tile.data, tile.floor_data, tile.overlay_data) && old_extra_data == tile.extra_data {
                    self.remove_last_ops(2);
                }
            }
        }
    }

    pub fn add_cliffs(&mut self, world: &mut World, cliff: ContentId) {
        const D8: [(i32, i32); 8] = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if !world.blocks[tile.block as usize].is_static() || tile.block == cliff { continue; }
            let (x, y) = (tile.x as i32, tile.y as i32);
            let mut rotation = 0;
            for (bit, (dx, dy)) in D8.iter().copied().enumerate() {
                if world.tile(x + dx, y + dy).is_some_and(|other| !world.blocks[other.block as usize].is_static()) { rotation |= 1 << bit; }
            }
            if rotation != 0 { EditorTile::set_block(self, world, x, y, cliff, 0, 0, false); }
            world.tiles.geti_mut(index).data = rotation as i8;
        }
        for index in 0..world.tiles.array.len() {
            let tile = world.tiles.geti(index);
            if tile.block != cliff && world.blocks[tile.block as usize].is_static() {
                let (x, y) = (tile.x as i32, tile.y as i32);
                EditorTile::set_block(self, world, x, y, 0, 0, 0, false);
            }
        }
        self.flush_op();
    }

    pub fn clear_op(&mut self) { self.stack.clear(); }
    pub fn can_undo(&self) -> bool { self.stack.can_undo() }
    pub fn can_redo(&self) -> bool { self.stack.can_redo() }

    pub fn undo(&mut self, world: &mut World) {
        self.stack.undo(&mut WorldOperationTarget { world, invalidations: &mut self.invalidations });
    }

    pub fn redo(&mut self, world: &mut World) {
        self.stack.redo(&mut WorldOperationTarget { world, invalidations: &mut self.invalidations });
    }

    pub fn flush_op(&mut self) {
        if self.current_op.as_ref().is_some_and(|operation| !operation.is_empty()) {
            self.stack.add(self.current_op.take().unwrap());
        }
    }

    pub fn add_tile_op(&mut self, data: i64) {
        if self.loading { return; }
        self.current_op.get_or_insert_with(DrawOperation::new).add_operation(data);
        self.invalidations.static_tiles.insert((TileOp::x(data) << 16) | (TileOp::y(data) & 0xffff));
    }

    pub fn ops(&self) -> usize { self.current_op.as_ref().map_or(0, DrawOperation::size) }

    pub fn remove_last_ops(&mut self, amount: usize) {
        if self.loading { return; }
        if let Some(operation) = self.current_op.as_mut() { operation.remove(amount); }
    }
}
