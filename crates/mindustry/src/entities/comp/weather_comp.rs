// Source: core/src/mindustry/type/Weather.java (WeatherStateComp)
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java (pooled reset)
use crate::{
    ContentId, EntityId,
    arc::math::{Mathf, Rand, Vec2},
};

#[derive(Clone, Debug)]
pub struct WeatherState {
    pub id: EntityId,
    pub identity: crate::entities::entity_pool::EntityHandle,
    pub x: f32,
    pub y: f32,
    pub last_updated: i64,
    pub update_spacing: i64,
    pub x_last: f32,
    pub x_target: f32,
    pub y_last: f32,
    pub y_target: f32,
    pub weather: ContentId,
    /// A discarded, still referenced state keeps its Weather across loader rollback.
    pub(crate) retired_definition: Option<crate::ctype::ContentRef>,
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
            identity: crate::entities::entity_pool::EntityHandle::new(id),
            x: 0.0,
            y: 0.0,
            last_updated: 0,
            update_spacing: 0,
            x_last: 0.0,
            x_target: 0.0,
            y_last: 0.0,
            y_target: 0.0,
            weather: -1,
            retired_definition: None,
            intensity: 1.0,
            opacity: 0.0,
            life: 0.0,
            effect_timer: 0.0,
            wind_vector,
            added: false,
        }
    }
    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.identity.set_id(id);
    }
    pub fn reset(&mut self) {
        self.set_id(super::super::entity_group::next_id());
        self.x = 0.0;
        self.y = 0.0;
        self.last_updated = 0;
        self.update_spacing = 0;
        // EntityProcess adds interpolation fields after allFieldSpecs, so its
        // generated reset does not include the four last/target values.
        self.weather = -1;
        self.retired_definition = None;
        self.intensity = 1.0;
        self.opacity = 0.0;
        self.life = 0.0;
        self.effect_timer = 0.0;
        self.added = false;
        // EntityProcess leaves initialized reference fields (windVector) intact.
    }
    pub fn update_lifetime(&mut self, delta: f32) {
        if self.life < Self::FADE_TIME {
            self.opacity = Mathf::min(self.life / Self::FADE_TIME, self.opacity);
        } else {
            self.opacity = Mathf::lerp_delta(self.opacity, 1.0, 0.004, delta);
        }
        self.life -= delta;
    }
}
