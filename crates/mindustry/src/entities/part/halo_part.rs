// Source: core/src/mindustry/entities/part/HaloPart.java
use super::{DrawPart, PartParams, PartProgress};
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::{draw::DrawList, drawf::Drawf},
    world::draw::polygon,
};
#[derive(Clone, Debug)]
pub struct HaloPart {
    pub hollow: bool,
    pub tri: bool,
    pub shapes: i32,
    pub sides: i32,
    pub radius: f32,
    pub radius_to: f32,
    pub stroke: f32,
    pub stroke_to: f32,
    pub tri_length: f32,
    pub tri_length_to: f32,
    pub halo_radius: f32,
    pub halo_radius_to: f32,
    pub x: f32,
    pub y: f32,
    pub shape_rotation: f32,
    pub move_x: f32,
    pub move_y: f32,
    pub shape_move_rot: f32,
    pub halo_rotate_speed: f32,
    pub halo_rotation: f32,
    pub rotate_speed: f32,
    pub color: Option<Color>,
    pub color_to: Option<Color>,
    pub mirror: bool,
    pub clamp_progress: bool,
    pub progress: PartProgress,
    pub layer: f32,
    pub layer_offset: f32,
}
impl Default for HaloPart {
    fn default() -> Self {
        Self {
            hollow: false,
            tri: false,
            shapes: 3,
            sides: 3,
            radius: 3.0,
            radius_to: -1.0,
            stroke: 1.0,
            stroke_to: -1.0,
            tri_length: 1.0,
            tri_length_to: -1.0,
            halo_radius: 10.0,
            halo_radius_to: -1.0,
            x: 0.0,
            y: 0.0,
            shape_rotation: 0.0,
            move_x: 0.0,
            move_y: 0.0,
            shape_move_rot: 0.0,
            halo_rotate_speed: 0.0,
            halo_rotation: 0.0,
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
impl HaloPart {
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
        let lerp = |from: f32, to: f32| {
            if to < 0.0 {
                from
            } else {
                from + (to - from) * prog
            }
        };
        let radius = lerp(self.radius, self.radius_to);
        let tri_length = lerp(self.tri_length, self.tri_length_to);
        let stroke = lerp(self.stroke, self.stroke_to);
        let halo_radius = lerp(self.halo_radius, self.halo_radius_to);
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
            let halo_rotation = (self.halo_rotation + self.halo_rotate_speed * time) * sign;
            for v in 0..self.shapes {
                let rotation = halo_rotation + v as f32 * 360.0 / self.shapes as f32 + p.rotation;
                let (sx, sy) = (
                    x + Mathf::cos_deg(rotation) * halo_radius,
                    y + Mathf::sin_deg(rotation) * halo_radius,
                );
                let point_rotation = rotation
                    + self.shape_move_rot * prog * sign
                    + self.shape_rotation * sign
                    + time * self.rotate_speed * sign;
                if self.tri {
                    if radius > 0.001 && tri_length > 0.001 {
                        Drawf::tri(d, sx, sy, radius, tri_length, point_rotation);
                    }
                } else if !self.hollow {
                    if radius > 0.001 {
                        polygon(d, sx, sy, self.sides, radius, point_rotation, true);
                    }
                } else if stroke > 0.001 {
                    d.stroke = stroke;
                    polygon(d, sx, sy, self.sides, radius, point_rotation, false);
                    d.stroke = 1.0;
                }
            }
            if self.color.is_some() {
                d.color = Color::WHITE;
            }
        }
        d.z = z;
    }
}
