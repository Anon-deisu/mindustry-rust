// Source: core/src/mindustry/world/consumers/ConsumeItemFlammable.java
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
pub struct ConsumeItemFlammable {
    pub base: Consume,
    pub min_flammability: f32,
    pub item_duration_multipliers: Option<crate::type_::item::ItemMultiplierMap>,
}
impl Default for ConsumeItemFlammable {
    fn default() -> Self {
        Self::new(0.2)
    }
}
impl ConsumeItemFlammable {
    pub fn display(&self, stats: &mut crate::world::meta::Stats, items: &crate::type_::ItemStore) {
        super::consume_item_efficiency::display_efficiency(
            &self.base,
            stats,
            items,
            |item| self.consumes(item),
            |item| item.flammability,
            self.item_duration_multipliers.as_ref(),
        );
    }
    pub fn new(min_flammability: f32) -> Self {
        Self {
            base: Consume::default(),
            min_flammability,
            item_duration_multipliers: None,
        }
    }
    pub fn consumes(&self, item: &Item) -> bool {
        item.flammability >= self.min_flammability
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
        self.get_consumed(build, items)
            .map_or(0.0, |id| items.resolve(&id).flammability)
    }
}
