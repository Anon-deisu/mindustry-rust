// Source: core/src/mindustry/type/Weather.java
// Source: core/src/mindustry/type/weather/ParticleWeather.java
// Source: core/src/mindustry/type/weather/RainWeather.java
// Source: core/src/mindustry/entities/effect/NoiseEffect.java
//! Original weather particle geometry and explicit repeat-texture noise layers.
use super::{ParticleWeather, RainWeather, Weather, WeatherKind};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Rect, Vec2},
    },
    core::World,
    entities::comp::weather_comp::WeatherState,
    graphics::{DrawList, Layer, Primitive, Viewport, draw::TextureRegion},
};

#[derive(Clone, Copy)]
pub struct WeatherView {
    pub camera: Viewport,
    pub screen_width: f32,
    pub screen_height: f32,
    pub min_scale: f32,
    pub time: f32,
}
impl WeatherView {
    fn bounds(self) -> Rect {
        Rect::new(
            self.camera.x - self.camera.width / 2.0,
            self.camera.y - self.camera.height / 2.0,
            self.camera.width,
            self.camera.height,
        )
    }
    fn spawn_bounds(self, padding: f32) -> Rect {
        let mut bounds = Rect::new(
            self.camera.x - self.screen_width / self.min_scale / 2.0,
            self.camera.y - self.screen_height / self.min_scale / 2.0,
            self.screen_width / self.min_scale,
            self.screen_height / self.min_scale,
        );
        bounds.grow(padding);
        bounds
    }
}
#[derive(Clone, Debug)]
pub struct NoiseLayerSpec {
    pub texture_path: String,
    pub center: [f32; 2],
    /// Original drawNoise draws with negative height to account for UV space.
    pub size: [f32; 2],
    pub uv: [f32; 4],
    pub color: Color,
    pub layer: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum WeatherDrawLayer { Over, Under }

/// WeatherStateComp.draw submits two callbacks at the original weather and
/// debris layers. The callbacks retain the entity allocation until consumed.
pub fn defer_weather(
    reference: &crate::entities::entity_pool::EntityHandle,
    weather_alpha: f32,
    draw_weather: bool,
    show_weather: bool,
    draw: &mut DrawList,
) {
    if weather_alpha <= 0.0001 || !draw_weather || !show_weather { return; }
    let old = draw.z;
    draw.z = Layer::WEATHER;
    draw.defer_world(crate::graphics::draw::WorldDrawKind::WeatherLayer {
        state: reference.clone(), layer: WeatherDrawLayer::Over,
    });
    draw.z = Layer::DEBRIS;
    draw.defer_world(crate::graphics::draw::WorldDrawKind::WeatherLayer {
        state: reference.clone(), layer: WeatherDrawLayer::Under,
    });
    draw.z = old;
}

/// WeatherStateComp's two source draw layers. Noise remains a distinct actual
/// repeating-texture request, not a translucent colored screen replacement.
pub fn draw_weather(
    weather: &Weather,
    state: &WeatherState,
    world: &World,
    view: WeatherView,
    weather_alpha: f32,
    draw_weather: bool,
    show_weather: bool,
    noise_texture_size: [f32; 2],
    draw: &mut DrawList,
    noise: &mut Vec<NoiseLayerSpec>,
) {
    if weather_alpha <= 0.0001 || !draw_weather || !show_weather {
        return;
    }
    let alpha = weather_alpha * state.opacity * weather.opacity_multiplier;
    draw.z = Layer::WEATHER;
    draw.color.a = alpha;
    match &weather.kind {
        WeatherKind::Base => {}
        WeatherKind::Particle(particles) => {
            let wind = particles.wind(state.intensity, state.wind_vector);
            if particles.draw_noise {
                let mut speed = 1.0;
                let mut scale = 1.0;
                let mut opacity = 1.0;
                let mut offset = 0.0;
                // ParticleWeather's source computes a multiplied `col` but
                // passes noiseColor unchanged. Keep that observable behavior.
                for _ in 0..particles.noise_layers {
                    noise.push(noise_layer(
                        &format!("sprites/{}.png", particles.noise_path),
                        noise_texture_size,
                        particles.noise_color,
                        particles.noise_scale * scale,
                        state.opacity * opacity * weather.opacity_multiplier,
                        speed
                            * if particles.use_wind_vector {
                                1.0
                            } else {
                                particles.base_speed
                            },
                        state.intensity,
                        wind,
                        offset,
                        view,
                    ));
                    speed *= particles.noise_layer_speed_m;
                    opacity *= particles.noise_layer_alpha_m;
                    scale *= particles.noise_layer_scl_m;
                    offset += 0.29;
                }
            }
            if particles.draw_particles {
                draw_particles(
                    particles,
                    particles
                        .region
                        .as_ref()
                        .expect("Weather.load runs before drawing"),
                    state,
                    wind,
                    view,
                    draw,
                );
            }
        }
        WeatherKind::Rain(rain) => draw_rain(rain, state.intensity, view, draw),
    }
    draw.reset();
    draw.z = Layer::DEBRIS;
    draw.color.a = alpha;
    if let WeatherKind::Rain(rain) = &weather.kind {
        draw_splashes(rain, state, world, view, draw);
    }
    draw.reset();
}

pub fn draw_weather_layer(
    weather: &Weather,
    state: &WeatherState,
    world: &World,
    view: WeatherView,
    weather_alpha: f32,
    noise_texture_size: [f32; 2],
    layer: WeatherDrawLayer,
    draw: &mut DrawList,
    noise: &mut Vec<NoiseLayerSpec>,
) {
    if weather_alpha <= 0.0001 { return; }
    let alpha = weather_alpha * state.opacity * weather.opacity_multiplier;
    match layer {
        WeatherDrawLayer::Over => {
            draw.z = Layer::WEATHER;
            draw.color.a = alpha;
            match &weather.kind {
                WeatherKind::Base => {}
                WeatherKind::Particle(particles) => {
                    let wind = particles.wind(state.intensity, state.wind_vector);
                    if particles.draw_noise {
                        let mut speed = 1.0; let mut scale = 1.0; let mut opacity = 1.0; let mut offset = 0.0;
                        for _ in 0..particles.noise_layers {
                            noise.push(noise_layer(&format!("sprites/{}.png", particles.noise_path), noise_texture_size, particles.noise_color,
                                particles.noise_scale * scale, state.opacity * opacity * weather.opacity_multiplier,
                                speed * if particles.use_wind_vector { 1.0 } else { particles.base_speed }, state.intensity, wind, offset, view));
                            speed *= particles.noise_layer_speed_m; opacity *= particles.noise_layer_alpha_m; scale *= particles.noise_layer_scl_m; offset += 0.29;
                        }
                    }
                    if particles.draw_particles {
                        draw_particles(particles, particles.region.as_ref().expect("Weather.load runs before drawing"), state, wind, view, draw);
                    }
                }
                WeatherKind::Rain(rain) => draw_rain(rain, state.intensity, view, draw),
            }
        }
        WeatherDrawLayer::Under => {
            draw.z = Layer::DEBRIS;
            draw.color.a = alpha;
            if let WeatherKind::Rain(rain) = &weather.kind { draw_splashes(rain, state, world, view, draw); }
        }
    }
    draw.reset();
}


pub fn draw_particles(
    config: &ParticleWeather,
    region: &TextureRegion,
    state: &WeatherState,
    wind: Vec2,
    view: WeatherView,
    draw: &mut DrawList,
) {
    draw_particle_field(
        region,
        config.color,
        config.size_min,
        config.size_max,
        config.density,
        state.intensity,
        state.opacity,
        wind,
        config.min_alpha,
        config.max_alpha,
        config.sin_scl_min,
        config.sin_scl_max,
        config.sin_mag_min,
        config.sin_mag_max,
        config.random_particle_rotation,
        view,
        draw,
    );
}

/// The static `Weather.drawParticles` entry point. Environment renderers pass
/// their original scalar arguments without creating a WeatherState entity.
pub fn draw_particle_field(
    region: &TextureRegion,
    color: Color,
    size_min: f32,
    size_max: f32,
    density: f32,
    intensity: f32,
    opacity: f32,
    wind: Vec2,
    min_alpha: f32,
    max_alpha: f32,
    sin_scl_min: f32,
    sin_scl_max: f32,
    sin_mag_min: f32,
    sin_mag_max: f32,
    random_particle_rotation: bool,
    view: WeatherView,
    draw: &mut DrawList,
) {
    let mut rand = Rand::new(0);
    let bounds = view.spawn_bounds(size_max * 1.5);
    let camera = view.bounds();
    let total = (bounds.width * bounds.height / density * intensity) as i32;
    draw.color = Color {
        a: opacity,
        ..color
    };
    for _ in 0..total {
        let scale = rand.random(0.5, 1.0);
        let scale2 = rand.random(0.5, 1.0);
        let size = rand.random(size_min, size_max);
        let mut x = rand.random(0.0, 80000.0) + view.time * wind.x * scale2;
        let y = rand.random(0.0, 80000.0) + view.time * wind.y * scale;
        let alpha = rand.random(min_alpha, max_alpha);
        let rotation = if random_particle_rotation {
            rand.random(0.0, 360.0)
        } else {
            0.0
        };
        x += Mathf::sin_scaled(
            y,
            rand.random(sin_scl_min, sin_scl_max),
            rand.random(sin_mag_min, sin_mag_max),
        );
        let [x, y] = wrap(x, y, bounds);
        if centered(x, y, size).overlaps(camera) {
            draw.color.a = alpha * opacity;
            // The explicit-size Draw.rect overload does not apply Draw.xscl
            // or Draw.yscl, unlike an intrinsic-region-size draw.
            draw.push(Primitive::Sprite {
                region: region.name.clone(),
                center: [x, y],
                size: [size, size],
                origin: [size / 2.0, size / 2.0],
                rotation,
            });
        }
    }
    draw.reset();
}

pub fn draw_rain(config: &RainWeather, intensity: f32, view: WeatherView, draw: &mut DrawList) {
    let mut rand = Rand::new(0);
    let bounds = view.spawn_bounds(config.size_max * 0.9);
    let camera = view.bounds();
    let total = (bounds.width * bounds.height / config.density * intensity) as i32;
    draw.stroke = config.stroke;
    // Weather.drawRain reads Draw.getColorAlpha(), which extracts the packed
    // batch alpha rather than the unquantized float stored by DrawList.
    // Preserve the 8-bit conversion before multiplying each drop's tint.
    let packed = Color {
        a: Mathf::clamp(draw.color.a),
        ..draw.color
    }
    .to_float_bits();
    let alpha = (Color::float_to_int_color(packed) >> 24) as f32 / 255.0;
    draw.color = config.color;
    for _ in 0..total {
        let scale = rand.random(0.5, 1.0);
        let scale2 = rand.random(0.5, 1.0);
        let size = rand.random(config.size_min, config.size_max);
        let x = rand.random(0.0, 80000.0) + view.time * config.xspeed * scale2;
        let y = rand.random(0.0, 80000.0) - view.time * config.yspeed * scale;
        let tint = rand.random_max(1.0) * alpha;
        let [x, y] = wrap(x, y, bounds);
        if centered(x, y, size).overlaps(camera) {
            draw.color.a = tint;
            line_angle(
                draw,
                x,
                y,
                Mathf::angle(config.xspeed * scale2, -config.yspeed * scale),
                size / 2.0,
            );
        }
    }
}
pub fn draw_splashes(
    config: &RainWeather,
    state: &WeatherState,
    world: &World,
    view: WeatherView,
    draw: &mut DrawList,
) {
    let bounds = view.spawn_bounds(config.size_max);
    let camera = view.bounds();
    let total = (bounds.width * bounds.height / config.density * state.intensity) as i32 / 2;
    draw.stroke = config.stroke;
    let mut rand = Rand::new(0);
    let t = view.time / config.splash_time_scale;
    for _ in 0..total {
        let offset = rand.random(0.0, 1.0);
        let time = t + offset;
        let position = time as i32;
        let life = time % 1.0;
        let x = rand.random(0.0, 80000.0) + position.wrapping_mul(953) as f32;
        let y = rand.random(0.0, 80000.0) - position.wrapping_mul(453) as f32;
        let [x, y] = wrap(x, y, bounds);
        if centered(x, y, life * 4.0).overlaps(camera) {
            if let Some(tile) = world.tile_world(x, y) {
                let floor = world.floor(&tile.floor).unwrap();
                let base = world.resolve_block(&tile.floor);
                if floor.liquid_drop == Some(config.liquid) {
                    draw.color = base.map_color;
                    draw.color.mul(1.5);
                    draw.color.a = state.opacity;
                    let splashes = config.splashes.as_ref().unwrap();
                    let region = splashes[(life * (splashes.len() - 1) as f32) as usize]
                        .as_ref()
                        .expect("RainWeather.load runs before drawing");
                    draw.sprite(
                        &region.name,
                        x,
                        y,
                        region.width * region.scale,
                        region.height * region.scale,
                        0.0,
                    );
                } else if floor.liquid_drop.is_none() && !base.solid {
                    draw.color = config.color;
                    draw.color.a = Mathf::slope(life) * state.opacity;
                    for sign in [-1.0, 1.0] {
                        let angle = 90.0 + sign * 45.0;
                        let distance = 1.0 + 5.0 * life;
                        line_angle(
                            draw,
                            x + Mathf::cos_deg(angle) * distance,
                            y + Mathf::sin_deg(angle) * distance,
                            angle,
                            3.0 * (1.0 - life),
                        );
                    }
                }
            }
        }
    }
}
pub fn noise_layer(
    texture_path: &str,
    texture_size: [f32; 2],
    color: Color,
    noise_scale: f32,
    opacity: f32,
    base_speed: f32,
    intensity: f32,
    wind: Vec2,
    offset: f32,
    view: WeatherView,
) -> NoiseLayerSpec {
    let speed = base_speed * intensity;
    let wind = Vec2::new(wind.x * speed, wind.y * speed);
    let scale = 1.0 / noise_scale;
    let scroll = view.time * scale + offset;
    let bounds = view.bounds();
    let mut u = bounds.x * scale;
    let mut v = bounds.y * scale;
    let mut u2 = (bounds.x + bounds.width) * scale;
    let mut v2 = (bounds.y + bounds.height) * scale;
    // TextureRegion.set(float, float, float, float), including its original
    // pixel-center adjustment for a region rounding to exactly one texel.
    let width = ((u2 - u).abs() * texture_size[0]).round() as i32;
    let height = ((v2 - v).abs() * texture_size[1]).round() as i32;
    if width == 1 && height == 1 {
        let adjust_x = 0.25 / texture_size[0];
        u += adjust_x;
        u2 -= adjust_x;
        let adjust_y = 0.25 / texture_size[1];
        v += adjust_y;
        v2 -= adjust_y;
    }
    let amount_x = -wind.x * scroll;
    let amount_y = -wind.y * scroll;
    // Preserve TextureRegion.scroll's pixel multiplication/division order.
    if amount_x != 0.0 {
        let width = (u2 - u) * texture_size[0];
        u = (u + amount_x) % 1.0;
        u2 = u + width / texture_size[0];
    }
    if amount_y != 0.0 {
        let height = (v2 - v) * texture_size[1];
        v = (v + amount_y) % 1.0;
        v2 = v + height / texture_size[1];
    }
    NoiseLayerSpec {
        texture_path: texture_path.into(),
        center: [view.camera.x, view.camera.y],
        size: [view.camera.width, -view.camera.height],
        uv: [u, v, u2, v2],
        color: Color {
            a: opacity,
            ..color
        },
        layer: Layer::WEATHER,
    }
}
fn wrap(x: f32, y: f32, bounds: Rect) -> [f32; 2] {
    [
        Mathf::modulo(x - bounds.x, bounds.width) + bounds.x,
        Mathf::modulo(y - bounds.y, bounds.height) + bounds.y,
    ]
}
fn centered(x: f32, y: f32, size: f32) -> Rect {
    Rect::new(x - size / 2.0, y - size / 2.0, size, size)
}
fn line_angle(draw: &mut DrawList, x: f32, y: f32, angle: f32, length: f32) {
    draw.line(
        [x, y],
        [
            x + Mathf::cos_deg(angle) * length,
            y + Mathf::sin_deg(angle) * length,
        ],
    );
}
