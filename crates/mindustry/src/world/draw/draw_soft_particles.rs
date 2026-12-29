// Source: core/src/mindustry/world/draw/DrawSoftParticles.java
use super::{DrawBehavior, DrawContext, DrawInterp, rgba};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::draw::{BlendMode, DrawList, RegionSource},
};
#[derive(Clone, Debug)]
pub struct DrawSoftParticles {
    pub color: Color,
    pub color2: Color,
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
impl Default for DrawSoftParticles {
    fn default() -> Self {
        Self {
            color: rgba(0xe3ae6f),
            color2: rgba(0xd04d46),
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
impl DrawBehavior for DrawSoftParticles {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if c.warmup > 0.0 && self.color.a > 0.001 {
            let a = self.alpha * c.warmup;
            d.blend = BlendMode::Additive;
            let base = c.world.time / self.particle_life;
            let mut rand = Rand::new(c.building.id as i64);
            for _ in 0..self.particles {
                let value = (rand.random_max(1.0) + base) % 1.0;
                let fin = 1.0 - value;
                let fout = 1.0 - fin;
                let angle = rand.random_max(360.0) + (c.world.time / self.rotate_scl) % 360.0;
                let col = rand.random_max(1.0);
                d.color = self.color;
                d.color.lerp(self.color2, col);
                let len = self.particle_rad * self.particle_interp.apply(fout);
                d.alpha(a * (1.0 - Mathf::curve_from(fin, 1.0 - self.fade_margin)));
                let radius = self.particle_size * fin * c.warmup * 2.0;
                d.sprite_sized(
                    "circle-shadow",
                    [
                        c.building.x + self.x + Mathf::cos_deg(angle) * len,
                        c.building.y + self.y + Mathf::sin_deg(angle) * len,
                    ],
                    [radius; 2],
                    0.0,
                );
            }
            d.blend = BlendMode::Normal;
            d.reset();
        }
    }
}
