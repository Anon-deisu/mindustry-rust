// Source: core/src/mindustry/entities/effect/ExplosionEffect.java
use super::{Effect, EffectContainer, EffectSystem};
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf},
    },
    graphics::{
        DrawList, Pal,
        light_renderer::{LightRenderer, Lighting},
    },
    world::draw::{fill_circle, line_circle},
};
use std::{
    ops::{Deref, DerefMut},
    rc::Rc,
};

#[derive(Clone)]
pub struct ExplosionEffect {
    pub base: Effect,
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

impl Default for ExplosionEffect {
    fn default() -> Self {
        Self {
            base: Effect::new("", 22.0, 100.0, render_explosion),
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

impl ExplosionEffect {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn render(
        &self,
        e: &EffectContainer<'_>,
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
            e.id.wrapping_add(1) as i64,
            self.sparks,
            1.0 + self.spark_rad * e.finpow(),
            |x, y| {
                let angle = Mathf::angle(x, y);
                let length = 1.0 + e.fout() * self.spark_len;
                draw.line(
                    [e.x + x, e.y + y],
                    [
                        e.x + x + Angles::trnsx(angle, length),
                        e.y + y + Angles::trnsy(angle, length),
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

    pub fn into_effect(self, name: impl Into<String>) -> Effect {
        let mut effect = Effect::new(name, self.base.lifetime, self.base.clip, self.base.renderer);
        effect.start_delay = self.base.start_delay;
        effect.base_rotation = self.base.base_rotation;
        effect.follow_parent = self.base.follow_parent;
        effect.rot_with_parent = self.base.rot_with_parent;
        effect.layer = self.base.layer;
        effect.layer_duration = self.base.layer_duration;
        effect.is_none = self.base.is_none;
        effect.definition_data = Some(Rc::new(self));
        effect
    }

    pub fn register(self, effects: &mut EffectSystem, name: impl Into<String>) -> i32 {
        effects.register(self.into_effect(name))
    }
}

impl Deref for ExplosionEffect {
    type Target = Effect;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for ExplosionEffect {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

fn render_explosion(
    e: &mut EffectContainer<'_>,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    e.definition_data::<ExplosionEffect>()
        .unwrap()
        .render(e, draw, lights, lighting);
}
