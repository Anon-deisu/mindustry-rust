// Source: core/src/mindustry/world/consumers/ConsumeItems.java
use super::Consume;
use crate::{
    type_::ItemStackArrayRef,
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct ConsumeItems {
    pub base: Consume,
    pub items: ItemStackArrayRef,
}
impl ConsumeItems {
    pub fn new(items: ItemStackArrayRef) -> Self {
        Self {
            base: Consume::default(),
            items,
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
        for stack in self.items.iter() {
            let stack = stack.borrow();
            if (stack.item.as_ref().unwrap().id() as usize) < block.item_filter.len() {
                block.item_filter[stack.item.as_ref().unwrap().id() as usize] = true;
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
            let reference = array.get(index).unwrap();
            let (item, amount) = {
                let stack = reference.borrow();
                (stack.item.clone().unwrap(), stack.amount)
            };
            let amount = Self::required_amount(amount, multiplier(build));
            build.items.as_mut().unwrap().remove(
                &item,
                amount,
            );
        }
    }
    pub fn efficiency(&self, build: &Building, trigger_valid: bool) -> f32 {
        self.efficiency_with_multiplier(build, trigger_valid, self.base.multiplier.get(build))
    }
    pub fn efficiency_with_multiplier(&self, build: &Building, trigger_valid: bool, multiplier: f32) -> f32 {
        if trigger_valid || self.items.iter().all(|stack| {
            let stack = stack.borrow();
            let items = build.items.as_ref().unwrap();
            (stack.item.as_ref().unwrap().id() as usize) < items.length()
                && items.has_amount(stack.item.as_ref().unwrap(), Self::required_amount(stack.amount, multiplier))
        }) {
            1.0
        } else {
            0.0
        }
    }
}
