// Source: core/src/mindustry/world/consumers/ConsumeLiquidsDynamic.java
use super::{Consume, ConsumptionInputs, RequirementArray};
use crate::{
    arc::math::Mathf,
    ctype::ContentRef,
    type_::LiquidStack,
    world::{Block, Building},
};
use std::{fmt::Debug, rc::Rc};

pub trait LiquidRequirements: Debug {
    fn get(&self, build: &Building, inputs: &ConsumptionInputs<'_>) -> RequirementArray<LiquidStack>;
    fn visit_content_refs(&self, visitor: &mut dyn FnMut(&ContentRef));
    fn visit_consumer_refs(&self, visitor: &mut dyn FnMut(&super::ConsumerRef));
}

#[derive(Debug)]
pub struct BuildingLiquidRequirements;

impl LiquidRequirements for BuildingLiquidRequirements {
    fn get(&self, build: &Building, inputs: &ConsumptionInputs<'_>) -> RequirementArray<LiquidStack> {
        inputs.liquids(build)
    }

    fn visit_content_refs(&self, _visitor: &mut dyn FnMut(&ContentRef)) {}
    fn visit_consumer_refs(&self, _visitor: &mut dyn FnMut(&super::ConsumerRef)) {}

}

#[derive(Debug)]
pub struct ConsumeLiquidsDynamic {
    pub base: Consume,
    pub liquids: Rc<dyn LiquidRequirements>,
}

impl ConsumeLiquidsDynamic {
    pub fn new(liquids: Rc<dyn LiquidRequirements>) -> Self {
        Self { base: Consume::default(), liquids }
    }

    pub fn building() -> Self {
        Self::new(Rc::new(BuildingLiquidRequirements))
    }

    pub fn apply(&self, block: &mut Block) {
        block.has_liquids = true;
    }

    pub fn efficiency(
        build: &Building,
        inputs: &ConsumptionInputs<'_>,
        liquids: &dyn LiquidRequirements,
        delta: f32,
        mut multiplier: impl FnMut(&Building) -> f32,
    ) -> f32 {
        let ed = build.edelta(delta);
        if ed <= 0.00000001 {
            return 0.0;
        }
        let mut min = 1.0;
        let array = liquids.get(build, inputs);
        let length = array.len();
        for index in 0..length {
            let reference = array.borrow()[index].clone();
            let (available, amount) = {
                let stack = reference.borrow();
                (build.liquids.as_ref().unwrap().get(&stack.liquid), stack.amount * ed)
            };
            // ConsumeLiquidsDynamic reads the multiplier once per stack, after
            // the numerator and the stack amount, unlike ConsumeLiquids.
            min = Mathf::min(available / (amount * multiplier(build)), min);
        }
        min
    }

    pub fn update(
        build: &mut Building,
        inputs: &ConsumptionInputs<'_>,
        liquids: &dyn LiquidRequirements,
        delta: f32,
        mut multiplier: impl FnMut(&Building) -> f32,
    ) {
        let multiplier = multiplier(build);
        let array = liquids.get(build, inputs);
        let length = array.len();
        for index in 0..length {
            let reference = array.borrow()[index].clone();
            let stack = reference.borrow();
            let amount = stack.amount * build.edelta(delta) * multiplier;
            build.liquids.as_mut().unwrap().remove(&stack.liquid, amount);
        }
    }
}
