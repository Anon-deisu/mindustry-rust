// Source: core/src/mindustry/entities/effect/WaveEffect.java
use super::{Effect, EffectContainer, EffectSystem};
use crate::{
    arc::{
        graphics::Color,
        math::{
            Angles, Mathf,
            interp::{Interp, Interpolation},
        },
    },
    graphics::{
        DrawList,
        light_renderer::{LightRenderer, Lighting},
    },
};
use std::{
    ops::{Deref, DerefMut},
    rc::Rc,
};

/// A configured shockwave, captured by its canonical Effect definition.
#[derive(Clone)]
pub struct WaveEffect {
    pub base: Effect,
    pub color_from: Color,
    pub color_to: Color,
    pub light_color: Option<Color>,
    pub size_from: f32,
    pub size_to: f32,
    pub light_scl: f32,
    pub light_opacity: f32,
    pub sides: i32,
    pub rotation: f32,
    pub stroke_from: f32,
    pub stroke_to: f32,
    pub interp: Interp,
    pub light_interp: Interp,
    pub offset_x: f32,
    pub offset_y: f32,
}

impl Default for WaveEffect {
    fn default() -> Self {
        Self {
            base: Effect::new("", 50.0, 0.0, render_wave),
            color_from: Color::WHITE,
            color_to: Color::WHITE,
            light_color: None,
            size_from: 0.0,
            size_to: 100.0,
            light_scl: 3.0,
            light_opacity: 0.8,
            sides: -1,
            rotation: 0.0,
            stroke_from: 2.0,
            stroke_to: 0.0,
            interp: Interp::LINEAR,
            light_interp: Interp::REVERSE,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

impl WaveEffect {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn init(&mut self) {
        self.base.clip = Mathf::max(
            self.base.clip,
            Mathf::max(self.size_from, self.size_to) + Mathf::max(self.stroke_from, self.stroke_to),
        );
    }

    pub fn render(
        &self,
        e: &EffectContainer<'_>,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        let fin = e.fin();
        let ifin = self.interp.apply(fin);
        let x = e.x + Angles::trnsx_xy(e.rotation, self.offset_x, self.offset_y);
        let y = e.y + Angles::trnsy_xy(e.rotation, self.offset_x, self.offset_y);

        draw.color = self.color_from;
        draw.color.lerp(self.color_to, ifin);
        draw.stroke = self
            .interp
            .apply_range(self.stroke_from, self.stroke_to, fin);

        let radius = self.interp.apply_range(self.size_from, self.size_to, fin);
        let sides = if self.sides <= 0 {
            11_i32.wrapping_add((radius * 0.4) as i32)
        } else {
            self.sides
        };
        crate::world::draw::polygon(draw, x, y, sides, radius, self.rotation + e.rotation, false);
        lights.add(
            lighting,
            x,
            y,
            radius * self.light_scl,
            self.light_color.unwrap_or(draw.color),
            self.light_opacity * self.light_interp.apply(fin),
        );
    }

    /// Owns the configured WaveEffect independently of the per-spawn Effect.data payload.
    pub fn into_effect(mut self, name: impl Into<String>) -> Effect {
        self.init();
        let mut effect = Effect::new(name, self.base.lifetime, self.base.clip, render_wave);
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

impl Deref for WaveEffect {
    type Target = Effect;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for WaveEffect {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

fn render_wave(
    e: &mut EffectContainer<'_>,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    e.definition_data::<WaveEffect>()
        .unwrap()
        .render(e, draw, lights, lighting);
}
