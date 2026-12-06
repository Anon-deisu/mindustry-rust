// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java (init anonymous ConsumeLiquid)
use super::ConsumeLiquid;
use crate::{
    type_::LiquidRef,
    world::{
        Building,
        meta::{Stat, Stats},
    },
};

#[derive(Clone, Debug)]
pub struct LandingPadLiquid {
    pub liquid: ConsumeLiquid,
    /// Current outer LandingPad.consumeLiquid, refreshed on the borrowed
    /// consumption view; inherited display/apply use liquid.liquid instead.
    pub efficiency_liquid: LiquidRef,
}
impl LandingPadLiquid {
    pub fn new(liquid: LiquidRef, amount: f32) -> Self {
        let mut liquid = ConsumeLiquid::new(liquid, amount);
        liquid.base.update = false;
        let efficiency_liquid = liquid.liquid.as_ref().unwrap().clone();
        Self {
            liquid,
            efficiency_liquid,
        }
    }
    pub fn efficiency(&self, building: &Building) -> f32 {
        if building
            .liquids
            .as_ref()
            .unwrap()
            .get(&self.efficiency_liquid)
            >= self.liquid.amount
        {
            1.0
        } else {
            0.0
        }
    }
    pub fn display(&self, stats: &mut Stats) {
        stats.add_liquid(Stat::INPUT, self.liquid.liquid.as_ref().unwrap().clone(), self.liquid.amount, false);
    }
}
