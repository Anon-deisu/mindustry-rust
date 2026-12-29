// Source: core/src/mindustry/type/weather/RainWeather.java
use super::{Weather, WeatherKind};
use crate::{
    ContentId,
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
    pub liquid: ContentId,
    pub splashes: Option<Vec<Option<TextureRegion>>>,
    pub color: Color,
}
impl Default for RainWeather {
    fn default() -> Self {
        Self {
            yspeed: 5.0,
            xspeed: 1.5,
            padding: 16.0,
            density: 1200.0,
            stroke: 0.75,
            size_min: 8.0,
            size_max: 40.0,
            splash_time_scale: 22.0,
            liquid: Liquids::WATER,
            splashes: Some(vec![None; 12]),
            color: Color::rgba8888(0x7a95eaff),
        }
    }
}
impl RainWeather {
    pub fn new(id: ContentId, name: impl Into<String>) -> Weather {
        let mut weather = Weather::new(id, name);
        weather.kind = WeatherKind::Rain(Self::default());
        weather
    }
    pub fn load(&mut self, atlas: &dyn RegionSource) -> Result<(), String> {
        // The constructor allocates twelve null entries even headless. A
        // content file may replace the array before load, changing its length.
        let splashes = self.splashes.as_mut().ok_or("RainWeather.splashes is null")?;
        for (i, slot) in splashes.iter_mut().enumerate() {
            *slot = Some(atlas.region(&format!("splash-{i}")));
        }
        Ok(())
    }
}
