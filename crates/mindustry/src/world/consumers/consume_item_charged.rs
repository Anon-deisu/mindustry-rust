// Source: core/src/mindustry/world/consumers/ConsumeItemCharged.java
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
#[derive(Clone, Debug)]
pub struct ConsumeItemCharged {
    pub base: Consume,
    pub min_charge: f32,
    pub item_duration_multipliers: Option<BTreeMap<ContentId, f32>>,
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
    pub fn item_efficiency_multiplier(&self, item: &Item) -> f32 {
        item.charge
    }
    pub fn efficiency_multiplier(&self, build: &Building, items: &[Item]) -> f32 {
        self.get_consumed(build, items).map_or(0.0, |id| {
            self.item_efficiency_multiplier(&items[id as usize])
        })
    }
}
