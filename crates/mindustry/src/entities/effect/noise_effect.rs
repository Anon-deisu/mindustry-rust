// Source: core/src/mindustry/entities/effect/NoiseEffect.java
use super::{Effect, EffectContainer, EffectSystem};
use crate::{
    arc::{graphics::Color, math::Vec2},
    graphics::{
        DrawList, Primitive,
        light_renderer::{LightRenderer, Lighting},
    },
    type_::weather::render::{WeatherView, noise_layer},
};
use std::{
    cell::RefCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};

pub use crate::type_::weather::particle_weather::WeatherNoiseTexture as NoiseTexture;

/// Camera-wide noise layers retaining the first loaded standalone texture.
#[derive(Clone)]
pub struct NoiseEffect<B = Effect> {
    pub base: B,
    pub noise_path: String,
    /// Optional exact standalone-asset key supplied by an inline `tex` field.
    /// The renderer resolves it against its currently loaded noise textures.
    pub tex_path: Option<String>,
    pub color: Option<Color>,
    pub noise_scl: f32,
    pub opacity: f32,
    pub base_speed: f32,
    pub intensity: f32,
    pub wind_x: f32,
    pub wind_y: f32,
    pub layers: i32,
    pub layer_speed_mul: f32,
    pub layer_alpha_mul: f32,
    pub layer_scl_mul: f32,
    pub layer_color_mul: f32,
    pub tex: Option<Rc<NoiseTexture>>,
}

impl Default for NoiseEffect {
    fn default() -> Self {
        Self {
            base: Effect::new("", 50.0, f32::MAX, render_noise),
            noise_path: "sprites/distortAlpha.png".into(),
            tex_path: None,
            color: None,
            noise_scl: 1000.0,
            opacity: 0.3,
            base_speed: 0.4,
            intensity: 1.0,
            wind_x: 1.0,
            wind_y: 0.0,
            layers: 4,
            layer_speed_mul: -1.3,
            layer_alpha_mul: 0.7,
            layer_scl_mul: 0.8,
            layer_color_mul: 0.9,
            tex: None,
        }
    }
}

impl NoiseEffect {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn into_effect(self, name: impl Into<String>) -> Effect {
        let Self {
            base: mut effect,
            noise_path,
            tex_path,
            color,
            noise_scl,
            opacity,
            base_speed,
            intensity,
            wind_x,
            wind_y,
            layers,
            layer_speed_mul,
            layer_alpha_mul,
            layer_scl_mul,
            layer_color_mul,
            tex,
        } = self;
        effect.name = name.into();
        effect.renderer = render_noise;
        effect.definition_data = Some(Rc::new(RefCell::new(NoiseEffect {
            base: (),
            noise_path,
            tex_path,
            color,
            noise_scl,
            opacity,
            base_speed,
            intensity,
            wind_x,
            wind_y,
            layers,
            layer_speed_mul,
            layer_alpha_mul,
            layer_scl_mul,
            layer_color_mul,
            tex,
        })));
        effect
    }

    pub fn register(self, effects: &mut EffectSystem, name: impl Into<String>) -> i32 {
        effects.register(self.into_effect(name))
    }
}

impl<B> NoiseEffect<B> {
    pub fn render(&mut self, e: &EffectContainer<'_>, draw: &mut DrawList) {
        if self.tex.is_none() {
            let path = self.tex_path.as_deref().unwrap_or(&self.noise_path);
            self.tex = e.assets.noise_texture(path);
        }
        let Some(texture) = self.tex.as_ref() else { return; };
        let mut color = self.color.unwrap_or(e.color);
        color.a *= e.fout();
        color.clamp();
        draw_noise_layers(
            texture, color, self.noise_scl, self.opacity, self.base_speed,
            self.intensity, self.wind_x, self.wind_y, self.layers,
            self.layer_speed_mul, self.layer_alpha_mul, self.layer_scl_mul,
            self.layer_color_mul, e.assets.noise_view(), draw,
        );
        draw.reset();
    }
}

pub fn draw_noise_layers(
    texture: &NoiseTexture,
    mut color: Color,
    noise_scl: f32,
    opacity: f32,
    base_speed: f32,
    intensity: f32,
    wind_x: f32,
    wind_y: f32,
    layers: i32,
    layer_speed_mul: f32,
    layer_alpha_mul: f32,
    layer_scl_mul: f32,
    layer_color_mul: f32,
    view: WeatherView,
    draw: &mut DrawList,
) {
    let mut speed = 1.0;
    let mut scale = 1.0;
    let mut alpha = 1.0;
    let mut offset = 0.0;
    for _ in 0..layers {
        draw_noise(
            texture, color, noise_scl * scale, alpha * opacity,
            speed * base_speed, intensity, wind_x, wind_y, offset, view, draw,
        );
        speed *= layer_speed_mul;
        alpha *= layer_alpha_mul;
        scale *= layer_scl_mul;
        offset += 0.29;
        color.mul(layer_color_mul);
    }
}

pub fn draw_noise(
    texture: &NoiseTexture,
    color: Color,
    noise_scl: f32,
    opacity: f32,
    base_speed: f32,
    intensity: f32,
    wind_x: f32,
    wind_y: f32,
    offset: f32,
    view: WeatherView,
    draw: &mut DrawList,
) {
    // Draw.tint retains Draw.alpha's value and ignores the supplied color alpha.
    let layer = noise_layer(
        &texture.path, [texture.width, texture.height], color, noise_scl,
        opacity, base_speed, intensity, Vec2::new(wind_x, wind_y), offset, view,
    );
    let mut color = layer.color;
    color.a = crate::arc::math::Mathf::clamp(color.a);
    let mut tint = Color::rgba8888(color.to_float_bits().to_bits().swap_bytes());
    tint.a *= 255.0 / 254.0;
    draw.color = tint;
    draw.push(Primitive::TextureSprite {
        texture_path: layer.texture_path,
        center: layer.center,
        size: layer.size,
        uv: layer.uv,
        rotation: 0.0,
    });
}

impl Deref for NoiseEffect {
    type Target = Effect;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl DerefMut for NoiseEffect {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

fn render_noise(
    e: &mut EffectContainer<'_>,
    draw: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    e.definition_data::<RefCell<NoiseEffect<()>>>()
        .unwrap()
        .borrow_mut()
        .render(e, draw);
}
