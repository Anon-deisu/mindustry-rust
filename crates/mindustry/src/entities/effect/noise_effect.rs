// Source: core/src/mindustry/entities/effect/NoiseEffect.java
use super::{Effect, EffectContainer};
use crate::{
    arc::{graphics::Color, math::Vec2},
    graphics::{DrawList, Primitive, draw::WorldDrawKind, light_renderer::{LightRenderer, Lighting}},
    type_::weather::render::{WeatherView, noise_layer},
};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct NoiseEffect {
    pub lifetime: f32,
    pub clip: f32,
    pub start_delay: f32,
    pub base_rotation: f32,
    pub follow_parent: bool,
    pub rot_with_parent: bool,
    pub layer: f32,
    pub layer_duration: f32,
    pub noise_path: String,
    pub color: Option<Color>,
    pub noise_scl: f32,
    pub opacity: f32,
    pub base_speed: f32,
    pub intensity: f32,
    pub wind: Vec2,
    pub layers: i32,
    pub layer_speed_mul: f32,
    pub layer_alpha_mul: f32,
    pub layer_scl_mul: f32,
    pub layer_color_mul: f32,
}

impl Default for NoiseEffect {
    fn default() -> Self {
        Self {
            lifetime: 50.0,
            clip: f32::MAX,
            start_delay: 0.0,
            base_rotation: 0.0,
            follow_parent: true,
            rot_with_parent: false,
            layer: crate::graphics::Layer::EFFECT,
            layer_duration: 0.0,
            noise_path: "sprites/distortAlpha.png".into(),
            color: None,
            noise_scl: 1000.0,
            opacity: 0.3,
            base_speed: 0.4,
            intensity: 1.0,
            wind: Vec2::new(1.0, 0.0),
            layers: 4,
            layer_speed_mul: -1.3,
            layer_alpha_mul: 0.7,
            layer_scl_mul: 0.8,
            layer_color_mul: 0.9,
        }
    }
}

impl NoiseEffect {
    pub fn base() -> Effect {
        Effect::new("", 50.0, f32::MAX, render)
    }
    pub fn into_effect(self, mut base: Effect) -> Effect {
        base.renderer = render;
        base.lifetime = self.lifetime;
        base.clip = self.clip;
        base.start_delay = self.start_delay;
        base.base_rotation = self.base_rotation;
        base.follow_parent = self.follow_parent;
        base.rot_with_parent = self.rot_with_parent;
        base.layer = self.layer;
        base.layer_duration = self.layer_duration;
        base.definition_data = Some(Rc::new(self));
        base
    }
    pub fn draw_layers(&self, view: WeatherView, texture_size: [f32; 2], draw: &mut DrawList) {
        let mut color = draw.color;
        let (mut speed, mut scale, mut alpha, mut offset) = (1.0, 1.0, 1.0, 0.0);
        for _ in 0..self.layers {
            let layer = noise_layer(
                &self.noise_path, texture_size, color, self.noise_scl * scale,
                alpha * self.opacity, speed * self.base_speed, self.intensity, self.wind,
                offset, view,
            );
            draw.color = layer.color;
            draw.push(Primitive::TextureSprite {
                texture_path: layer.texture_path,
                center: layer.center,
                size: layer.size,
                uv: layer.uv,
                rotation: 0.0,
            });
            speed *= self.layer_speed_mul;
            alpha *= self.layer_alpha_mul;
            scale *= self.layer_scl_mul;
            offset += 0.29;
            color.mul(self.layer_color_mul);
        }
        draw.reset();
    }
}

fn render(e: &mut EffectContainer, draw: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let noise = e.definition_data.clone().unwrap().downcast::<NoiseEffect>().unwrap();
    draw.color = noise.color.unwrap_or(e.color);
    draw.color.a *= e.fout();
    draw.defer_world(WorldDrawKind::NoiseEffect(noise));
    draw.reset();
}
