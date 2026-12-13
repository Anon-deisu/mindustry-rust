// Source: core/src/mindustry/world/blocks/environment/StaticTree.java
use super::{wobble_prop::variant_region, StaticWall};
use crate::{
    core::World,
    graphics::draw::{DrawList, RegionSource},
    world::{Tile, TILE_SIZE},
    ContentId,
};
#[derive(Clone, Debug)]
pub struct StaticTree {
    pub wall: StaticWall,
}
impl StaticTree {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut wall = StaticWall::new(id, name);
        wall.prop.block.variants = 0;
        Self { wall }
    }
    pub fn draw_base(
        &self,
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let block = &self.wall.prop.block;
        let region = variant_region(block, tile, regions);
        let crop = (region.width as i32 - (TILE_SIZE * 4.0) as i32) / 2;
        let (mut left, mut top, mut width, mut height) = (0.0, 0.0, region.width, region.height);
        let (mut ox, mut oy) = (0.0, 0.0);
        for (i, (dx, dy)) in [(1, 0), (0, 1), (-1, 0), (0, -1)].into_iter().enumerate() {
            if world
                .tile(tile.x as i32 + dx, tile.y as i32 + dy)
                .is_some_and(|other| world.static_walls.contains_key(&other.block))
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
        draw.sprite_slice(
            &region.name,
            [left, top, width, height],
            [tile.drawx(block) + ox * 0.25, tile.drawy(block) + oy * 0.25],
            [width * region.scale, height * region.scale],
            0.0,
        );
    }
}
