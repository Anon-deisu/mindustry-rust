// Source: core/src/mindustry/world/blocks/environment/StaticTree.java
use super::{StaticWall, wobble_prop::variant_region};
use crate::{
    core::World,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, TILE_SIZE, Tile},
};
#[derive(Debug)]
pub struct StaticTree {
    pub wall: StaticWall,
}
impl StaticTree {
    pub fn new(block: &mut Block) -> Self {
        let wall = StaticWall::new(block);
        block.variants = 0;
        Self { wall }
    }
    pub fn draw_base(
        &self,
        block: &Block,
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let region = variant_region(block, tile, regions);
        let crop = (region.width as i32 - (TILE_SIZE * 4.0) as i32) / 2;
        let (mut left, mut top, mut width, mut height) = (0.0, 0.0, region.width, region.height);
        let (mut ox, mut oy) = (0.0, 0.0);
        for (i, (dx, dy)) in [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
            if world
                .tile(tile.x as i32 + dx, tile.y as i32 + dy)
                .is_some_and(|other| world.static_wall(&other.block).is_some())
            {
                match i {
                    0 => {
                        width -= crop as f32;
                        ox -= crop as f32 / 2.0;
                    }
                    1 => {
                        top += crop as f32;
                        height -= crop as f32;
                        oy -= crop as f32 / 2.0;
                    }
                    2 => {
                        left += crop as f32;
                        width -= crop as f32;
                        ox += crop as f32 / 2.0;
                    }
                    _ => {
                        height -= crop as f32;
                        oy += crop as f32 / 2.0;
                    }
                }
            }
        }
        let draw_scale = 1.0 / regions.region("scale_marker").width;
        draw.sprite_slice(
            &region.name,
            [left, top, width, height],
            [
                tile.drawx(block) + ox * draw_scale,
                tile.drawy(block) + oy * draw_scale,
            ],
            [width * region.scale, height * region.scale],
            0.0,
        );
    }
}
