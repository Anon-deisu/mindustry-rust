// Source: core/src/mindustry/ai/types/NoAI.java
use crate::{EntityId, entities::units::unit_controller::UnitController};

/// The explicit source controller for units that must not run AI behavior.
#[derive(Clone, Debug, Default)]
pub struct NoAI {
    pub unit_id: Option<EntityId>,
}
impl NoAI {
    pub fn new(unit: EntityId) -> Self {
        Self {
            unit_id: Some(unit),
        }
    }
    pub fn update_unit(&mut self) {}
}
impl UnitController for NoAI {
    fn unit(&self) -> Option<EntityId> {
        self.unit_id
    }
    fn set_unit(&mut self, unit: EntityId) {
        self.unit_id = Some(unit);
    }
}
