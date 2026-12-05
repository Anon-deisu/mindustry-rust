// Source: core/src/mindustry/world/consumers/ConsumeItems.java
use super::Consume;
use crate::{
    type_::ItemStack,
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct ConsumeItems {
    pub base: Consume,
    pub items: Vec<ItemStack>,
}
impl ConsumeItems {
    pub fn new(items: Vec<ItemStack>) -> Self {
        Self {
            base: Consume::default(),
            items,
        }
    }
    pub fn apply(&self, block: &mut Block) {
        block.has_items = true;
        block.accepts_items = true;
        for stack in &self.items {
            if (stack.item as usize) < block.item_filter.len() {
                block.item_filter[stack.item as usize] = true;
            }
        }
    }
    pub fn trigger(&self, build: &mut Building) {
        self.trigger_with_multiplier(build, self.base.multiplier.get(build));
    }
    pub fn trigger_with_multiplier(&self, build: &mut Building, multiplier: f32) {
        for stack in &self.items {
            build.items.as_mut().unwrap().remove(
                stack.item,
                (stack.amount as f32 * multiplier + 0.5).floor() as i32,
            );
        }
    }
    pub fn efficiency(&self, build: &Building, trigger_valid: bool) -> f32 {
        self.efficiency_with_multiplier(build, trigger_valid, self.base.multiplier.get(build))
    }
    pub fn efficiency_with_multiplier(&self, build: &Building, trigger_valid: bool, multiplier: f32) -> f32 {
        if trigger_valid
            || build
                .items
                .as_ref()
                .unwrap()
                .has_stacks(&self.items, multiplier)
        {
            1.0
        } else {
            0.0
        }
    }
}
