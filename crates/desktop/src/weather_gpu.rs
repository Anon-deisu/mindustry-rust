// Source: core/src/mindustry/type/Weather.java (WeatherStateComp.draw)
// Source: core/src/mindustry/core/Renderer.java (sorted deferred Draw callbacks)
//! Native materialization of the two live WeatherState draw layers.
use super::Renderer;
use mindustry::{
    core::World,
    entities::weather_world::WeatherWorld,
    graphics::{
        DrawList,
        draw::{Primitive, WorldDrawKind},
    },
    type_::weather::{
        WeatherKind,
        render::{self, WeatherView},
    },
};

impl Renderer {
    pub(crate) fn resolve_weather_requests(
        &mut self,
        world: &World,
        weather: &WeatherWorld,
        files: &mindustry::core::FileTree,
        view: WeatherView,
        weather_alpha: f32,
        list: &mut DrawList,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let mut requests = std::mem::take(&mut list.world_requests);
        requests.sort_by_key(|request| request.command_index);
        let mut inserted = 0usize;
        for request in requests {
            let mut generated = DrawList::new();
            generated.z = request.z;
            generated.transform = request.transform;
            generated.color = request.color;
            generated.mix = request.mix;
            generated.blend = request.blend;
            let (state, layer) = match request.kind {
                WorldDrawKind::NoiseEffect(effect) => {
                    // Core.assets.getOrNull: only already loaded standalone textures draw.
                    // NoiseEffect definitions may be created lazily by a mod,
                    // after the startup weather preload pass. Resolve that
                    // asset at the first real draw, matching AssetManager's
                    // getOrNull behavior while keeping absent assets invisible.
                    let size = if let Some(size) =
                        self.environment.loaded_texture_size(&effect.noise_path)
                    {
                        Some(size)
                    } else if files.get(&effect.noise_path).is_file() {
                        self.preload_weather_noise(&effect.noise_path, files)?;
                        self.environment.loaded_texture_size(&effect.noise_path)
                    } else {
                        None
                    };
                    if let Some(size) = size {
                        effect.draw_layers(view, size, &mut generated);
                        let index = request.command_index + inserted;
                        inserted += generated.commands.len();
                        list.insert_commands(index, generated.commands);
                    }
                    continue;
                }
                WorldDrawKind::WeatherLayer { state, layer } => (state, layer),
            };
            let state = weather.resolve(&state);
            // Weather definitions can be patched after startup (editor/mod
            // reload). Resolve a newly selected noise asset at the draw site;
            // an absent optional texture disables only the noise layer while
            // retaining particle/rain geometry.
            let mut definition = weather.definitions[state.weather as usize].clone();
            if let WeatherKind::Particle(particle) = &mut definition.kind {
                if particle.draw_noise {
                    let path = format!("sprites/{}.png", particle.noise_path);
                    if self.environment.loaded_texture_size(&path).is_none()
                        && files.get(&path).is_file()
                    {
                        self.preload_weather_noise(&path, files)?;
                    }
                    if self.environment.loaded_texture_size(&path).is_none() {
                        particle.draw_noise = false;
                    }
                }
            }
            let definition = &definition;
            let noise_size = match &definition.kind {
                WeatherKind::Particle(particle) if particle.draw_noise => {
                    self.weather_texture_size(&format!("sprites/{}.png", particle.noise_path))
                }
                _ => [1.0, 1.0],
            };
            let mut noise = Vec::new();
            render::draw_weather_layer(
                definition,
                state,
                world,
                view,
                weather_alpha,
                noise_size,
                layer,
                &mut generated,
                &mut noise,
            );
            let mut noise_commands = Vec::with_capacity(noise.len());
            for layer in noise {
                noise_commands.push(mindustry::graphics::draw::DrawCommand {
                    z: layer.layer,
                    color: layer.color,
                    mix: request.mix,
                    blend: request.blend,
                    cache_layer: None,
                    underwater: false,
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
        Ok(())
    }
}
