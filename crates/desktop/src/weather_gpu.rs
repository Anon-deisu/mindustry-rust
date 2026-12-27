// Source: core/src/mindustry/type/Weather.java (WeatherStateComp.draw)
// Source: core/src/mindustry/core/Renderer.java (sorted deferred Draw callbacks)
//! Native materialization of the two live WeatherState draw layers.
use super::Renderer;
use mindustry::{
    core::World,
    entities::weather_world::WeatherWorld,
    graphics::{DrawList, draw::{Primitive, WorldDrawKind}},
    type_::weather::{WeatherKind, render::{self, WeatherView}},
};

impl Renderer {
    pub(crate) fn resolve_weather_requests(
        &mut self,
        world: &World,
        weather: &WeatherWorld,
        view: WeatherView,
        weather_alpha: f32,
        list: &mut DrawList,
    ) {
        let mut requests = std::mem::take(&mut list.world_requests);
        requests.sort_by_key(|request| request.command_index);
        let mut inserted = 0usize;
        for request in requests {
            let WorldDrawKind::WeatherLayer { state, layer } = request.kind;
            let state = weather.resolve(&state);
            let definition = &weather.definitions[state.weather as usize];
            let noise_size = match &definition.kind {
                WeatherKind::Particle(particle) if particle.draw_noise =>
                    self.weather_texture_size(&format!("sprites/{}.png", particle.noise_path)),
                _ => [1.0, 1.0],
            };
            let mut generated = DrawList::new();
            generated.transform = request.transform;
            generated.color = request.color;
            generated.mix = request.mix;
            generated.blend = request.blend;
            let mut noise = Vec::new();
            render::draw_weather_layer(
                definition, state, world, view, weather_alpha, noise_size, layer,
                &mut generated, &mut noise,
            );
            let mut noise_commands = Vec::with_capacity(noise.len());
            for layer in noise {
                noise_commands.push(mindustry::graphics::draw::DrawCommand {
                    z: layer.layer,
                    color: layer.color,
                    mix: request.mix,
                    blend: request.blend,
                    transform: request.transform,
                    primitive: Primitive::TextureSprite {
                    texture_path: layer.texture_path,
                    center: layer.center,
                    size: layer.size,
                    uv: layer.uv,
                    rotation: 0.0,
                    },
                });
            }
            noise_commands.extend(generated.commands);
            generated.commands = noise_commands;
            let index = request.command_index + inserted;
            inserted += generated.commands.len();
            list.insert_commands(index, generated.commands);
        }
    }
}
