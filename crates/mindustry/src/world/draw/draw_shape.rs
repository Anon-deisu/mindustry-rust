// Source: core/src/mindustry/world/draw/DrawShape.java
use super::{DrawBehavior, DrawContext, polygon};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::{
        draw::{DrawList, RegionSource},
        pal::Pal,
    },
};
#[derive(Clone, Debug)]
pub struct DrawShape {
    pub color: Color,
    pub sides: i32,
    pub radius: f32,
    pub time_scl: f32,
    pub layer: f32,
    pub x: f32,
    pub y: f32,
    pub use_warmup_radius: bool,
}
impl Default for DrawShape {
    fn default() -> Self {
        Self {
            color: Pal::ACCENT,
            sides: 4,
            radius: 2.0,
            time_scl: 1.0,
            layer: -1.0,
            x: 0.0,
            y: 0.0,
            use_warmup_radius: false,
        }
    }
}
impl DrawBehavior for DrawShape {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        d.color = self.color;
        polygon(
            d,
            c.building.x + self.x,
            c.building.y + self.y,
            self.sides,
            if self.use_warmup_radius {
                self.radius * c.warmup
            } else {
                self.radius
            },
            c.total_progress * self.time_scl,
            true,
        );
        d.reset();
        d.z = z;
    }
}
