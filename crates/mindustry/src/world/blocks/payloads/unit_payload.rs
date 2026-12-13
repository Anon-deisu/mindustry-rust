// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use crate::entities::comp::unit_comp::Unit;
pub struct UnitPayload {
    pub unit: Box<Unit>,
    pub overlay_time: f32,
    pub overlay_region: Option<String>,
    pub controller_state: Option<Box<crate::ai::types::ControllerState>>,
}
impl UnitPayload {
    pub const OVERLAY_DURATION: f32 = 40.0;
    pub fn new(unit: Unit) -> Self {
        Self {
            unit: Box::new(unit),
            overlay_time: 0.0,
            overlay_region: None,
            controller_state: None,
        }
    }
    pub fn show_overlay(&mut self, region: impl Into<String>) {
        self.overlay_region = Some(region.into());
        self.overlay_time = 1.0;
    }
    pub fn set(&mut self, x: f32, y: f32, rotation: f32) {
        self.unit.x = x;
        self.unit.y = y;
        self.unit.rotation = rotation;
    }
    pub fn advance_overlay(&mut self, delta: f32) {
        self.overlay_time = (self.overlay_time - delta / Self::OVERLAY_DURATION).max(0.0);
    }
}
