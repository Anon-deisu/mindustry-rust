// Source: core/src/mindustry/world/draw/DrawCrucibleFlame.java
use super::{DrawBehavior, DrawContext, DrawInterp, fill_circle, line_circle, rgba};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::draw::{BlendMode, DrawList, RegionSource},
};
#[derive(Clone, Debug)]
pub struct DrawCrucibleFlame {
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
    pub particle_size: f32,
    pub fade_margin: f32,
    pub rotate_scl: f32,
    pub particle_interp: DrawInterp,
}
impl Default for DrawCrucibleFlame {
    fn default() -> Self {
        Self {
            flame_color: rgba(0xf58349),
            mid_color: rgba(0xf2d585),
            flame_rad: 1.0,
            circle_space: 2.0,
            flame_radius_scl: 10.0,
            flame_radius_mag: 0.6,
            circle_stroke: 1.5,
            x: 0.0,
            y: 0.0,
            alpha: 0.5,
            particles: 30,
            particle_life: 70.0,
            particle_rad: 7.0,
            particle_size: 3.0,
            fade_margin: 0.4,
            rotate_scl: 1.5,
            particle_interp: DrawInterp::PowIn(1.5),
        }
    }
}
impl DrawBehavior for DrawCrucibleFlame {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if c.warmup > 0.0 && self.flame_color.a > 0.001 {
            d.stroke = self.circle_stroke * c.warmup;
            let si = Mathf::absin(c.world.time, self.flame_radius_scl, self.flame_radius_mag);
            let a = self.alpha * c.warmup;
            d.blend = BlendMode::Additive;
            d.color = self.mid_color;
            d.color.a = a;
            fill_circle(
                d,
                c.building.x + self.x,
                c.building.y + self.y,
                self.flame_rad + si,
            );
            d.color = self.flame_color;
            d.color.a = a;
            line_circle(
                d,
                c.building.x + self.x,
                c.building.y + self.y,
                (self.flame_rad + self.circle_space + si) * c.warmup,
            );
            let base = c.world.time / self.particle_life;
            let mut rand = Rand::new(c.building.id as i64);
            for _ in 0..self.particles {
                let fin = (rand.random_max(1.0) + base) % 1.0;
                let fout = 1.0 - fin;
                let angle = rand.random_max(360.0) + (c.world.time / self.rotate_scl) % 360.0;
                let len = self.particle_rad * self.particle_interp.apply(fout);
                d.color.a = a * (1.0 - Mathf::curve_from(fin, 1.0 - self.fade_margin));
                fill_circle(
                    d,
                    c.building.x + Mathf::cos_deg(angle) * len + self.x,
                    c.building.y + Mathf::sin_deg(angle) * len + self.y,
                    self.particle_size * fin * c.warmup,
                );
            }
            d.blend = BlendMode::Normal;
            d.reset();
        }
    }
}
