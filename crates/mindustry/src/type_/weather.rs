// Source: core/src/mindustry/type/Weather.java
use crate::{ContentId, arc::math::Rand};

/// The Weather.WeatherEntry configuration/state record.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherEntry {
    pub weather: ContentId,
    pub min_frequency: f32,
    pub max_frequency: f32,
    pub min_duration: f32,
    pub max_duration: f32,
    pub cooldown: f32,
    pub intensity: f32,
    pub always: bool,
}
impl Default for WeatherEntry {
    fn default() -> Self {
        Self {
            weather: 1,
            min_frequency: 0.0,
            max_frequency: 0.0,
            min_duration: 0.0,
            max_duration: 0.0,
            cooldown: 0.0,
            intensity: 1.0,
            always: false,
        }
    }
}
impl WeatherEntry {
    pub fn new(
        weather: ContentId,
        min_frequency: f32,
        max_frequency: f32,
        min_duration: f32,
        max_duration: f32,
        random: &mut Rand,
    ) -> Self {
        Self {
            weather,
            min_frequency,
            max_frequency,
            min_duration,
            max_duration,
            cooldown: min_frequency + random.next_float() * (max_frequency - min_frequency),
            intensity: 1.0,
            always: false,
        }
    }
    pub fn for_duration(weather: ContentId, duration: f32, random: &mut Rand) -> Self {
        Self::new(
            weather,
            duration * 2.0,
            duration * 6.0,
            duration / 2.0,
            duration * 1.5,
            random,
        )
    }
}
