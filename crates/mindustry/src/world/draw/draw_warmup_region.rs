// Source: core/src/mindustry/world/draw/DrawWarmupRegion.java
use super::{DrawBehavior, DrawContext, rgba, sprite};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::draw::{DrawList, RegionSource},
};
#[derive(Clone, Debug)]
pub struct DrawWarmupRegion {
    pub sin_mag: f32,
    pub sin_scl: f32,
    pub color: Color,
}
impl Default for DrawWarmupRegion {
    fn default() -> Self {
        Self {
            sin_mag: 0.6,
            sin_scl: 8.0,
            color: rgba(0xff9b59),
        }
    }
}
impl DrawBehavior for DrawWarmupRegion {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        d.color = self.color;
        d.alpha(
            c.warmup * (1.0 - self.sin_mag)
                + Mathf::absin(c.world.time, self.sin_scl, self.sin_mag) * c.warmup,
        );
        sprite(
            d,
            &r.region(&format!("{}-top", c.block.name)),
            c.building.x,
            c.building.y,
            0.0,
        );
        d.reset();
    }
}
