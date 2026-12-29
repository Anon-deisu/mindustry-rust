// Source: core/src/mindustry/type/Weather.java
use crate::{ContentId, arc::math::Rand};
use crate::{
    ctype::{ContentType, UnlockableContent},
    world::blocks::Attributes,
};

pub mod particle_weather;
pub mod rain_weather;
pub mod solar_flare;
pub mod magnetic_storm;
pub mod render;
pub use particle_weather::ParticleWeather;
pub use rain_weather::RainWeather;
pub use solar_flare::SolarFlare;
pub use magnetic_storm::MagneticStorm;

#[derive(Clone, Debug)]
pub enum WeatherKind {
    Base,
    Particle(ParticleWeather),
    Rain(RainWeather),
}

#[derive(Clone, Debug)]
pub struct Weather {
    pub unlockable: UnlockableContent,
    pub duration: f32,
    pub opacity_multiplier: f32,
    pub attrs: Attributes,
    pub sound: String,
    pub sound_vol: f32,
    pub sound_vol_min: f32,
    pub sound_vol_osc_mag: f32,
    pub sound_vol_osc_scl: f32,
    pub hidden: bool,
    pub status: ContentId,
    pub status_duration: f32,
    pub status_air: bool,
    pub status_ground: bool,
    pub kind: WeatherKind,
}
impl Weather {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        Self {
            unlockable: UnlockableContent::new(id, ContentType::Weather, name),
            duration: 10.0 * 60.0 * 60.0,
            opacity_multiplier: 1.0,
            attrs: Attributes::default(),
            sound: "none".into(),
            sound_vol: 0.1,
            sound_vol_min: 0.0,
            sound_vol_osc_mag: 0.0,
            sound_vol_osc_scl: 20.0,
            hidden: false,
            status: crate::content::StatusEffects::NONE,
            status_duration: 60.0 * 2.0,
            status_air: true,
            status_ground: true,
            kind: WeatherKind::Base,
        }
    }
    /// Weather is always hidden as unlockable content; the separate field controls editor lists.
    pub fn is_hidden(&self) -> bool {
        true
    }
    /// Load the atlas fields before applying patches to these live objects.
    /// ParticleWeather also requests a standalone noise texture when enabled.
    pub fn load(
        &mut self,
        atlas: &dyn crate::graphics::draw::RegionSource,
    ) -> Result<Option<String>, String> {
        match &mut self.kind {
            WeatherKind::Particle(particle) => Ok(particle.load(atlas)),
            WeatherKind::Rain(rain) => rain.load(atlas).map(|()| None),
            WeatherKind::Base => Ok(None),
        }
    }
}
impl std::ops::Deref for Weather {
    type Target = UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.unlockable
    }
}
impl std::ops::DerefMut for Weather {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.unlockable
    }
}

/// The Weather.WeatherEntry configuration/state record.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherEntry {
    pub weather: Option<ContentId>,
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
            weather: Some(crate::content::Weathers::RAIN),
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
            weather: Some(weather),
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
