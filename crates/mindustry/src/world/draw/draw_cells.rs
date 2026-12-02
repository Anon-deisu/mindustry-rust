// Source: core/src/mindustry/world/draw/DrawCells.java
use super::{DrawBehavior, DrawContext, fill_circle, white};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::{
        draw::{DrawList, RegionSource},
        drawf::Drawf,
    },
};
#[derive(Clone, Debug)]
pub struct DrawCells {
    pub color: Color,
    pub particle_color_from: Color,
    pub particle_color_to: Color,
    pub particles: i32,
    pub range: f32,
    pub recurrence: f32,
    pub radius: f32,
    pub lifetime: f32,
}
impl Default for DrawCells {
    fn default() -> Self {
        Self {
            color: white(),
            particle_color_from: Color::new(0.0, 0.0, 0.0, 1.0),
            particle_color_to: Color::new(0.0, 0.0, 0.0, 1.0),
            particles: 12,
            range: 4.0,
            recurrence: 2.0,
            radius: 1.8,
            lifetime: 180.0,
        }
    }
}
impl DrawBehavior for DrawCells {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        Drawf::liquid(
            d,
            &r.region(&format!("{}-middle", c.block.name)),
            c.building.x,
            c.building.y,
            c.warmup,
            self.color,
            0.0,
        );
        if c.warmup > 0.001 {
            let mut rand = Rand::new(c.building.id as i64);
            for _ in 0..self.particles {
                let offset = rand.next_float() * 999999.0;
                let x = rand.range(self.range);
                let y = rand.range(self.range);
                let fin = 1.0 - (((c.world.time + offset) / self.lifetime) % self.recurrence);
                let ca = rand.random(0.1, 1.0);
                let fslope = Mathf::slope(fin);
                if fin > 0.0 {
                    d.color = self.particle_color_from;
                    d.color.lerp(self.particle_color_to, ca);
                    d.color.a = c.warmup;
                    fill_circle(d, c.building.x + x, c.building.y + y, fslope * self.radius);
                }
            }
        }
        d.color = white();
    }
}
