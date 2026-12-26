// Source: core/src/mindustry/world/consumers/ConsumeItemRadioactive.java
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
pub struct ConsumeItemRadioactive {
    pub base: Consume,
    pub min_radioactivity: f32,
    pub item_duration_multipliers: Option<BTreeMap<ContentId, f32>>,
}
impl Default for ConsumeItemRadioactive {
    fn default() -> Self {
        Self::new(0.2)
    }
}
impl ConsumeItemRadioactive {
    pub fn display(&self, stats: &mut crate::world::meta::Stats, items: &[Item]) {
        super::consume_item_efficiency::display_efficiency(
            &self.base,
            stats,
            items,
            |item| self.consumes(item),
            |item| item.radioactivity,
            self.item_duration_multipliers.as_ref(),
        );
    }
    pub fn new(min_radioactivity: f32) -> Self {
        Self {
            base: Consume::default(),
            min_radioactivity,
            item_duration_multipliers: None,
        }
    }
    pub fn consumes(&self, item: &Item) -> bool {
        item.radioactivity >= self.min_radioactivity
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
        self.get_consumed(build, items)
            .map_or(0.0, |id| items[id as usize].radioactivity)
    }
}
