// Source: core/src/mindustry/type/unit/ErekirUnitType.java
use crate::{ContentId, graphics::pal::Pal, type_::UnitType, world::meta::env};
pub struct ErekirUnitType;
impl ErekirUnitType {
    pub fn new(id: ContentId, name: impl Into<String>) -> UnitType {
        let mut unit = UnitType::new(id, name);
        unit.type_class = crate::type_::UnitTypeClass::Erekir;
        unit.outline_color = Pal::DARK_OUTLINE;
        unit.env_disabled = env::SPACE;
        unit.research_cost_multiplier = 10.0;
        unit
    }
}
