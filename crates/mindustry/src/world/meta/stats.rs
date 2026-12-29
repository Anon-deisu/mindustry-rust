// Source: core/src/mindustry/world/meta/Stats.java
use super::{Stat, StatCat, StatUnit, StatValue, stat_values};
use crate::{ContentId, type_::ItemStack};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Stats {
    pub use_categories: bool,
    pub time_period: f32,
    map: BTreeMap<StatCat, BTreeMap<Stat, Vec<StatValue>>>,
}
impl Default for Stats {
    fn default() -> Self {
        Self {
            use_categories: false,
            time_period: -1.0,
            map: BTreeMap::new(),
        }
    }
}
impl Stats {
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        for category in self.map.values() {
            for values in category.values() {
                for value in values {
                    value.visit_block_refs(visitor);
                }
            }
        }
    }
    pub fn add(&mut self, stat: Stat, value: StatValue) {
        self.map
            .entry(stat.category.clone())
            .or_default()
            .entry(stat)
            .or_default()
            .push(value);
    }
    pub fn add_number(&mut self, stat: Stat, value: f32, unit: StatUnit) {
        self.add(stat, stat_values::number(value, unit));
    }
    pub fn add_value(&mut self, stat: Stat, value: f32) {
        self.add_number(stat, value, StatUnit::NONE);
    }
    pub fn add_percent(&mut self, stat: Stat, value: f32) {
        self.add_number(stat, (value * 100.0) as i32 as f32, StatUnit::PERCENT);
    }
    pub fn add_mult_modifier(&mut self, stat: Stat, value: f32) {
        self.add(stat, stat_values::multiplier_modifier(value));
    }
    pub fn add_percent_modifier(&mut self, stat: Stat, value: f32) {
        self.add(stat, stat_values::percent_modifier(value));
    }
    pub fn add_bool(&mut self, stat: Stat, value: bool) {
        self.add(stat, StatValue::Bool(value));
    }
    pub fn add_item(&mut self, stat: Stat, item: ContentId) {
        self.add(stat, stat_values::items(vec![ItemStack::new(item, 1)]));
    }
    pub fn add_item_stack(&mut self, stat: Stat, item: ItemStack) {
        self.add(stat, stat_values::items(vec![item]));
    }
    pub fn add_liquid(&mut self, stat: Stat, liquid: ContentId, amount: f32, per_second: bool) {
        self.add(stat, stat_values::liquid(liquid, amount, per_second));
    }
    pub fn add_attribute(
        &mut self,
        stat: Stat,
        attribute: usize,
        floating: bool,
        scale: f32,
        start_zero: bool,
    ) {
        self.add(
            stat,
            StatValue::Attribute {
                attribute,
                floating,
                scale,
                start_zero,
                check_floors: true,
                output: None,
            },
        );
    }
    pub fn replace(&mut self, stat: Stat, value: StatValue) {
        self.remove(&stat);
        self.add(stat, value);
    }
    pub fn remove(&mut self, stat: &Stat) {
        if let Some(category) = self.map.get_mut(&stat.category) {
            category.remove(stat);
        }
    }
    pub fn to_map(&self) -> &BTreeMap<StatCat, BTreeMap<Stat, Vec<StatValue>>> {
        &self.map
    }
    pub fn stat_info(&self, stat: &Stat, has_key: impl FnOnce(&str) -> bool) -> Option<String> {
        let key = stat.info_key();
        has_key(&key).then(|| format!("@{key}"))
    }
}
