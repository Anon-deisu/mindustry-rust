// Source: core/src/mindustry/type/unit/MissileUnitType.java
use crate::{
    ContentId,
    graphics::pal::Pal,
    type_::{ControllerFactory, ControllerSelection, UnitEntityKind, UnitType},
    world::meta::env,
};
pub struct MissileUnitType;
impl MissileUnitType {
    pub fn new(id: ContentId, name: impl Into<String>) -> UnitType {
        let mut unit = UnitType::new(id, name);
        unit.type_class = crate::type_::UnitTypeClass::Missile;
        unit.player_controllable = false;
        unit.create_wreck = false;
        unit.create_scorch = false;
        unit.logic_controllable = false;
        unit.is_enemy = false;
        unit.use_unit_cap = false;
        unit.draw_cell = false;
        unit.allowed_in_payloads = false;
        unit.controller = ControllerSelection::Always(ControllerFactory::Missile);
        unit.flying = true;
        unit.constructor = UnitEntityKind::TimedKill;
        unit.env_enabled = env::ANY;
        unit.env_disabled = env::NONE;
        unit.physics = false;
        unit.bounded = false;
        unit.trail_length = 7;
        unit.hidden = true;
        unit.hoverable = false;
        unit.speed = 4.0;
        unit.lifetime = 60.0 * 1.7;
        unit.rotate_speed = 2.5;
        unit.range = 6.0;
        unit.target_priority = -1.0;
        unit.outline_color = Pal::DARK_OUTLINE;
        unit.fog_radius = 2.0;
        unit.loop_sound = "loopMissileTrail".into();
        unit.loop_sound_volume = 0.05;
        unit.draw_minimap = false;
        unit
    }
}
