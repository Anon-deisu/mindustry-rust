// Source: core/src/mindustry/world/draw/DrawArcSmelt.java
use super::{DrawBehavior, DrawContext, fill_circle, line_circle, rgba};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Vec2},
    },
    graphics::draw::{BlendMode, DrawList, RegionSource},
};
#[derive(Clone, Debug)]
pub struct DrawArcSmelt {
    pub flame_color: Color,
    pub mid_color: Color,
    pub flame_rad: f32,
    pub circle_space: f32,
    pub flame_radius_scl: f32,
    pub flame_radius_mag: f32,
    pub circle_stroke: f32,
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
    pub particles: i32,
    pub particle_life: f32,
    pub particle_rad: f32,
    pub particle_stroke: f32,
    pub particle_len: f32,
    pub draw_center: bool,
    pub blending: BlendMode,
}
impl Default for DrawArcSmelt {
    fn default() -> Self {
        Self {
            flame_color: rgba(0xf58349),
            mid_color: rgba(0xf2d585),
            flame_rad: 1.0,
            circle_space: 2.0,
            flame_radius_scl: 3.0,
            flame_radius_mag: 0.3,
            circle_stroke: 1.5,
            x: 0.0,
            y: 0.0,
            alpha: 0.68,
            particles: 25,
            particle_life: 40.0,
            particle_rad: 7.0,
            particle_stroke: 1.1,
            particle_len: 3.0,
            draw_center: true,
            blending: BlendMode::Additive,
        }
    }
}
impl DrawBehavior for DrawArcSmelt {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if c.warmup > 0.0 && self.flame_color.a > 0.001 {
            d.stroke = self.circle_stroke * c.warmup;
            let si = Mathf::absin(c.world.time, self.flame_radius_scl, self.flame_radius_mag);
            let a = self.alpha * c.warmup;
            d.blend = self.blending;
            d.color = self.mid_color;
            d.alpha(a);
            if self.draw_center {
                fill_circle(
                    d,
                    c.building.x + self.x,
                    c.building.y + self.y,
                    self.flame_rad + si,
                );
            }
            d.color = self.flame_color;
            d.alpha(a);
            if self.draw_center {
                line_circle(
                    d,
                    c.building.x + self.x,
                    c.building.y + self.y,
                    (self.flame_rad + self.circle_space + si) * c.warmup,
                );
            }
            d.stroke = self.particle_stroke * c.warmup;
            let base = c.world.time / self.particle_life;
            let mut rand = Rand::new(c.building.id as i64);
            for _ in 0..self.particles {
                let fin = (rand.random_max(1.0) + base) % 1.0;
                let fout = 1.0 - fin;
                let angle = rand.random_max(360.0);
                let len = self.particle_rad * (1.0 - (1.0 - fin) * (1.0 - fin));
                let cos = Mathf::cos_deg(angle);
                let sin = Mathf::sin_deg(angle);
                let x = c.building.x + cos * len + self.x;
                let y = c.building.y + sin * len + self.y;
                let mut offset = Vec2::ZERO;
                offset.trns(angle, self.particle_len * fout * c.warmup);
                d.line([x, y], [x + offset.x, y + offset.y]);
            }
            d.blend = BlendMode::Normal;
            d.reset();
        }
    }
}
