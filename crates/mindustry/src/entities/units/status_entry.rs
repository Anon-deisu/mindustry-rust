// Source: core/src/mindustry/entities/units/StatusEntry.java
use crate::ContentId;
#[derive(Clone, Debug)]
pub struct StatusEntry {
    pub effect: ContentId,
    pub time: f32,
    pub damage_time: f32,
    pub damage_multiplier: f32,
    pub health_multiplier: f32,
    pub speed_multiplier: f32,
    pub reload_multiplier: f32,
    pub build_speed_multiplier: f32,
    pub drag_multiplier: f32,
    pub armor_override: f32,
}
impl Default for StatusEntry {
    fn default() -> Self {
        Self {
            effect: 0,
            time: 0.0,
            damage_time: 0.0,
            damage_multiplier: 1.0,
            health_multiplier: 1.0,
            speed_multiplier: 1.0,
            reload_multiplier: 1.0,
            build_speed_multiplier: 1.0,
            drag_multiplier: 1.0,
            armor_override: -1.0,
        }
    }
}
impl StatusEntry {
    pub fn set(&mut self, effect: ContentId, time: f32) -> &mut Self {
        self.effect = effect;
        self.time = time;
        self
    }
}
