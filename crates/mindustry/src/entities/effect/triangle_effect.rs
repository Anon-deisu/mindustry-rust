// Source: core/src/mindustry/entities/effect/TriangleEffect.java
use super::{Effect, EffectContainer, EffectSystem};
use crate::{
    arc::{
        graphics::Color,
        math::{
            Mathf, Vec2,
            interp::{Interp, Interpolation},
        },
    },
    graphics::{
        DrawList, Drawf,
        light_renderer::{LightRenderer, Lighting},
    },
};
use std::{
    cell::RefCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};

/// A configurable triangle renderer, stored in the canonical Effect definition.
#[derive(Clone)]
pub struct TriangleEffect<B = Effect> {
    pub base: B,
    pub color_from: Color,
    pub color_to: Color,
    pub flippable: bool,
    pub interp: Interp,
    pub width_interp: Option<Interp>,
    pub height_interp: Option<Interp>,
    pub color_interp: Option<Interp>,
    pub start_x: f32,
    pub start_y: f32,
    pub end_x: f32,
    pub end_y: f32,
    pub light_scl: f32,
    pub light_opacity_from: f32,
    pub light_opacity_to: f32,
    pub light_color: Option<Color>,
    pub width_from: f32,
    pub width_to: f32,
    pub height_from: f32,
    pub height_to: f32,
    pub use_rotation: bool,
    pub spin: i32,
    pub offset: f32,
}

impl Default for TriangleEffect {
    fn default() -> Self {
        Self {
            base: Effect::new("", 50.0, 0.0, render_triangle),
            color_from: Color::WHITE,
            color_to: Color::WHITE,
            flippable: false,
            interp: Interp::LINEAR,
            width_interp: None,
            height_interp: None,
            color_interp: None,
            start_x: 0.0,
            start_y: 0.0,
            end_x: 0.0,
            end_y: 0.0,
            light_scl: 8.0,
            light_opacity_from: 0.6,
            light_opacity_to: 0.0,
            light_color: None,
            width_from: 4.0,
            width_to: 0.0,
            height_from: 4.0,
            height_to: 4.0,
            use_rotation: true,
            spin: 0,
            offset: 0.0,
        }
    }
}

impl TriangleEffect {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn init(&mut self) {
        self.initialize_fields();
    }

    /// Installs the configured renderer without consuming per-spawn Effect.data.
    pub fn into_effect(self, name: impl Into<String>) -> Effect {
        let Self {
            base,
            color_from,
            color_to,
            flippable,
            interp,
            width_interp,
            height_interp,
            color_interp,
            start_x,
            start_y,
            end_x,
            end_y,
            light_scl,
            light_opacity_from,
            light_opacity_to,
            light_color,
            width_from,
            width_to,
            height_from,
            height_to,
            use_rotation,
            spin,
            offset,
        } = self;
        let mut effect = base;
        effect.name = name.into();
        effect.renderer = render_triangle;
        effect.initializer = Some(initialize_triangle);
        effect.definition_data = Some(Rc::new(RefCell::new(TriangleEffect {
            base: (),
            color_from,
            color_to,
            flippable,
            interp,
            width_interp,
            height_interp,
            color_interp,
            start_x,
            start_y,
            end_x,
            end_y,
            light_scl,
            light_opacity_from,
            light_opacity_to,
            light_color,
            width_from,
            width_to,
            height_from,
            height_to,
            use_rotation,
            spin,
            offset,
        })));
        effect
    }

    pub fn register(self, effects: &mut EffectSystem, name: impl Into<String>) -> i32 {
        effects.register(self.into_effect(name))
    }
}

impl<B> TriangleEffect<B> {
    fn initialize_fields(&mut self) {
        if self.width_interp.is_none() {
            self.width_interp = Some(self.interp);
        }
        if self.height_interp.is_none() {
            self.height_interp = Some(self.interp);
        }
        if self.color_interp.is_none() {
            self.color_interp = Some(self.interp);
        }
    }

    pub fn render(
        &self,
        e: &EffectContainer<'_>,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        let real_rotation = if self.use_rotation {
            if self.flippable {
                e.rotation.abs()
            } else {
                e.rotation
            }
        } else {
            e.definition.base_rotation
        };
        // The original computes flip but does not apply it to the position or shape.
        let _flip = if self.flippable {
            -Mathf::sign(e.rotation)
        } else {
            1
        };
        let rawfin = e.fin();
        // TriangleEffect uses interp for the color; colorInterp controls light opacity.
        let col_fin = self.interp.apply(rawfin);
        let curve = Mathf::curve(rawfin, 0.0, 1.0);
        let width = self
            .width_interp
            .unwrap()
            .apply_range(self.width_from, self.width_to, curve);
        let height =
            self.height_interp
                .unwrap()
                .apply_range(self.height_from, self.height_to, curve);
        let light_opacity = self.color_interp.unwrap().apply_range(
            self.light_opacity_from,
            self.light_opacity_to,
            curve,
        );
        let cx = self.interp.apply_range(self.start_x, self.end_x, curve);
        let cy = self.interp.apply_range(self.start_y, self.end_y, curve);
        let mut position = Vec2::new(cx, cy);
        position.rotate(real_rotation);

        draw.color = self.color_from;
        draw.color.lerp(self.color_to, col_fin);
        let light_color = self.light_color.unwrap_or(draw.color);
        Drawf::tri(
            draw,
            position.x + e.x,
            position.y + e.y,
            width,
            height,
            real_rotation + self.offset + e.time * self.spin as f32,
        );
        lights.add(
            lighting,
            position.x + e.x,
            position.y + e.y,
            self.light_scl,
            light_color,
            light_opacity * draw.color.a,
        );
    }
}

impl Deref for TriangleEffect {
    type Target = Effect;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for TriangleEffect {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

fn initialize_triangle(effect: &mut Effect) {
    let mut parameters = effect
        .definition_data
        .as_ref()
        .unwrap()
        .downcast_ref::<RefCell<TriangleEffect<()>>>()
        .unwrap()
        .borrow_mut();
    parameters.initialize_fields();
}

fn render_triangle(
    e: &mut EffectContainer<'_>,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    e.definition_data::<RefCell<TriangleEffect<()>>>()
        .unwrap()
        .borrow()
        .render(e, draw, lights, lighting);
}
