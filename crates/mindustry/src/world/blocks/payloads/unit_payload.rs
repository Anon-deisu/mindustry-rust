// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use crate::entities::comp::unit_comp::Unit;
use std::{cell::RefCell, rc::Rc};

#[derive(Debug, Default)]
pub struct PayloadOverlay {
    pub time: f32,
    pub region: Option<String>,
}
pub type PayloadOverlayRef = Rc<RefCell<PayloadOverlay>>;

pub struct UnitPayload {
    pub unit: Box<Unit>,
    pub overlay: PayloadOverlayRef,
    pub controller_state: Option<Box<crate::ai::types::ControllerState>>,
}
impl UnitPayload {
    pub const OVERLAY_DURATION: f32 = 40.0;
    pub fn new(unit: Unit) -> Self {
        Self {
            unit: Box::new(unit),
            overlay: Rc::new(RefCell::new(PayloadOverlay::default())),
            controller_state: None,
        }
    }
    pub(crate) fn from_detached(newborn: crate::entities::unit_creation::DetachedUnit) -> Self {
        let mut payload = Self::new(newborn.unit);
        payload.controller_state = Some(Box::new(newborn.controller));
        payload
    }
    pub fn show_overlay(&mut self, region: impl Into<String>) {
        let mut overlay = self.overlay.borrow_mut();
        overlay.region = Some(region.into());
        overlay.time = 1.0;
    }
    pub fn set(&mut self, x: f32, y: f32, rotation: f32) {
        self.unit.x = x;
        self.unit.y = y;
        self.unit.rotation = rotation;
    }
    pub fn advance_overlay(&mut self, delta: f32) {
        let mut overlay = self.overlay.borrow_mut();
        overlay.time = (overlay.time - delta / Self::OVERLAY_DURATION).max(0.0);
    }

    /// UnitPayload.contentEquals compares the concrete unit type.
    pub fn content_equals(&self, other: &Self) -> bool {
        self.unit.type_id == other.unit.type_id
    }
}
