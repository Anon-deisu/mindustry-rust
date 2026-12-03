// Source: core/src/mindustry/world/blocks/environment/TiledWall.java
use super::{
    tiled_floor::{draw_tiled, scan, TiledState},
    StaticWall,
};
use crate::{
    core::World,
    graphics::draw::{DrawList, RegionSource},
    world::Tile,
    ContentId,
};
#[derive(Clone, Debug)]
pub struct TiledWall {
    pub wall: StaticWall,
    pub max_size: i32,
}
impl TiledWall {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        Self {
            wall: StaticWall::new(id, name),
            max_size: 3,
        }
    }
    pub fn with_variants(
        id: ContentId,
        name: impl Into<String>,
        variants: i32,
        max_size: i32,
    ) -> Self {
        let mut wall = Self::new(id, name);
        wall.wall.prop.block.variants = variants;
        wall.max_size = max_size;
        wall
    }
    pub fn block_changed(&self, world: &World, tile: &Tile, headless: bool) {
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
                self.wall.prop.block.id,
                self.max_size,
                true,
                headless,
            );
        }
    }
    pub fn draw_base(
        &self,
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut state = world.tiles.get_tmp_block_state(tile.array(world.width()));
        if TiledState::changes(state) != world.tile_changes {
            scan(
                world,
                tile,
                self.wall.prop.block.id,
                self.max_size,
                true,
                false,
            );
            state = world.tiles.get_tmp_block_state(tile.array(world.width()));
        }
        draw_tiled(
            &self.wall.prop.block.name,
            self.wall.prop.block.variants,
            self.max_size,
            state,
            tile,
            regions,
            draw,
        );
    }
}
