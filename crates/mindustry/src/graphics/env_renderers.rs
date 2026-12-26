// Source: core/src/mindustry/graphics/EnvRenderers.java
// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/entities/effect/NoiseEffect.java
//! Environment-flag renderers, submitted at the original world draw layers.
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Vec2},
    },
    graphics::{BlendMode, DrawList, Layer, Primitive, TextureRegion},
    type_::weather::render::{WeatherView, draw_particle_field, noise_layer},
    world::meta::env,
};

/// Actual frame values and loaded texture metadata passed to an environment
/// callback. The world itself is not copied or replaced by a render snapshot.
pub struct EnvRenderContext<'a> {
    pub fog: bool,
    pub world_size: [f32; 2],
    pub view: WeatherView,
    pub rays: &'a TextureRegion,
    pub distort: &'a TextureRegion,
    pub particle: &'a TextureRegion,
}

pub type EnvironmentDraw = Box<dyn for<'a> FnMut(&EnvRenderContext<'a>, &mut DrawList)>;

/// `Renderer.EnvRenderer`: registration order is retained, including entries
/// whose masks are equal and masks containing more than one environment bit.
pub struct EnvRenderer {
    pub env: i32,
    pub renderer: EnvironmentDraw,
}

pub struct EnvRenderers {
    pub renderers: Vec<EnvRenderer>,
}

impl Default for EnvRenderers {
    fn default() -> Self {
        let mut result = Self {
            renderers: Vec::new(),
        };
        result.add_renderer(env::UNDERWATER, |context, draw| {
            Self::underwater(
                context.world_size,
                context.view,
                context.rays,
                context.particle,
                draw,
            );
        });
        result.add_renderer(env::SCORCHING, |context, draw| {
            Self::scorching(context.fog, context.view, context.distort, draw);
        });
        result
    }
}

impl EnvRenderers {
    /// `Renderer.addEnvRenderer` appends rather than replacing an equal mask.
    pub fn add_renderer(
        &mut self,
        mask: i32,
        renderer: impl for<'a> FnMut(&EnvRenderContext<'a>, &mut DrawList) + 'static,
    ) {
        self.renderers.push(EnvRenderer {
            env: mask,
            renderer: Box::new(renderer),
        });
    }

    /// Draw all matching callbacks in their actual registration order.
    /// Texture dimensions are the loaded assets' pixel sizes, not atlas scale.
    pub fn draw(
        &mut self,
        environment: i32,
        fog: bool,
        world_size: [f32; 2],
        view: WeatherView,
        rays: &TextureRegion,
        distort: &TextureRegion,
        particle: &TextureRegion,
        draw: &mut DrawList,
    ) {
        let context = EnvRenderContext {
            fog,
            world_size,
            view,
            rays,
            distort,
            particle,
        };
        for entry in &mut self.renderers {
            if environment & entry.env == entry.env {
                (entry.renderer)(&context, draw);
            }
        }
    }

    fn underwater(
        world_size: [f32; 2],
        view: WeatherView,
        rays: &TextureRegion,
        particle: &TextureRegion,
        draw: &mut DrawList,
    ) {
        let camera = view.camera;
        // Draw.draw(z, Runnable) queues the water pass; its reset is not
        // visible while the following ray requests are being registered.
        let water_registration_state = (draw.color, draw.mix, draw.stroke, draw.scale);
        draw.z = Layer::LIGHT + 1.0;
        draw.color = Color {
            a: 0.4,
            ..Color::rgba8888(0x353982ff)
        };
        draw.rect(
            camera.x - camera.width / 2.0,
            camera.y - camera.height / 2.0,
            camera.width,
            camera.height,
        );
        draw.reset();
        draw.blend = BlendMode::Additive;
        draw.push(Primitive::Caustics {
            camera: [camera.x, camera.y, camera.width, camera.height],
            time: view.time,
        });
        draw.blend = BlendMode::Normal;
        (draw.color, draw.mix, draw.stroke, draw.scale) = water_registration_state;

        draw.z = Layer::LIGHT + 2.0;
        draw.blend = BlendMode::Additive;
        let mut rand = Rand::new(0);
        let t = view.time / 2000.0;
        for _ in 0..50 {
            let offset = rand.random(0.0, 1.0);
            let time = t + offset;
            let position = time as i32;
            let life = time % 1.0;
            let mut opacity = rand.random(0.2, 0.7) * Mathf::slope(life) * 0.7;
            let x =
                (rand.random(0.0, world_size[0]) + ((position % 100) * 753) as f32) % world_size[0];
            let y =
                (rand.random(0.0, world_size[1]) + ((position % 120) * 453) as f32) % world_size[1];
            let rotation = rand.range(7.0);
            let size_scale = 1.0 + rand.range(0.3);
            let top_distance = (camera.y + camera.height / 2.0)
                - (y + rays.height / 2.0 + rays.height * 1.9 * size_scale / 2.0);
            let inverse_distance = top_distance / 1000.0;
            opacity = Mathf::min(opacity, -inverse_distance);
            if opacity > 0.01 {
                draw.color.a = opacity;
                draw.push(Primitive::TextureSprite {
                    texture_path: rays.name.clone(),
                    center: [x, y + rays.height / 2.0],
                    size: [
                        rays.width * 2.0 * size_scale,
                        rays.height * 2.0 * size_scale,
                    ],
                    uv: [0.0, 0.0, 1.0, 1.0],
                    rotation,
                });
                draw.color = Color::WHITE;
            }
        }

        // SpriteBatch.draw(Runnable) captures the additive mode at registration
        // and restores it before the Layer.weather callback executes.
        let particle_registration_state = (draw.color, draw.mix, draw.stroke, draw.scale);
        draw.blend = BlendMode::Additive;
        draw.z = Layer::WEATHER;
        draw_particle_field(
            particle,
            Color::rgba8888(0xa7c1faff),
            1.4,
            4.0,
            10000.0,
            1.0,
            1.0,
            Vec2::new(Mathf::cos_deg(45.0) * 0.03, Mathf::sin_deg(45.0) * 0.03),
            0.5,
            1.0,
            30.0,
            80.0,
            1.0,
            7.0,
            false,
            view,
            draw,
        );
        // Expanding the deferred particle callback must not expose its reset
        // to the next registered environment renderer.
        (draw.color, draw.mix, draw.stroke, draw.scale) = particle_registration_state;
        draw.blend = BlendMode::Normal;
    }

    fn scorching(fog: bool, view: WeatherView, distort: &TextureRegion, draw: &mut DrawList) {
        draw.z = if fog {
            Layer::FOG_OF_WAR + 1.0
        } else {
            Layer::WEATHER - 1.0
        };
        let mut speed = 1.0;
        let mut scale = 1.0;
        let mut alpha = 1.0;
        let mut offset = 0.0;
        let mut color = Color::SCARLET;
        for _ in 0..4 {
            let layer = noise_layer(
                &distort.name,
                [distort.width, distort.height],
                color,
                1000.0 * scale,
                alpha * 0.24,
                speed * 0.4,
                1.0,
                Vec2::new(1.0, 0.0),
                offset,
                view,
            );
            draw.color = layer.color;
            draw.push(Primitive::TextureSprite {
                texture_path: layer.texture_path,
                center: layer.center,
                size: layer.size,
                uv: layer.uv,
                rotation: 0.0,
            });
            speed *= -1.3;
            alpha *= 0.7;
            scale *= 0.8;
            offset += 0.29;
            color.mul(0.9);
        }
        draw.reset();
    }
}
