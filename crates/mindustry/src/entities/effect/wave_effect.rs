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
    cell::RefCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};

/// A configured shockwave, captured by its canonical Effect definition.
#[derive(Clone)]
pub struct WaveEffect<B = Effect> {
    pub base: B,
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

    /// Moves the one base definition; subtype parameters contain no second Effect.
    pub fn into_effect(self, name: impl Into<String>) -> Effect {
        let Self {
            base: mut effect,
            color_from,
            color_to,
            light_color,
            size_from,
            size_to,
            light_scl,
            light_opacity,
            sides,
            rotation,
            stroke_from,
            stroke_to,
            interp,
            light_interp,
            offset_x,
            offset_y,
        } = self;
        effect.name = name.into();
        effect.renderer = render_wave;
        effect.initializer = Some(init_wave);
        effect.definition_data = Some(Rc::new(RefCell::new(WaveEffect {
            base: (),
            color_from,
            color_to,
            light_color,
            size_from,
            size_to,
            light_scl,
            light_opacity,
            sides,
            rotation,
            stroke_from,
            stroke_to,
            interp,
            light_interp,
            offset_x,
            offset_y,
        })));
        effect
    }

    pub fn register(self, effects: &mut EffectSystem, name: impl Into<String>) -> i32 {
        effects.register(self.into_effect(name))
    }
}

impl<B> WaveEffect<B> {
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
    e.definition_data::<RefCell<WaveEffect<()>>>()
        .unwrap()
        .borrow()
        .render(e, draw, lights, lighting);
}

fn init_wave(effect: &mut Effect) {
    let state = effect
        .definition_data
        .as_ref()
        .unwrap()
        .downcast_ref::<RefCell<WaveEffect<()>>>()
        .unwrap()
        .borrow();
    effect.clip = Mathf::max(
        effect.clip,
        Mathf::max(state.size_from, state.size_to) + Mathf::max(state.stroke_from, state.stroke_to),
    );
}
