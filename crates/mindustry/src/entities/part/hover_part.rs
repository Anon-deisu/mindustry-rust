// Source: core/src/mindustry/entities/part/HoverPart.java
use super::{DrawPart, PartParams};
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::draw::DrawList,
    world::draw::polygon,
};
#[derive(Clone, Debug)]
pub struct HoverPart {
    pub radius: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub phase: f32,
    pub stroke: f32,
    pub min_stroke: f32,
    pub circles: i32,
    pub sides: i32,
    pub color: Color,
    pub mirror: bool,
    pub layer: f32,
    pub layer_offset: f32,
}
impl Default for HoverPart {
    fn default() -> Self {
        Self {
            radius: 4.0,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            phase: 50.0,
            stroke: 3.0,
            min_stroke: 0.12,
            circles: 2,
            sides: 4,
            color: Color::WHITE,
            mirror: false,
            layer: -1.0,
            layer_offset: 0.0,
        }
    }
}
impl HoverPart {
    pub fn draw(&self, part: &DrawPart, p: &PartParams, d: &mut DrawList, time: f32) {
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        if part.under && part.turret_shading {
            d.z = z - 0.0001;
        }
        d.z += self.layer_offset;
        let count = if self.mirror && p.side_override == -1 {
            2
        } else {
            1
        };
        d.color = self.color;
        for c in 0..self.circles {
            let fin = (time / self.phase + c as f32 / self.circles as f32) % 1.0;
            d.stroke = (1.0 - fin) * self.stroke + self.min_stroke;
            for s in 0..count {
                let i = if p.side_override == -1 {
                    s
                } else {
                    p.side_override
                };
                let sign = if i == 0 { 1.0 } else { -1.0 } * p.side_multiplier as f32;
                let cos = Mathf::cos_deg(p.rotation - 90.0);
                let sin = Mathf::sin_deg(p.rotation - 90.0);
                polygon(
                    d,
                    p.x + self.x * sign * cos - self.y * sin,
                    p.y + self.x * sign * sin + self.y * cos,
                    self.sides,
                    self.radius * fin,
                    p.rotation + self.rotation * sign,
                    false,
                );
            }
        }
        d.reset();
        d.z = z;
    }
}
