// Source: core/src/mindustry/world/consumers/ConsumeLiquids.java
use super::{Consume, RequirementArray};
use crate::{
    type_::LiquidStack,
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct ConsumeLiquids {
    pub base: Consume,
    pub liquids: RequirementArray<LiquidStack>,
}
impl ConsumeLiquids {
    pub fn new(liquids: Vec<LiquidStack>) -> Self {
        Self {
            base: Consume::default(),
            liquids: RequirementArray::new(liquids),
        }
    }
    pub fn apply(&self, block: &mut Block) {
        block.has_liquids = true;
        for stack in self.liquids.borrow().iter() {
            let stack = stack.borrow();
            if (stack.liquid as usize) < block.liquid_filter.len() {
                block.liquid_filter[stack.liquid as usize] = true;
            }
        }
    }
    pub fn update(&self, build: &mut Building, delta: f32) {
        self.update_with_multiplier(build, delta, self.base.multiplier.get(build));
    }
    pub fn update_with_multiplier(&self, build: &mut Building, delta: f32, multiplier: f32) {
        let edelta = build.edelta(delta);
        for stack in self.liquids.borrow().iter() {
            let stack = stack.borrow();
            build
                .liquids
                .as_mut()
                .unwrap()
                .remove(stack.liquid, stack.amount * edelta * multiplier);
        }
    }
    pub fn efficiency(&self, build: &Building, delta: f32, scale: f32) -> f32 {
        self.efficiency_with_multiplier(build, delta, scale, self.base.multiplier.get(build))
    }
    pub fn efficiency_with_multiplier(
        &self,
        build: &Building,
        delta: f32,
        scale: f32,
        multiplier: f32,
    ) -> f32 {
        let ed = build.edelta(delta) * scale;
        if ed <= 0.00000001 {
            return 0.0;
        }
        self.liquids.borrow().iter().fold(1.0, |min, stack| {
            let stack = stack.borrow();
            crate::arc::math::Mathf::min(
                build.liquids.as_ref().unwrap().get(stack.liquid)
                    / (stack.amount * ed * multiplier),
                min,
            )
        })
    }
}
