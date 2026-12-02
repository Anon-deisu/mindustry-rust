// Source: core/src/mindustry/world/draw/DrawCircles.java
use super::{DrawBehavior, DrawContext, DrawInterp, polygon, rgba};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::draw::{DrawList, RegionSource},
};
#[derive(Clone, Debug)]
pub struct DrawCircles {
    pub color: Color,
    pub amount: i32,
    pub sides: i32,
    pub stroke_min: f32,
    pub stroke_max: f32,
    pub time_scl: f32,
    pub radius: f32,
    pub radius_offset: f32,
    pub x: f32,
    pub y: f32,
    pub stroke_interp: DrawInterp,
}
impl Default for DrawCircles {
    fn default() -> Self {
        Self {
            color: rgba(0x7457ce),
            amount: 5,
            sides: 15,
            stroke_min: 0.2,
            stroke_max: 2.0,
            time_scl: 160.0,
            radius: 12.0,
            radius_offset: 0.0,
            x: 0.0,
            y: 0.0,
            stroke_interp: DrawInterp::PowIn(3.0),
        }
    }
}
impl DrawBehavior for DrawCircles {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if c.warmup <= 0.001 {
            return;
        }
        d.color = self.color;
        d.color.a = c.warmup * self.color.a;
        for i in 0..self.amount {
            let life = (c.world.time / self.time_scl + i as f32 / self.amount as f32) % 1.0;
            d.stroke = c.warmup
                * (self.stroke_max
                    + (self.stroke_min - self.stroke_max) * self.stroke_interp.apply(life));
            polygon(
                d,
                c.building.x + self.x,
                c.building.y + self.y,
                self.sides,
                self.radius_offset + life * self.radius,
                0.0,
                false,
            );
        }
        d.reset();
    }
}
