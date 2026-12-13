// Source: core/src/mindustry/world/consumers/ConsumeItemFilter.java
use super::Consume;
use crate::{
    ctype::ContentRef,
    type_::Item,
    world::{Block, Building},
};

#[derive(Clone, Debug)]
pub struct ConsumeItemFilter {
    pub base: Consume,
    pub filter: fn(&Item) -> bool,
}
impl Default for ConsumeItemFilter {
    fn default() -> Self {
        Self::new(|_| false)
    }
}
impl ConsumeItemFilter {
    pub fn new(filter: fn(&Item) -> bool) -> Self {
        Self {
            base: Consume::default(),
            filter,
        }
    }
    pub fn consumes(&self, item: &Item) -> bool {
        (self.filter)(item)
    }
    pub fn apply(&self, block: &mut Block, items: &crate::type_::ItemStore) {
        apply_filter(block, items, self.filter);
    }
    pub fn get_consumed(&self, build: &Building, items: &crate::type_::ItemStore) -> Option<ContentRef> {
        get_consumed(build, items, self.filter)
    }
    pub fn trigger(&self, build: &mut Building, items: &crate::type_::ItemStore) {
        trigger_filter(build, items, self.filter);
    }
    pub fn efficiency(&self, build: &Building, items: &crate::type_::ItemStore, trigger_valid: bool) -> f32 {
        filter_efficiency(build, items, trigger_valid, self.filter)
    }
    pub fn efficiency_multiplier(&self, build: &Building, items: &crate::type_::ItemStore) -> f32 {
        if self.get_consumed(build, items).is_some() {
            1.0
        } else {
            0.0
        }
    }
}
pub(crate) fn apply_filter(block: &mut Block, items: &crate::type_::ItemStore, filter: impl Fn(&Item) -> bool) {
    block.has_items = true;
    block.accepts_items = true;
    for item in items.iter().filter(|item| filter(item)) {
        if (item.id() as usize) < block.item_filter.len() {
            block.item_filter[item.id() as usize] = true;
        }
    }
}
pub(crate) fn get_consumed(
    build: &Building,
    items: &crate::type_::ItemStore,
    filter: impl Fn(&Item) -> bool,
) -> Option<ContentRef> {
    let inventory = build.items.as_ref().unwrap();
    items
        .iter()
        .find(|item| inventory.has(&item.reference()) && filter(item))
        .map(|item| item.reference())
}
pub(crate) fn trigger_filter(build: &mut Building, items: &crate::type_::ItemStore, filter: impl Fn(&Item) -> bool) {
    if let Some(item) = get_consumed(build, items, filter) {
        build.items.as_mut().unwrap().remove(&item, 1);
    }
}
pub(crate) fn filter_efficiency(
    build: &Building,
    items: &crate::type_::ItemStore,
    trigger_valid: bool,
    filter: impl Fn(&Item) -> bool,
) -> f32 {
    if trigger_valid || get_consumed(build, items, filter).is_some() {
        1.0
    } else {
        0.0
    }
}
