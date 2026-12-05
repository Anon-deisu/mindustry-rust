// Source: core/src/mindustry/world/consumers/ConsumeItems.java
use super::{Consume, RequirementArray};
use crate::{
    type_::ItemStack,
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct ConsumeItems {
    pub base: Consume,
    pub items: RequirementArray<ItemStack>,
}
impl ConsumeItems {
    pub fn new(items: Vec<ItemStack>) -> Self {
        Self {
            base: Consume::default(),
            items: RequirementArray::new(items),
        }
    }
    /// Java Math.round applies to the original float product; widening before
    /// adding the half avoids changing that product through float addition.
    pub fn required_amount(amount: i32, multiplier: f32) -> i32 {
        (f64::from(amount as f32 * multiplier) + 0.5).floor() as i32
    }
    pub fn apply(&self, block: &mut Block) {
        block.has_items = true;
        block.accepts_items = true;
        for stack in self.items.borrow().iter() {
            let stack = stack.borrow();
            if (stack.item as usize) < block.item_filter.len() {
                block.item_filter[stack.item as usize] = true;
            }
        }
    }
    pub fn trigger(&self, build: &mut Building) {
        self.trigger_each(build, |build| self.base.multiplier.get(build));
    }
    pub fn trigger_with_multiplier(&self, build: &mut Building, multiplier: f32) {
        self.trigger_each(build, |_| multiplier);
    }
    fn trigger_each(&self, build: &mut Building, multiplier: impl Fn(&Building) -> f32) {
        let array = self.items.clone();
        let length = array.len();
        for index in 0..length {
            let reference = array.borrow()[index].clone();
            let (item, amount) = {
                let stack = reference.borrow();
                (stack.item, stack.amount)
            };
            let amount = Self::required_amount(amount, multiplier(build));
            build.items.as_mut().unwrap().remove(
                item,
                amount,
            );
        }
    }
    pub fn efficiency(&self, build: &Building, trigger_valid: bool) -> f32 {
        self.efficiency_with_multiplier(build, trigger_valid, self.base.multiplier.get(build))
    }
    pub fn efficiency_with_multiplier(&self, build: &Building, trigger_valid: bool, multiplier: f32) -> f32 {
        if trigger_valid || self.items.borrow().iter().all(|stack| {
            let stack = stack.borrow();
            let items = build.items.as_ref().unwrap();
            (stack.item as usize) < items.length()
                && items.has_amount(stack.item, Self::required_amount(stack.amount, multiplier))
        }) {
            1.0
        } else {
            0.0
        }
    }
}
