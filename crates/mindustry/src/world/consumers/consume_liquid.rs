// Source: core/src/mindustry/world/consumers/ConsumeLiquid.java
use super::Consume;
use crate::{
    ContentId,
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct ConsumeLiquid {
    pub base: Consume,
    pub liquid: ContentId,
    pub amount: f32,
}
impl ConsumeLiquid {
    pub fn new(liquid: ContentId, amount: f32) -> Self {
        Self {
            base: Consume::default(),
            liquid,
            amount,
        }
    }
    pub fn apply(&self, block: &mut Block) {
        block.has_liquids = true;
        if (self.liquid as usize) < block.liquid_filter.len() {
            block.liquid_filter[self.liquid as usize] = true;
        }
    }
    pub fn consumes(&self, liquid: ContentId) -> bool {
        liquid == self.liquid
    }
    pub fn update(&self, build: &mut Building, delta: f32) {
        self.update_with_multiplier(build, delta, self.base.multiplier.get(build));
    }
    pub fn update_with_multiplier(&self, build: &mut Building, delta: f32, multiplier: f32) {
        let amount = self.amount * build.edelta(delta) * multiplier;
        build.liquids.as_mut().unwrap().remove(self.liquid, amount);
    }
    pub fn efficiency(&self, build: &Building, delta: f32, scale: f32) -> f32 {
        self.efficiency_with_multiplier(build, delta, scale, self.base.multiplier.get(build))
    }
    pub fn efficiency_with_multiplier(&self, build: &Building, delta: f32, scale: f32, multiplier: f32) -> f32 {
        let ed = build.edelta(delta) * scale;
        if ed <= 0.00000001 {
            return 0.0;
        }
        crate::arc::math::Mathf::min(
            build.liquids.as_ref().unwrap().get(self.liquid) / (self.amount * ed * multiplier),
            1.0,
        )
    }
}
