// Source: core/src/mindustry/world/draw/DrawParticles.java
use super::{DrawBehavior, DrawContext, DrawInterp, fill_circle, polygon, rgba};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::draw::{BlendMode, DrawList, RegionSource},
};
#[derive(Clone, Debug)]
pub struct DrawParticles {
    pub color: Color,
    pub sides: i32,
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
    pub particles: i32,
    pub particle_rotation: f32,
    pub particle_life: f32,
    pub particle_rad: f32,
    pub particle_size: f32,
    pub fade_margin: f32,
    pub rotate_scl: f32,
    pub reverse: bool,
    pub poly: bool,
    pub particle_interp: DrawInterp,
    pub particle_size_interp: DrawInterp,
    pub blending: BlendMode,
}
impl Default for DrawParticles {
    fn default() -> Self {
        Self {
            color: rgba(0xf2d585),
            sides: 12,
            x: 0.0,
            y: 0.0,
            alpha: 0.5,
            particles: 30,
            particle_rotation: 0.0,
            particle_life: 70.0,
            particle_rad: 7.0,
            particle_size: 3.0,
            fade_margin: 0.4,
            rotate_scl: 3.0,
            reverse: false,
            poly: false,
            particle_interp: DrawInterp::PowIn(1.5),
            particle_size_interp: DrawInterp::Slope,
            blending: BlendMode::Normal,
        }
    }
}
impl DrawBehavior for DrawParticles {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if c.warmup > 0.0 {
            let a = self.alpha * c.warmup;
            d.blend = self.blending;
            d.color = self.color;
            let base = c.world.time / self.particle_life;
            let mut rand = Rand::new(c.building.id as i64);
            for _ in 0..self.particles {
                let mut fin = (rand.random_max(2.0) + base) % 1.0;
                if self.reverse {
                    fin = 1.0 - fin;
                }
                let fout = 1.0 - fin;
                let angle = rand.random_max(360.0) + (c.world.time / self.rotate_scl) % 360.0;
                let len = self.particle_rad * self.particle_interp.apply(fout);
                d.color.a = a * (1.0 - Mathf::curve_from(fin, 1.0 - self.fade_margin));
                let x = c.building.x + self.x + Mathf::cos_deg(angle) * len;
                let y = c.building.y + self.y + Mathf::sin_deg(angle) * len;
                let radius = self.particle_size * self.particle_size_interp.apply(fin) * c.warmup;
                if self.poly {
                    polygon(d, x, y, self.sides, radius, self.particle_rotation, true);
                } else {
                    fill_circle(d, x, y, radius);
                }
            }
            d.blend = BlendMode::Normal;
            d.reset();
        }
    }
}
