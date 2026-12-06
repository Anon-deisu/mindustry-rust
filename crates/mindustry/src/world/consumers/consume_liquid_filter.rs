// Source: core/src/mindustry/world/consumers/ConsumeLiquidFilter.java
use super::Consume;
use crate::{
    type_::LiquidRef,
    type_::{Liquid, LiquidStore},
    world::{Block, Building},
};

#[derive(Clone, Debug)]
pub struct ConsumeLiquidFilter {
    pub base: Consume,
    pub amount: f32,
    pub filter: fn(&Liquid) -> bool,
}
impl ConsumeLiquidFilter {
    pub fn new(filter: fn(&Liquid) -> bool, amount: f32) -> Self {
        Self {
            base: Consume::default(),
            amount,
            filter,
        }
    }
    pub fn apply(&self, block: &mut Block, liquids: &LiquidStore) {
        apply_filter(block, liquids, self.filter);
    }
    pub fn consumes(&self, liquid: &Liquid) -> bool {
        (self.filter)(liquid)
    }
    pub fn get_consumed(&self, build: &Building, liquids: &LiquidStore) -> Option<LiquidRef> {
        get_consumed(build, liquids, self.filter)
    }
    pub fn update(&self, build: &mut Building, delta: f32, liquids: &LiquidStore) {
        update_filter(&self.base, self.amount, build, delta, liquids, self.filter);
    }
    pub fn efficiency(&self, build: &Building, delta: f32, liquids: &LiquidStore) -> f32 {
        filter_efficiency(&self.base, self.amount, build, delta, liquids, self.filter)
    }
    pub fn efficiency_multiplier(&self, build: &Building, liquids: &LiquidStore) -> f32 {
        if self.get_consumed(build, liquids).is_some() {
            1.0
        } else {
            0.0
        }
    }
}
pub(crate) fn apply_filter(
    block: &mut Block,
    liquids: &LiquidStore,
    filter: impl Fn(&Liquid) -> bool,
) {
    block.has_liquids = true;
    for liquid in liquids.iter().filter(|l| filter(l)) {
        if (liquid.id() as usize) < block.liquid_filter.len() {
            block.liquid_filter[liquid.id() as usize] = true;
        }
    }
}
pub(crate) fn get_consumed(
    build: &Building,
    liquids: &LiquidStore,
    filter: impl Fn(&Liquid) -> bool,
) -> Option<LiquidRef> {
    let module = build.liquids.as_ref().unwrap();
    if filter(liquids.resolve(module.current())) && module.current_amount() > 0.0 {
        return Some(module.current().clone());
    }
    liquids
        .iter()
        .find(|liquid| filter(liquid) && module.get(&liquid.reference()) > 0.0)
        .map(|liquid| liquid.reference())
}
pub(crate) fn update_filter(
    base: &Consume,
    amount: f32,
    build: &mut Building,
    delta: f32,
    liquids: &LiquidStore,
    filter: impl Fn(&Liquid) -> bool,
) {
    if let Some(liquid) = get_consumed(build, liquids, filter) {
        let amount = amount * build.edelta(delta) * base.multiplier.get(build);
        build.liquids.as_mut().unwrap().remove(&liquid, amount);
    }
}
pub(crate) fn update_filter_with_multiplier(amount: f32, build: &mut Building, delta: f32, liquids: &LiquidStore, filter: impl Fn(&Liquid) -> bool, multiplier: f32) {
    if let Some(liquid) = get_consumed(build, liquids, filter) {
        let amount = amount * build.edelta(delta) * multiplier;
        build.liquids.as_mut().unwrap().remove(&liquid, amount);
    }
}
pub(crate) fn filter_efficiency(
    base: &Consume,
    amount: f32,
    build: &Building,
    delta: f32,
    liquids: &LiquidStore,
    filter: impl Fn(&Liquid) -> bool,
) -> f32 {
    let liquid = get_consumed(build, liquids, filter);
    let ed = build.edelta(delta);
    if ed <= 0.00000001 { return 0.0; }
    liquid.map_or(0.0, |liquid| {
        let available = build.liquids.as_ref().unwrap().get(&liquid);
        crate::arc::math::Mathf::min(available / (amount * ed * base.multiplier.get(build)), 1.0)
    })
}
pub(crate) fn filter_efficiency_with_multiplier(amount: f32, build: &Building, delta: f32, liquids: &LiquidStore, filter: impl Fn(&Liquid) -> bool, multiplier: f32) -> f32 {
    let liquid = get_consumed(build, liquids, filter);
    let ed = build.edelta(delta);
    if ed <= 0.00000001 {
        return 0.0;
    }
    liquid.map_or(0.0, |id| {
        crate::arc::math::Mathf::min(
            build.liquids.as_ref().unwrap().get(&id) / (amount * ed * multiplier),
            1.0,
        )
    })
}
