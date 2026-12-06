// Source: core/src/mindustry/world/consumers/ConsumeLiquidFlammable.java
use super::{
    Consume,
    consume_liquid_filter::{apply_filter, filter_efficiency, get_consumed, update_filter},
};
use crate::{
    type_::LiquidRef,
    type_::{Liquid, LiquidStore},
    world::{Block, Building},
};
#[derive(Clone, Debug)]
pub struct ConsumeLiquidFlammable {
    pub base: Consume,
    pub amount: f32,
    pub min_flammability: f32,
}
impl Default for ConsumeLiquidFlammable {
    fn default() -> Self {
        Self::new(0.2)
    }
}
impl ConsumeLiquidFlammable {
    pub fn new(amount: f32) -> Self {
        Self::with_minimum(0.2, amount)
    }
    pub fn with_minimum(min_flammability: f32, amount: f32) -> Self {
        Self {
            base: Consume::default(),
            amount,
            min_flammability,
        }
    }
    pub fn consumes(&self, liquid: &Liquid) -> bool {
        liquid.flammability >= self.min_flammability
    }
    pub fn apply(&self, block: &mut Block, liquids: &LiquidStore) {
        apply_filter(block, liquids, |l| self.consumes(l));
    }
    pub fn get_consumed(&self, build: &Building, liquids: &LiquidStore) -> Option<LiquidRef> {
        get_consumed(build, liquids, |l| self.consumes(l))
    }
    pub fn update(&self, build: &mut Building, delta: f32, liquids: &LiquidStore) {
        update_filter(&self.base, self.amount, build, delta, liquids, |l| {
            self.consumes(l)
        });
    }
    pub fn efficiency(&self, build: &Building, delta: f32, liquids: &LiquidStore) -> f32 {
        filter_efficiency(&self.base, self.amount, build, delta, liquids, |l| {
            self.consumes(l)
        })
    }
    pub fn efficiency_multiplier(&self, build: &Building, liquids: &LiquidStore) -> f32 {
        self.get_consumed(build, liquids)
            .map_or(0.0, |reference| liquids.resolve(&reference).flammability)
    }
}
