// Source: core/src/mindustry/world/consumers/ConsumeLiquids.java
use super::Consume;
use crate::{
    type_::LiquidStack,
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct ConsumeLiquids {
    pub base: Consume,
    pub liquids: Vec<LiquidStack>,
}
impl ConsumeLiquids {
    pub fn new(liquids: Vec<LiquidStack>) -> Self {
        Self {
            base: Consume::default(),
            liquids,
        }
    }
    pub fn apply(&self, block: &mut Block) {
        block.has_liquids = true;
        for stack in &self.liquids {
            if (stack.liquid as usize) < block.liquid_filter.len() {
                block.liquid_filter[stack.liquid as usize] = true;
            }
        }
    }
    pub fn update(&self, build: &mut Building, delta: f32) {
        let amount = build.edelta(delta) * self.base.multiplier.get(build);
        for stack in &self.liquids {
            build
                .liquids
                .as_mut()
                .unwrap()
                .remove(stack.liquid, stack.amount * amount);
        }
    }
    pub fn efficiency(&self, build: &Building, delta: f32, scale: f32) -> f32 {
        let ed = build.edelta(delta) * scale;
        if ed <= 0.00000001 {
            return 0.0;
        }
        let multiplier = self.base.multiplier.get(build);
        self.liquids.iter().fold(1.0, |min, stack| {
            min.min(
                build.liquids.as_ref().unwrap().get(stack.liquid)
                    / (stack.amount * ed * multiplier),
            )
        })
    }
}
