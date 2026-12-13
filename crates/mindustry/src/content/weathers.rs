// Source: core/src/mindustry/content/Weathers.java
use super::{ContentRegistry, DuplicateContentName, StatusEffects};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::ContentType,
    type_::weather::{ParticleWeather, RainWeather, Weather, WeatherKind},
    world::meta::Attribute,
};

#[derive(Clone, Debug)]
pub struct Weathers {
    pub all: Vec<Weather>,
}
impl Weathers {
    pub const SNOW: ContentId = 0;
    pub const RAIN: ContentId = 1;
    pub const SANDSTORM: ContentId = 2;
    pub const SPORESTORM: ContentId = 3;
    pub const FOG: ContentId = 4;
    pub const SUSPEND_PARTICLES: ContentId = 5;
    pub fn load(registry: &mut ContentRegistry) -> Result<Self, DuplicateContentName> {
        let mut snow = ParticleWeather::new(
            registry.register(ContentType::Weather, "snowing")?,
            "snowing",
            registry,
        );
        if let WeatherKind::Particle(p) = &mut snow.kind {
            p.particle_region = "particle".into();
            p.size_max = 13.0;
            p.size_min = 2.6;
            p.density = 1200.0;
        }
        snow.attrs.set(Attribute::LIGHT, -0.15);
        snow.sound = "windHowl".into();
        snow.sound_vol = 0.0;
        snow.sound_vol_osc_mag = 1.5;
        snow.sound_vol_osc_scl = 1100.0;
        snow.sound_vol_min = 0.02;
        let mut rain = RainWeather::new(registry.register(ContentType::Weather, "rain")?, "rain", registry);
        rain.attrs.set(Attribute::LIGHT, -0.2);
        rain.attrs.set(Attribute::WATER, 0.2);
        rain.status = Some(registry.status_builtin_reference(StatusEffects::WET));
        rain.sound = "rain".into();
        rain.sound_vol = 0.25;
        let mut sandstorm = ParticleWeather::new(
            registry.register(ContentType::Weather, "sandstorm")?,
            "sandstorm",
            registry,
        );
        if let WeatherKind::Particle(p) = &mut sandstorm.kind {
            p.color = Color::rgba8888(0xf7cba4ff);
            p.noise_color = p.color;
            p.particle_region = "particle".into();
            p.draw_noise = true;
            p.use_wind_vector = true;
            p.size_max = 140.0;
            p.size_min = 70.0;
            p.min_alpha = 0.0;
            p.max_alpha = 0.2;
            p.density = 1500.0;
            p.base_speed = 5.4;
            p.force = 0.1;
        }
        sandstorm.attrs.set(Attribute::LIGHT, -0.1);
        sandstorm.attrs.set(Attribute::WATER, -0.1);
        sandstorm.opacity_multiplier = 0.35;
        sandstorm.sound = "wind".into();
        sandstorm.sound_vol = 0.8;
        sandstorm.duration = 7.0 * 60.0 * 60.0;
        let mut sporestorm = ParticleWeather::new(
            registry.register(ContentType::Weather, "sporestorm")?,
            "sporestorm",
            registry,
        );
        if let WeatherKind::Particle(p) = &mut sporestorm.kind {
            p.color = Color::rgba8888(0x7457ceff);
            p.noise_color = p.color;
            p.particle_region = "circle-small".into();
            p.draw_noise = true;
            p.use_wind_vector = true;
            p.size_max = 5.0;
            p.size_min = 2.5;
            p.min_alpha = 0.1;
            p.max_alpha = 0.8;
            p.density = 2000.0;
            p.base_speed = 4.3;
            p.force = 0.1;
        }
        sporestorm.status_ground = false;
        sporestorm.attrs.set(Attribute::SPORES, 1.0);
        sporestorm.attrs.set(Attribute::LIGHT, -0.15);
        sporestorm.status = Some(registry.status_builtin_reference(StatusEffects::SPORE_SLOWED));
        sporestorm.opacity_multiplier = 0.5;
        sporestorm.sound = "wind".into();
        sporestorm.sound_vol = 0.7;
        sporestorm.duration = 7.0 * 60.0 * 60.0;
        let mut fog = ParticleWeather::new(registry.register(ContentType::Weather, "fog")?, "fog", registry);
        fog.duration = 15.0 * 60.0 * 60.0;
        if let WeatherKind::Particle(p) = &mut fog.kind {
            p.noise_layers = 3;
            p.noise_layer_scl_m = 0.6;
            p.noise_layer_alpha_m = 0.7;
            p.noise_layer_speed_m = 2.0;
            p.base_speed = 0.05;
            p.color = Color::rgb(0.4, 0.4, 0.4);
            p.noise_color = p.color;
            p.noise_scale = 1100.0;
            p.noise_path = "fog".into();
            p.draw_particles = false;
            p.draw_noise = true;
            p.use_wind_vector = false;
            p.xspeed = 1.0;
            p.yspeed = 0.01;
        }
        fog.attrs.set(Attribute::LIGHT, -0.3);
        fog.attrs.set(Attribute::WATER, 0.05);
        fog.opacity_multiplier = 0.47;
        let mut suspend = ParticleWeather::new(
            registry.register(ContentType::Weather, "suspend-particles")?,
            "suspend-particles",
            registry,
        );
        if let WeatherKind::Particle(p) = &mut suspend.kind {
            p.color = Color::rgba8888(0xa7c1faff);
            p.noise_color = p.color;
            p.particle_region = "particle".into();
            p.use_wind_vector = true;
            p.size_max = 4.0;
            p.size_min = 1.4;
            p.min_alpha = 0.5;
            p.max_alpha = 1.0;
            p.density = 10000.0;
            p.base_speed = 0.03;
        }
        suspend.status_ground = false;
        suspend.hidden = true;
        let all = vec![snow, rain, sandstorm, sporestorm, fog, suspend];
        for weather in &all {
            registry.bind_weather(weather.reference());
        }
        Ok(Self { all })
    }
}
