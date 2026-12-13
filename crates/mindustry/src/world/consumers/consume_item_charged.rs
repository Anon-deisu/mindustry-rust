// Source: core/src/mindustry/world/consumers/ConsumeItemCharged.java
use super::{
    Consume,
    consume_item_filter::{apply_filter, filter_efficiency, get_consumed, trigger_filter},
};
use crate::{
    ctype::ContentRef,
    type_::Item,
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct ConsumeItemCharged {
    pub base: Consume,
    pub min_charge: f32,
    pub item_duration_multipliers: Option<crate::type_::item::ItemMultiplierMap>,
}
impl Default for ConsumeItemCharged {
    fn default() -> Self {
        Self::new(0.2)
    }
}
impl ConsumeItemCharged {
    pub fn new(min_charge: f32) -> Self {
        Self {
            base: Consume::default(),
            min_charge,
            item_duration_multipliers: None,
        }
    }
    pub fn consumes(&self, item: &Item) -> bool {
        item.charge >= self.min_charge
    }
    pub fn apply(&self, block: &mut Block, items: &crate::type_::ItemStore) {
        apply_filter(block, items, |item| self.consumes(item));
    }
    pub fn get_consumed(&self, build: &Building, items: &crate::type_::ItemStore) -> Option<ContentRef> {
        get_consumed(build, items, |item| self.consumes(item))
    }
    pub fn trigger(&self, build: &mut Building, items: &crate::type_::ItemStore) {
        trigger_filter(build, items, |item| self.consumes(item));
    }
    pub fn efficiency(&self, build: &Building, items: &crate::type_::ItemStore, trigger_valid: bool) -> f32 {
        filter_efficiency(build, items, trigger_valid, |item| self.consumes(item))
    }
    pub fn item_efficiency_multiplier(&self, item: &Item) -> f32 {
        item.charge
    }
    pub fn efficiency_multiplier(&self, build: &Building, items: &crate::type_::ItemStore) -> f32 {
        self.get_consumed(build, items).map_or(0.0, |id| {
            self.item_efficiency_multiplier(items.resolve(&id))
        })
    }
}
