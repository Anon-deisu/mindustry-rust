// Source: core/src/mindustry/entities/part/ShapePart.java
use super::{DrawPart, PartParams, PartProgress};
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::draw::DrawList,
    world::draw::{fill_circle, line_circle, polygon},
};
#[derive(Clone, Debug)]
pub struct ShapePart {
    pub circle: bool,
    pub hollow: bool,
    pub sides: i32,
    pub radius: f32,
    pub radius_to: f32,
    pub stroke: f32,
    pub stroke_to: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub move_x: f32,
    pub move_y: f32,
    pub move_rot: f32,
    pub rotate_speed: f32,
    pub color: Option<Color>,
    pub color_to: Option<Color>,
    pub mirror: bool,
    pub clamp_progress: bool,
    pub progress: PartProgress,
    pub layer: f32,
    pub layer_offset: f32,
}
impl Default for ShapePart {
    fn default() -> Self {
        Self {
            circle: false,
            hollow: false,
            sides: 3,
            radius: 3.0,
            radius_to: -1.0,
            stroke: 1.0,
            stroke_to: -1.0,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            move_x: 0.0,
            move_y: 0.0,
            move_rot: 0.0,
            rotate_speed: 0.0,
            color: Some(Color::WHITE),
            color_to: None,
            mirror: false,
            clamp_progress: true,
            progress: PartProgress::Warmup,
            layer: -1.0,
            layer_offset: 0.0,
        }
    }
}
impl ShapePart {
    pub fn draw(&self, part: &DrawPart, p: &PartParams, d: &mut DrawList, time: f32) {
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        if part.under && part.turret_shading {
            d.z = z - 0.0001;
        }
        d.z += self.layer_offset;
        let prog = self.progress.get_clamp(p, time, self.clamp_progress);
        let base_rot = time * self.rotate_speed;
        let radius = if self.radius_to < 0.0 {
            self.radius
        } else {
            self.radius + (self.radius_to - self.radius) * prog
        };
        let stroke = if self.stroke_to < 0.0 {
            self.stroke
        } else {
            self.stroke + (self.stroke_to - self.stroke) * prog
        };
        let count = if self.mirror && p.side_override == -1 {
            2
        } else {
            1
        };
        for s in 0..count {
            let i = if p.side_override == -1 {
                s
            } else {
                p.side_override
            };
            let sign = if i == 0 { 1.0 } else { -1.0 } * p.side_multiplier as f32;
            let (x, y) = (
                (self.x + self.move_x * prog) * sign,
                self.y + self.move_y * prog,
            );
            let cos = Mathf::cos_deg(p.rotation - 90.0);
            let sin = Mathf::sin_deg(p.rotation - 90.0);
            let (x, y) = (p.x + x * cos - y * sin, p.y + x * sin + y * cos);
            if let Some(color) = self.color {
                d.color = color;
                if let Some(to) = self.color_to {
                    d.color.lerp(to, prog);
                }
            }
            let rotation = self.move_rot * prog * sign + p.rotation - 90.0 * sign
                + self.rotation * sign
                + base_rot * sign;
            if !self.hollow {
                if self.circle {
                    fill_circle(d, x, y, radius);
                } else {
                    polygon(d, x, y, self.sides, radius, rotation, true);
                }
            } else if stroke > 0.0001 {
                d.stroke = stroke;
                if self.circle {
                    line_circle(d, x, y, radius);
                } else {
                    polygon(d, x, y, self.sides, radius, rotation, false);
                }
                d.stroke = 1.0;
            }
            if self.color.is_some() {
                d.color = Color::WHITE;
            }
        }
        d.z = z;
    }
}
