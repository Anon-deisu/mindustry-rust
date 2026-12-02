// Source: core/src/mindustry/world/draw/DrawFade.java
use super::{DrawBehavior, DrawContext, sprite};
use crate::{
    arc::math::{Mathf, Rand},
    graphics::draw::{DrawList, RegionSource},
};
#[derive(Clone, Debug)]
pub struct DrawFade {
    pub suffix: String,
    pub alpha: f32,
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for DrawFade {
    fn default() -> Self {
        Self {
            suffix: "-top".into(),
            alpha: 0.6,
            scale: 3.0,
            x: 0.0,
            y: 0.0,
        }
    }
}
impl DrawBehavior for DrawFade {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        d.color.a = Mathf::absin(c.total_progress, self.scale, self.alpha) * c.warmup;
        sprite(
            d,
            &r.region(&format!("{}{}", c.block.name, self.suffix)),
            c.building.x + self.x,
            c.building.y + self.y,
            0.0,
        );
        d.reset();
    }
}
