// Source: core/src/mindustry/world/consumers/ConsumeItemDynamic.java
use super::{Consume, ConsumeItems, ConsumptionInputs};
use crate::{
    ctype::ContentRef,
    type_::ItemStackArrayRef,
    world::{Block, Building},
};
use std::{fmt::Debug, rc::Rc};

/// The original Func<Building, ItemStack[]> object. Its result is read at each
/// Java call site; neither the consumer nor its runtime stores a selected plan.
pub trait ItemRequirements: Debug {
    fn get(&self, build: &Building, inputs: &ConsumptionInputs<'_>) -> ItemStackArrayRef;
    fn visit_content_refs(&self, visitor: &mut dyn FnMut(&ContentRef));
    fn visit_consumer_refs(&self, visitor: &mut dyn FnMut(&super::ConsumerRef));
}

#[derive(Debug)]
pub struct BuildingItemRequirements;

impl ItemRequirements for BuildingItemRequirements {
    fn get(&self, build: &Building, inputs: &ConsumptionInputs<'_>) -> ItemStackArrayRef {
        inputs.items(build)
    }

    fn visit_content_refs(&self, _visitor: &mut dyn FnMut(&ContentRef)) {}
    fn visit_consumer_refs(&self, _visitor: &mut dyn FnMut(&super::ConsumerRef)) {}

}

#[derive(Debug)]
pub struct ConsumeItemDynamic {
    pub base: Consume,
    pub items: Rc<dyn ItemRequirements>,
}

impl ConsumeItemDynamic {
    pub fn new(items: Rc<dyn ItemRequirements>) -> Self {
        Self { base: Consume::default(), items }
    }

    pub fn building() -> Self {
        Self::new(Rc::new(BuildingItemRequirements))
    }

    pub fn apply(&self, block: &mut Block) {
        block.has_items = true;
        block.accepts_items = true;
    }

    /// ConsumerRef releases its own borrow before entering this function.
    pub fn efficiency(
        build: &Building,
        inputs: &ConsumptionInputs<'_>,
        items: &dyn ItemRequirements,
        trigger_valid: bool,
        mut multiplier: impl FnMut(&Building) -> f32,
    ) -> f32 {
        if trigger_valid {
            return 1.0;
        }
        // Java evaluates the ItemModule receiver before either argument.
        let inventory = build.items.as_ref().unwrap().share();
        let array = items.get(build, inputs);
        let multiplier = multiplier(build);
        let length = array.len();
        for index in 0..length {
            let reference = array.get(index).unwrap();
            let stack = reference.borrow();
            if i32::from(stack.item.as_ref().unwrap().id()) >= inventory.length() as i32
                || !inventory.has_amount(stack.item.as_ref().unwrap(), ConsumeItems::required_amount(stack.amount, multiplier))
            {
                return 0.0;
            }
        }
        1.0
    }

    pub fn trigger(
        build: &mut Building,
        inputs: &ConsumptionInputs<'_>,
        items: &dyn ItemRequirements,
        mut multiplier: impl FnMut(&Building) -> f32,
    ) {
        let array = items.get(build, inputs);
        let length = array.len();
        for index in 0..length {
            let reference = array.get(index).unwrap();
            let mut inventory = build.items.as_ref().unwrap().share();
            let (item, amount) = {
                let stack = reference.borrow();
                (stack.item.clone(), stack.amount)
            };
            let amount = ConsumeItems::required_amount(amount, multiplier(build));
            inventory.remove(item.as_ref().unwrap(), amount);
        }
    }
}
