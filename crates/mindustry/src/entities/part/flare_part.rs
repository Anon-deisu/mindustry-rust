// Source: core/src/mindustry/entities/part/FlarePart.java
use super::{DrawPart, PartParams, PartProgress};
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::{draw::DrawList, drawf::Drawf, layer::Layer, pal::Pal},
};
#[derive(Clone, Debug)]
pub struct FlarePart {
    pub sides: i32,
    pub radius: f32,
    pub radius_to: f32,
    pub stroke: f32,
    pub inner_scl: f32,
    pub inner_rad_scl: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub rot_move: f32,
    pub spin_speed: f32,
    pub follow_rotation: bool,
    pub color1: Color,
    pub color2: Color,
    pub clamp_progress: bool,
    pub progress: PartProgress,
    pub layer: f32,
}
impl Default for FlarePart {
    fn default() -> Self {
        Self {
            sides: 4,
            radius: 100.0,
            radius_to: -1.0,
            stroke: 6.0,
            inner_scl: 0.5,
            inner_rad_scl: 0.33,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            rot_move: 0.0,
            spin_speed: 0.0,
            follow_rotation: false,
            color1: Pal::TECH_BLUE,
            color2: Color::WHITE,
            clamp_progress: true,
            progress: PartProgress::Warmup,
            layer: Layer::EFFECT,
        }
    }
}
impl FlarePart {
    pub fn draw(&self, _: &DrawPart, p: &PartParams, d: &mut DrawList, time: f32) {
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        let prog = self.progress.get_clamp(p, time, self.clamp_progress);
        let i = if p.side_override == -1 {
            0
        } else {
            p.side_override
        };
        let sign = if i == 0 { 1.0 } else { -1.0 } * p.side_multiplier as f32;
        let cos = Mathf::cos_deg(p.rotation - 90.0);
        let sin = Mathf::sin_deg(p.rotation - 90.0);
        let (x, y) = (
            p.x + self.x * sign * cos - self.y * sin,
            p.y + self.x * sign * sin + self.y * cos,
        );
        let rotation = (if self.follow_rotation {
            p.rotation
        } else {
            0.0
        }) + self.rot_move * prog
            + self.rotation
            + time * self.spin_speed;
        let radius = if self.radius_to < 0.0 {
            self.radius
        } else {
            self.radius + (self.radius_to - self.radius) * prog
        };
        d.color = self.color1;
        for j in 0..self.sides {
            Drawf::tri(
                d,
                x,
                y,
                self.stroke,
                radius,
                j as f32 * 360.0 / self.sides as f32 + rotation,
            );
        }
        d.color = self.color2;
        for j in 0..self.sides {
            Drawf::tri(
                d,
                x,
                y,
                self.stroke * self.inner_scl,
                radius * self.inner_rad_scl,
                j as f32 * 360.0 / self.sides as f32 + rotation,
            );
        }
        d.color = Color::WHITE;
        d.z = z;
    }
}
