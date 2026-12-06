// Source: core/src/mindustry/world/consumers/ConsumeItemList.java
use super::{
    Consume,
    consume_item_filter::{apply_filter, filter_efficiency, get_consumed, trigger_filter},
};
use crate::{
    ctype::ContentRef,
    type_::Item,
    world::{Block, Building},
};

#[derive(Clone, Debug, Default)]
pub struct ConsumeItemList {
    pub base: Consume,
    pub item_multipliers: crate::type_::item::ItemMultiplierMap,
}
impl ConsumeItemList {
    pub fn new(items: impl IntoIterator<Item = ContentRef>) -> Self {
        Self {
            base: Consume::default(),
            item_multipliers: std::rc::Rc::new(std::cell::RefCell::new(items.into_iter().map(|item| (item, 1.0)).collect())),
        }
    }
    /// Typed equivalent of the source's alternating Item/Float varargs.
    pub fn set_multipliers(&mut self, multipliers: impl IntoIterator<Item = (ContentRef, f32)>) {
        self.item_multipliers.borrow_mut().extend(multipliers);
    }
    pub fn consumes(&self, item: &Item) -> bool {
        self.item_multipliers.borrow().contains_key(&item.reference())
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
    pub fn efficiency_multiplier(&self, build: &Building, items: &crate::type_::ItemStore) -> f32 {
        // ObjectFloatMap.get(null, 1f) also returns 1 when nothing is consumed.
        self.get_consumed(build, items)
            .and_then(|item| self.item_multipliers.borrow().get(&item).copied())
            .unwrap_or(1.0)
    }
}
