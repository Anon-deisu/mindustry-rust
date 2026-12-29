// Source: core/src/mindustry/entities/comp/ItemsComp.java
use crate::{ContentId, arc::math::Mathf, entities::Unit, type_::UnitType};

impl Unit {
    pub(crate) fn update_items(&mut self, def: &UnitType, delta: f32) {
        self.stack.amount = Mathf::clamp_int(self.stack.amount, 0, self.item_capacity(def));
        self.item_time = Mathf::lerp_delta(
            self.item_time,
            if self.has_item() { 1.0 } else { 0.0 },
            0.05,
            delta,
        );
    }

    pub fn item(&self) -> ContentId {
        self.stack.item
    }

    pub fn clear_item(&mut self) {
        self.stack.amount = 0;
    }

    pub fn accepts_item(&self, item: ContentId, def: &UnitType) -> bool {
        !self.has_item()
            || self.item() == item && self.stack.amount.wrapping_add(1) <= self.item_capacity(def)
    }

    pub fn has_item(&self) -> bool {
        self.stack.amount > 0
    }

    pub fn add_item(&mut self, item: ContentId, amount: i32, def: &UnitType) {
        self.stack.amount = if self.item() == item {
            self.stack.amount.wrapping_add(amount)
        } else {
            amount
        };
        self.stack.item = item;
        self.stack.amount = Mathf::clamp_int(self.stack.amount, 0, self.item_capacity(def));
    }

    pub fn max_accepted(&self, item: ContentId, def: &UnitType) -> i32 {
        if self.item() != item && self.has_item() {
            0
        } else {
            self.item_capacity(def).wrapping_sub(self.stack.amount)
        }
    }
}
