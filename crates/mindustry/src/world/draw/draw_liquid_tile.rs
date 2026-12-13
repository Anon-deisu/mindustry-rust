// Source: core/src/mindustry/world/draw/DrawLiquidTile.java
use super::{DrawBehavior, DrawContext, white};
use crate::{
    ctype::ContentRef,
    arc::math::Rand,
    graphics::draw::{DrawList, RegionSource},
    world::{TILE_SIZE, blocks::liquid::tiled_frames},
};
#[derive(Clone, Debug)]
pub struct DrawLiquidTile {
    pub draw_liquid: Option<ContentRef>,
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
    pub fn new(liquid: ContentRef) -> Self {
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
        let liquid_ref = self.draw_liquid.as_ref().unwrap_or_else(|| liquids.current());
        let liquid = c.world.liquids.resolve(liquid_ref);
        let alpha = liquids.get(liquid_ref) / c.block.liquid_capacity * self.alpha;
        if alpha < 1.0 / 255.0 {
            return;
        }
        let region = r.region(&format!(
            "fluid-{}-{}",
            if liquid.gas { "gas" } else { "liquid" },
            liquid.animation_frame(c.world.time)
        ));
        d.color = liquid.color;
        d.color.a = alpha;
        for tile in tiled_frames(
            c.block.size,
            c.building.x,
            c.building.y,
            [self.pad_left, self.pad_right, self.pad_top, self.pad_bottom],
            TILE_SIZE,
        ) {
            let width = region.width - tile.crop_right;
            let height = region.height - tile.crop_top;
            d.sprite_slice(
                &region.name,
                [0.0, tile.crop_top, width, height],
                [tile.x, tile.y],
                [width * region.scale, height * region.scale],
                0.0,
            );
        }
        d.color = white();
    }
}
