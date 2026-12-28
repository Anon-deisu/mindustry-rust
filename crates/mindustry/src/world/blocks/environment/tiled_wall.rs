// Source: core/src/mindustry/world/blocks/environment/TiledWall.java
use super::{
    StaticWall,
    tiled_floor::{TiledState, draw_tiled, scan},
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
    /// ContentParser checks this four-dimensional array before load replaces it.
    pub sized_regions_declared: bool,
}
impl TiledWall {
    pub fn new(block: &mut Block) -> Self {
        Self {
            wall: StaticWall::new(block),
            max_size: 3,
            sized_regions_declared: false,
        }
    }
    pub fn with_variants(block: &mut Block, variants: i32, max_size: i32) -> Self {
        let mut wall = Self::new(block);
        block.variants = variants;
        wall.max_size = max_size;
        wall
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
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut state = world.tiles.get_tmp_block_state(tile.array(world.width()));
        if TiledState::changes(state) != world.tile_changes {
            scan(world, tile, &block.reference(), self.max_size, true, false);
            state = world.tiles.get_tmp_block_state(tile.array(world.width()));
        }
        draw_tiled(
            &block.name,
            block.variants,
            self.max_size,
            state,
            tile,
            regions,
            draw,
        );
    }
}
