// Source: core/src/mindustry/world/draw/DrawSpikes.java
use super::{DrawBehavior, DrawContext, rgba};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::{
        draw::{DrawList, RegionSource},
        drawf::spikes,
    },
};
#[derive(Clone, Debug)]
pub struct DrawSpikes {
    pub color: Color,
    pub amount: i32,
    pub layers: i32,
    pub stroke: f32,
    pub rotate_speed: f32,
    pub radius: f32,
    pub length: f32,
    pub x: f32,
    pub y: f32,
    pub layer_speed: f32,
}
impl Default for DrawSpikes {
    fn default() -> Self {
        Self {
            color: rgba(0x7457ce),
            amount: 10,
            layers: 1,
            stroke: 2.0,
            rotate_speed: 0.8,
            radius: 6.0,
            length: 4.0,
            x: 0.0,
            y: 0.0,
            layer_speed: -1.0,
        }
    }
}
impl DrawBehavior for DrawSpikes {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if c.warmup <= 0.001 {
            return;
        }
        d.color = self.color;
        d.alpha(c.warmup * self.color.a);
        d.stroke = self.stroke;
        let mut speed = 1.0;
        for _ in 0..self.layers {
            spikes(
                d,
                c.building.x + self.x,
                c.building.y + self.y,
                self.radius,
                self.length,
                self.amount,
                c.total_progress * self.rotate_speed * speed,
            );
            speed *= self.layer_speed;
        }
        d.reset();
    }
}
