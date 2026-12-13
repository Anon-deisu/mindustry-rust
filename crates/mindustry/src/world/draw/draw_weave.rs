// Source: core/src/mindustry/world/draw/DrawWeave.java
use super::{DrawBehavior, DrawContext, sprite};
use crate::{
    arc::math::{Mathf, Rand},
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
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
        d.color.a = c.warmup;
        let x = c.building.x
            + self.x
            + Mathf::sin_scaled(c.total_progress, 6.0, TILE_SIZE / 3.0 * c.block.size as f32);
        let y = c.building.y + self.y;
        let half = c.block.size as f32 * TILE_SIZE / 4.0;
        crate::entities::effect::lines::line(d, x, y - half, x, y + half, true);
        d.reset();
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource) -> Vec<TextureRegion> {
        vec![r.region(&format!("{}-weave", b.name))]
    }
}
