// Source: core/src/mindustry/type/unit/TankUnitType.java
use super::ErekirUnitType;
use crate::{ContentId, type_::UnitType, world::meta::env};
pub struct TankUnitType;
impl TankUnitType {
    pub fn new(id: ContentId, name: impl Into<String>) -> UnitType {
        let mut unit = ErekirUnitType::new(id, name);
        unit.type_class = crate::type_::UnitTypeClass::Tank;
        unit.square_shape = true;
        unit.omni_movement = false;
        unit.rotate_move_first = true;
        unit.rotate_speed = 1.3;
        unit.env_disabled = env::NONE;
        unit.speed = 0.8;
        unit
    }
}
