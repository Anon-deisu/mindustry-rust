// Source: core/src/mindustry/world/consumers/ConsumeCoolant.java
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
pub struct ConsumeCoolant {
    pub base: Consume,
    pub amount: f32,
    pub max_temp: f32,
    pub max_flammability: f32,
    pub allow_liquid: bool,
    pub allow_gas: bool,
}
impl Default for ConsumeCoolant {
    fn default() -> Self {
        Self::new(1.0)
    }
}
impl ConsumeCoolant {
    pub fn new(amount: f32) -> Self {
        Self::with_phase(amount, true, false)
    }
    pub fn with_phase(amount: f32, allow_liquid: bool, allow_gas: bool) -> Self {
        Self {
            base: Consume::default(),
            amount,
            max_temp: 0.5,
            max_flammability: 0.1,
            allow_liquid,
            allow_gas,
        }
    }
    pub fn consumes(&self, liquid: &Liquid) -> bool {
        liquid.coolant
            && ((self.allow_liquid && !liquid.gas) || (self.allow_gas && liquid.gas))
            && liquid.temperature <= self.max_temp
            && liquid.flammability < self.max_flammability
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
}
