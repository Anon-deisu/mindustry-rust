// Source: core/src/mindustry/type/weather/RainWeather.java
use super::{Weather, WeatherKind};
use crate::{
    ContentId,
    ctype::ContentRef,
    arc::graphics::Color,
    content::Liquids,
    graphics::draw::{RegionSource, TextureRegion},
};

#[derive(Clone, Debug)]
pub struct RainWeather {
    pub yspeed: f32,
    pub xspeed: f32,
    pub padding: f32,
    pub density: f32,
    pub stroke: f32,
    pub size_min: f32,
    pub size_max: f32,
    pub splash_time_scale: f32,
    pub liquid: ContentRef,
    pub splashes: Vec<TextureRegion>,
    pub color: Color,
}
impl RainWeather {
    pub fn with_liquid(liquid: ContentRef) -> Self {
        Self {
            yspeed: 5.0,
            xspeed: 1.5,
            padding: 16.0,
            density: 1200.0,
            stroke: 0.75,
            size_min: 8.0,
            size_max: 40.0,
            splash_time_scale: 22.0,
            liquid,
            splashes: Vec::new(),
            color: Color::rgba8888(0x7a95eaff),
        }
    }
}
impl RainWeather {
    pub fn new(id: ContentId, name: impl Into<String>, registry: &crate::content::ContentRegistry) -> Weather {
        let mut weather = Weather::new(id, name, registry);
        weather.kind = WeatherKind::Rain(Self::with_liquid(registry.liquid_builtin_reference(Liquids::WATER)));
        weather
    }
    pub fn load(&mut self, atlas: &impl RegionSource) {
        self.splashes = (0..12)
            .map(|i| atlas.region(&format!("splash-{i}")))
            .collect();
    }
}
