// Source: core/src/mindustry/type/weather/ParticleWeather.java
use super::{Weather, WeatherKind};
use crate::{
    ContentId,
    arc::{graphics::Color, math::Vec2},
    graphics::draw::{RegionSource, TextureRegion},
};

/// One native standalone asset binding, retained after the first draw.
#[derive(Debug)]
pub struct WeatherNoiseTexture {
    pub path: String,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct ParticleWeather {
    pub particle_region: String,
    pub color: Color,
    pub region: Option<TextureRegion>,
    pub yspeed: f32,
    pub xspeed: f32,
    pub padding: f32,
    pub size_min: f32,
    pub size_max: f32,
    pub density: f32,
    pub min_alpha: f32,
    pub max_alpha: f32,
    pub force: f32,
    pub noise_scale: f32,
    pub base_speed: f32,
    pub sin_scl_min: f32,
    pub sin_scl_max: f32,
    pub sin_mag_min: f32,
    pub sin_mag_max: f32,
    pub noise_color: Color,
    pub draw_noise: bool,
    pub draw_particles: bool,
    pub use_wind_vector: bool,
    pub random_particle_rotation: bool,
    pub noise_layers: i32,
    pub noise_layer_speed_m: f32,
    pub noise_layer_alpha_m: f32,
    pub noise_layer_scl_m: f32,
    pub noise_layer_color_m: f32,
    pub noise_path: String,
    pub noise: Option<std::rc::Rc<WeatherNoiseTexture>>,
}
impl Default for ParticleWeather {
    fn default() -> Self {
        Self {
            particle_region: "circle-shadow".into(),
            color: Color::WHITE,
            region: None,
            yspeed: -2.0,
            xspeed: 0.25,
            padding: 16.0,
            size_min: 2.4,
            size_max: 12.0,
            density: 1200.0,
            min_alpha: 1.0,
            max_alpha: 1.0,
            force: 0.0,
            noise_scale: 2000.0,
            base_speed: 6.1,
            sin_scl_min: 30.0,
            sin_scl_max: 80.0,
            sin_mag_min: 1.0,
            sin_mag_max: 7.0,
            noise_color: Color::WHITE,
            draw_noise: false,
            draw_particles: true,
            use_wind_vector: false,
            random_particle_rotation: false,
            noise_layers: 1,
            noise_layer_speed_m: 1.1,
            noise_layer_alpha_m: 0.8,
            noise_layer_scl_m: 0.99,
            noise_layer_color_m: 1.0,
            noise_path: "noiseAlpha".into(),
            noise: None,
        }
    }
}
impl ParticleWeather {
    pub fn new(id: ContentId, name: impl Into<String>, registry: &crate::content::ContentRegistry) -> Weather {
        let mut weather = Weather::new(id, name, registry);
        weather.kind = WeatherKind::Particle(Self::default());
        weather
    }
    pub fn load(&mut self, atlas: &impl RegionSource) -> Option<String> {
        self.region = Some(atlas.region(&self.particle_region));
        self.draw_noise
            .then(|| format!("sprites/{}.png", self.noise_path))
    }
    pub fn update(
        &self,
        intensity: f32,
        wind_vector: Vec2,
        delta: f32,
        mut impulse_all: impl FnMut(f32, f32),
    ) {
        let speed = self.force * intensity * delta;
        if speed > 0.001 {
            impulse_all(wind_vector.x * speed, wind_vector.y * speed);
        }
    }
    pub fn wind(&self, intensity: f32, wind_vector: Vec2) -> Vec2 {
        if self.use_wind_vector {
            let speed = self.base_speed * intensity;
            Vec2::new(
                wind_vector.x * speed,
                wind_vector.y * speed,
            )
        } else {
            Vec2::new(self.xspeed, self.yspeed)
        }
    }
}
