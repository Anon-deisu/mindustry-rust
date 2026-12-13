// Source: core/src/mindustry/type/Weather.java (WeatherStateComp.draw)
// Source: core/src/mindustry/type/weather/ParticleWeather.java
// Source: core/src/mindustry/core/Renderer.java
use super::Renderer;
use mindustry::{
    arc::{graphics::Color, math::{Mat, Mathf}},
    core::World,
    entities::{entity_pool::EntityHandle, weather_world::WeatherWorld},
    graphics::{DrawList, draw::Primitive},
    type_::weather::{WeatherKind, render::{self, WeatherDrawLayer, WeatherView}},
};
use std::error::Error;

/// The actual renderer-owned opacity and original Weather definitions remain
/// borrowed while their two sorted Draw.draw callbacks execute.
pub(crate) struct WeatherFrame<'a> {
    pub definitions: &'a mut WeatherWorld,
    pub weather_alpha: &'a f32,
    pub min_scale: f32,
}

// The desktop command consumes four floats. Reproduce the normalized ABGR
// bytes and vertex shader alpha expansion of Arc's SpriteBatch here.
fn weather_vertex_color(mut color: Color) -> Color {
    color.a = Mathf::clamp(color.a);
    let mut tint = Color::rgba8888(color.to_float_bits().to_bits().swap_bytes());
    tint.a *= 255.0 / 254.0;
    tint
}

impl Renderer {
    pub(super) fn draw_weather_layer(
        &mut self,
        world: &World,
        definitions: &mut WeatherWorld,
        reference: &EntityHandle,
        layer: WeatherDrawLayer,
        view: WeatherView,
        weather_alpha: f32,
        transform: &Mat,
    ) -> Result<(), Box<dyn Error>> {
        let state = world.weather_entities.resolve(reference);
        let weather = definitions.definition_mut(state.weather.as_ref().unwrap());
        let mut particles = DrawList::default();
        particles.transform = *transform;
        match layer {
            WeatherDrawLayer::Over => {
                if let WeatherKind::Particle(config) = &mut weather.kind {
                    if config.draw_noise && config.noise.is_none() {
                        config.noise = Some(self.ensure_weather_noise(
                            &format!("sprites/{}.png", config.noise_path),
                        ));
                    }
                }
                let mut noise = Vec::new();
                render::draw_weather_over(weather, state, view, weather_alpha, &mut particles, &mut noise);
                // ParticleWeather submits its repeating noise layers before the
                // particle field, within this one original weather callback.
                for layer in noise {
                    let mut list = DrawList::default();
                    list.transform = *transform;
                    list.color = weather_vertex_color(layer.color);
                    list.z = layer.layer;
                    list.push(Primitive::TextureSprite {
                        texture_path: layer.texture_path, center: layer.center,
                        size: layer.size, uv: layer.uv, rotation: 0.0,
                    });
                    self.command(&list.commands[0])?;
                }
            }
            WeatherDrawLayer::Under => {
                render::draw_weather_under(weather, state, world, view, weather_alpha, &mut particles);
            }
        }
        for command in &mut particles.commands {
            command.color = weather_vertex_color(command.color);
            self.command(command)?;
        }
        Ok(())
    }
}
