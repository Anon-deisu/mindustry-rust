// Source: core/src/mindustry/content/UnitTypes.java
// Source: core/src/mindustry/entities/effect/ExplosionEffect.java
// Source: core/src/mindustry/entities/effect/WaveEffect.java
use super::*;
use crate::{
    arc::math::{Angles, Mathf},
    entities::effect::{Effect, EffectContainer, EffectSystem},
    graphics::{
        DrawList,
        light_renderer::{LightRenderer, Lighting},
    },
    world::draw::{fill_circle, line_circle, polygon},
};

pub(super) struct Explosion {
    pub wave_color: Color,
    pub smoke_color: Color,
    pub spark_color: Color,
    pub wave_life: f32,
    pub wave_stroke: f32,
    pub wave_rad: f32,
    pub wave_rad_base: f32,
    pub spark_stroke: f32,
    pub spark_rad: f32,
    pub spark_len: f32,
    pub smoke_size: f32,
    pub smoke_size_base: f32,
    pub smoke_rad: f32,
    pub smokes: i32,
    pub sparks: i32,
}
impl Default for Explosion {
    fn default() -> Self {
        Self {
            wave_color: Pal::MISSILE_YELLOW,
            smoke_color: Color::GRAY,
            spark_color: Pal::MISSILE_YELLOW_BACK,
            wave_life: 6.0,
            wave_stroke: 3.0,
            wave_rad: 15.0,
            wave_rad_base: 2.0,
            spark_stroke: 1.0,
            spark_rad: 23.0,
            spark_len: 3.0,
            smoke_size: 4.0,
            smoke_size_base: 0.5,
            smoke_rad: 23.0,
            smokes: 5,
            sparks: 4,
        }
    }
}
impl Explosion {
    pub(super) fn render(
        &self,
        e: &mut EffectContainer,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        draw.color = self.wave_color;
        e.scaled(self.wave_life, |i| {
            draw.stroke = self.wave_stroke * i.fout();
            line_circle(draw, e.x, e.y, self.wave_rad_base + i.fin() * self.wave_rad);
        });
        draw.color = self.smoke_color;
        if self.smoke_size > 0.0 {
            Angles::rand_len_vectors(
                e.id as i64,
                self.smokes,
                2.0 + self.smoke_rad * e.finpow(),
                |x, y| {
                    fill_circle(
                        draw,
                        e.x + x,
                        e.y + y,
                        e.fout() * self.smoke_size + self.smoke_size_base,
                    );
                },
            );
        }
        draw.color = self.spark_color;
        draw.stroke = e.fout() * self.spark_stroke;
        Angles::rand_len_vectors(
            e.id as i64 + 1,
            self.sparks,
            1.0 + self.spark_rad * e.finpow(),
            |x, y| {
                let angle = Mathf::angle(x, y);
                let len = 1.0 + e.fout() * self.spark_len;
                draw.line(
                    [e.x + x, e.y + y],
                    [
                        e.x + x + Angles::trnsx(angle, len),
                        e.y + y + Angles::trnsy(angle, len),
                    ],
                );
                lights.add(
                    lighting,
                    e.x + x,
                    e.y + y,
                    e.fout() * self.spark_len * 4.0,
                    self.spark_color,
                    0.7,
                );
            },
        );
    }
}

pub(super) fn wave(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
    from: Color,
    to: Color,
    size: f32,
    stroke: f32,
) {
    draw.color = from;
    draw.color.lerp(to, e.fin());
    draw.stroke = stroke + (0.0 - stroke) * e.fin();
    let radius = size * e.fin();
    polygon(
        draw,
        e.x,
        e.y,
        11 + (radius * 0.4) as i32,
        radius,
        e.rotation,
        false,
    );
    lights.add(lighting, e.x, e.y, radius * 3.0, draw.color, 0.8 * e.fout());
}

pub(super) fn register_explosion(
    effects: &mut EffectSystem,
    name: &str,
    lifetime: f32,
    renderer: crate::entities::effect::EffectRenderer,
) -> i32 {
    effects.register(Effect::new(name, lifetime, 100.0, renderer))
}
