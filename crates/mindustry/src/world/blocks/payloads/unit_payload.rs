// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use crate::entities::UnitRef;
use std::{cell::RefCell, rc::Rc};

#[derive(Debug, Default)]
pub struct PayloadOverlay {
    pub time: f32,
    pub region: Option<String>,
}
pub type PayloadOverlayRef = Rc<RefCell<PayloadOverlay>>;

pub struct UnitPayload {
    pub unit: UnitRef,
    pub overlay: PayloadOverlayRef,
}
impl UnitPayload {
    pub const OVERLAY_DURATION: f32 = 40.0;
    pub fn new(unit: UnitRef) -> Self {
        Self {
            unit,
            overlay: Rc::new(RefCell::new(PayloadOverlay::default())),
        }
    }
    pub fn show_overlay(&self, region: impl Into<String>) {
        let mut overlay = self.overlay.borrow_mut();
        overlay.region = Some(region.into());
        overlay.time = 1.0;
    }
    pub fn advance_overlay(&mut self, delta: f32) {
        let mut overlay = self.overlay.borrow_mut();
        overlay.time = (overlay.time - delta / Self::OVERLAY_DURATION).max(0.0);
    }
}
