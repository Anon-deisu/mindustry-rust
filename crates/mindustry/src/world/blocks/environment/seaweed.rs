// Source: core/src/mindustry/world/blocks/environment/Seaweed.java
use super::{
    wobble_prop::{variant_region, wobble},
    Prop,
};
use crate::{
    arc::math::Mathf,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, Tile},
};
#[derive(Debug)]
pub struct Seaweed {
    pub prop: Prop,
}
impl Seaweed {
    pub fn new(block: &mut Block) -> Self {
        let prop = Prop::new(block);
        block.obstructs_light = false;
        Self { prop }
    }
    pub fn draw_base(
        &self,
        block: &Block,
        tile: &Tile,
        time: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let region = variant_region(block, tile, regions);
        let (x, y) = (tile.worldx(), tile.worldy());
        let rotation = Mathf::random_seed_range(tile.pos() as i64, 20.0) - 45.0
            + Mathf::sin_scaled(time + x, 50.0 * 0.5, 0.5 * 3.0)
            + Mathf::sin_scaled(time - y, 65.0 * 0.5, 0.9 * 3.0)
            + Mathf::sin_scaled(time + y - x, 85.0 * 0.5, 0.9 * 3.0);
        wobble(
            draw,
            &region,
            x,
            y,
            region.width * region.scale,
            region.height * region.scale,
            rotation,
            time,
            30.0,
            0.3,
            1.0,
            1.0,
        );
    }
}
