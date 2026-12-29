// Source: core/src/mindustry/world/draw/DrawWeave.java
use super::{DrawBehavior, DrawContext, sprite};
use crate::{
    arc::math::{Mathf, Rand},
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::line_angle_center,
        pal::Pal,
    },
    world::{Block, TILE_SIZE},
};
#[derive(Clone, Debug, Default)]
pub struct DrawWeave {
    pub x: f32,
    pub y: f32,
}
impl DrawBehavior for DrawWeave {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        sprite(
            d,
            &r.region(&format!("{}-weave", c.block.name)),
            c.building.x,
            c.building.y,
            c.total_progress,
        );
        d.color = Pal::ACCENT;
        d.alpha(c.warmup);
        let x = c.building.x
            + self.x
            + Mathf::sin_scaled(c.total_progress, 6.0, TILE_SIZE / 3.0 * c.block.size as f32);
        let y = c.building.y + self.y;
        line_angle_center(d, x, y, 90.0, c.block.size as f32 * TILE_SIZE / 2.0);
        d.reset();
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource, _: &TextureRegion) -> Vec<TextureRegion> {
        vec![r.region(&format!("{}-weave", b.name))]
    }
}
