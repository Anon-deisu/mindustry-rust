// Source: core/src/mindustry/world/consumers/ConsumeItemList.java
use super::{
    Consume,
    consume_item_filter::{apply_filter, filter_efficiency, get_consumed, trigger_filter},
};
use crate::{
    ContentId,
    type_::Item,
    world::{Block, Building},
};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct ConsumeItemList {
    pub base: Consume,
    pub item_multipliers: BTreeMap<ContentId, f32>,
}
impl ConsumeItemList {
    pub fn new(items: impl IntoIterator<Item = ContentId>) -> Self {
        Self {
            base: Consume::default(),
            item_multipliers: items.into_iter().map(|item| (item, 1.0)).collect(),
        }
    }
    /// Typed equivalent of the source's alternating Item/Float varargs.
    pub fn set_multipliers(&mut self, multipliers: impl IntoIterator<Item = (ContentId, f32)>) {
        self.item_multipliers.extend(multipliers);
    }
    pub fn consumes(&self, item: &Item) -> bool {
        self.item_multipliers.contains_key(&item.id)
    }
    pub fn apply(&self, block: &mut Block, items: &[Item]) {
        apply_filter(block, items, |item| self.consumes(item));
    }
    pub fn get_consumed(&self, build: &Building, items: &[Item]) -> Option<ContentId> {
        get_consumed(build, items, |item| self.consumes(item))
    }
    pub fn trigger(&self, build: &mut Building, items: &[Item]) {
        trigger_filter(build, items, |item| self.consumes(item));
    }
    pub fn efficiency(&self, build: &Building, items: &[Item], trigger_valid: bool) -> f32 {
        filter_efficiency(build, items, trigger_valid, |item| self.consumes(item))
    }
    pub fn efficiency_multiplier(&self, build: &Building, items: &[Item]) -> f32 {
        // ObjectFloatMap.get(null, 1f) also returns 1 when nothing is consumed.
        self.get_consumed(build, items)
            .and_then(|item| self.item_multipliers.get(&item).copied())
            .unwrap_or(1.0)
    }
}
