// Source: core/src/mindustry/type/Weather.java (WeatherStateComp)
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java (pooled reset)
use crate::{
    arc::math::{Mathf, Rand, Vec2},
    ContentId, EntityId,
};

#[derive(Clone, Debug)]
pub struct WeatherState {
    pub id: EntityId,
    pub weather: ContentId,
    pub intensity: f32,
    pub opacity: f32,
    pub life: f32,
    pub effect_timer: f32,
    pub wind_vector: Vec2,
    pub added: bool,
}
impl WeatherState {
    pub const FADE_TIME: f32 = 60.0 * 4.0;
    pub fn new(random: &mut Rand) -> Self {
        let id = super::super::entity_group::next_id();
        let mut wind_vector = Vec2::ZERO;
        wind_vector.set_to_random_direction(random);
        Self {
            id,
            weather: -1,
            intensity: 1.0,
            opacity: 0.0,
            life: 0.0,
            effect_timer: 0.0,
            wind_vector,
            added: false,
        }
    }
    pub fn reset(&mut self) {
        self.id = super::super::entity_group::next_id();
        self.weather = -1;
        self.intensity = 1.0;
        self.opacity = 0.0;
        self.life = 0.0;
        self.effect_timer = 0.0;
        self.added = false;
        // EntityProcess leaves initialized reference fields (windVector) intact.
    }
    pub fn update_lifetime(&mut self, delta: f32) {
        if self.life < Self::FADE_TIME {
            let value = self.life / Self::FADE_TIME;
            self.opacity = if value.is_nan() || self.opacity.is_nan() {
                f32::NAN
            } else {
                value.min(self.opacity)
            };
        } else {
            self.opacity = Mathf::lerp_delta(self.opacity, 1.0, 0.004, delta);
        }
        self.life -= delta;
    }
}
