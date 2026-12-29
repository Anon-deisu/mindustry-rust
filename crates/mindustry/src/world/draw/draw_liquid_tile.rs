// Source: core/src/mindustry/world/draw/DrawLiquidTile.java
use super::{DrawBehavior, DrawContext};
use crate::{
    ContentId,
    arc::math::Rand,
    graphics::draw::{DrawList, RegionSource},
    world::blocks::liquid::liquid_block::draw_tiled_frames,
};
#[derive(Clone, Debug)]
pub struct DrawLiquidTile {
    pub draw_liquid: Option<ContentId>,
    pub padding: f32,
    pub pad_left: f32,
    pub pad_right: f32,
    pub pad_top: f32,
    pub pad_bottom: f32,
    pub alpha: f32,
}
impl Default for DrawLiquidTile {
    fn default() -> Self {
        Self {
            draw_liquid: None,
            padding: 0.0,
            pad_left: -1.0,
            pad_right: -1.0,
            pad_top: -1.0,
            pad_bottom: -1.0,
            alpha: 1.0,
        }
    }
}
impl DrawLiquidTile {
    pub fn new(liquid: ContentId) -> Self {
        Self {
            draw_liquid: Some(liquid),
            ..Self::default()
        }
    }
}
impl DrawBehavior for DrawLiquidTile {
    fn prepare(&mut self) {
        for value in [
            &mut self.pad_left,
            &mut self.pad_right,
            &mut self.pad_top,
            &mut self.pad_bottom,
        ] {
            if *value < 0.0 {
                *value = self.padding;
            }
        }
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let liquids = c.building.liquids.as_ref().unwrap();
        let id = self.draw_liquid.unwrap_or_else(|| liquids.current());
        let liquid = &c.world.liquids[id as usize];
        let alpha = liquids.get(id) / c.block.liquid_capacity * self.alpha;
        draw_tiled_frames(
            c.block.size,
            c.building,
            [self.pad_left, self.pad_right, self.pad_top, self.pad_bottom],
            liquid,
            alpha,
            c.world.time,
            r,
            d,
        );
    }
}
