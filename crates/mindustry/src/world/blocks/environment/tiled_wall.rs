// Source: core/src/mindustry/world/blocks/environment/TiledWall.java
use super::{
    StaticWall,
    tiled_floor::{TileSheet, TiledState, load_sheets, scan},
};
use crate::{
    core::World,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, Tile},
};
#[derive(Debug)]
pub struct TiledWall {
    pub wall: StaticWall,
    pub max_size: i32,
    pub(crate) declared_regions: Option<Vec<String>>,
    sized_regions: Vec<Vec<TileSheet>>,
}
impl TiledWall {
    pub fn new(block: &mut Block) -> Self {
        Self {
            wall: StaticWall::new(block),
            max_size: 3,
            declared_regions: None,
            sized_regions: Vec::new(),
        }
    }
    pub fn with_variants(block: &mut Block, variants: i32, max_size: i32) -> Self {
        let mut wall = Self::new(block);
        block.variants = variants;
        wall.max_size = max_size;
        wall
    }
    pub(super) fn load(&mut self, block: &Block, regions: &impl RegionSource) {
        self.sized_regions = load_sheets(block, self.max_size, &mut self.declared_regions, regions);
    }
    pub fn block_changed(&self, block: &Block, world: &World, tile: &Tile, headless: bool) {
        if headless {
            return;
        }
        if !world.is_generating()
            && TiledState::changes(world.tiles.get_tmp_block_state(tile.array(world.width())))
                != world.tile_changes
        {
            scan(
                world,
                tile,
                &block.reference(),
                self.max_size,
                true,
                headless,
            );
        }
    }
    pub fn draw_base(
        &self,
        block: &Block,
        world: &World,
        tile: &Tile,
        _regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut state = world.tiles.get_tmp_block_state(tile.array(world.width()));
        if TiledState::changes(state) != world.tile_changes {
            scan(world, tile, &block.reference(), self.max_size, true, false);
            state = world.tiles.get_tmp_block_state(tile.array(world.width()));
        }
        let size = TiledState::size(state).clamp(1, self.max_size);
        let (cx, cy) = (TiledState::x(state), TiledState::y(state));
        let variant = self.wall.variant(tile.x as i32 - cx, tile.y as i32 - cy, block.variants);
        self.sized_regions[(size - 1) as usize][variant as usize].draw(size, cx, cy, tile, draw);
    }
}
