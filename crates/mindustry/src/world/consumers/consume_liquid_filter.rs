// Source: core/src/mindustry/world/consumers/ConsumeLiquidFilter.java
use super::Consume;
use crate::{
    ContentId,
    type_::Liquid,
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
    pub fn apply(&self, block: &mut Block, liquids: &[Liquid]) {
        apply_filter(block, liquids, self.filter);
    }
    pub fn consumes(&self, liquid: &Liquid) -> bool {
        (self.filter)(liquid)
    }
    pub fn get_consumed(&self, build: &Building, liquids: &[Liquid]) -> Option<ContentId> {
        get_consumed(build, liquids, self.filter)
    }
    pub fn update(&self, build: &mut Building, delta: f32, liquids: &[Liquid]) {
        update_filter(&self.base, self.amount, build, delta, liquids, self.filter);
    }
    pub fn efficiency(&self, build: &Building, delta: f32, liquids: &[Liquid]) -> f32 {
        filter_efficiency(&self.base, self.amount, build, delta, liquids, self.filter)
    }
    pub fn efficiency_multiplier(&self, build: &Building, liquids: &[Liquid]) -> f32 {
        if self.get_consumed(build, liquids).is_some() {
            1.0
        } else {
            0.0
        }
    }
}
pub(crate) fn apply_filter(
    block: &mut Block,
    liquids: &[Liquid],
    filter: impl Fn(&Liquid) -> bool,
) {
    block.has_liquids = true;
    for liquid in liquids.iter().filter(|l| filter(l)) {
        if (liquid.id as usize) < block.liquid_filter.len() {
            block.liquid_filter[liquid.id as usize] = true;
        }
    }
}
pub(crate) fn get_consumed(
    build: &Building,
    liquids: &[Liquid],
    filter: impl Fn(&Liquid) -> bool,
) -> Option<ContentId> {
    let module = build.liquids.as_ref().unwrap();
    if filter(&liquids[module.current() as usize]) && module.current_amount() > 0.0 {
        return Some(module.current());
    }
    liquids
        .iter()
        .find(|liquid| filter(liquid) && module.get(liquid.id) > 0.0)
        .map(|liquid| liquid.id)
}
pub(crate) fn update_filter(
    base: &Consume,
    amount: f32,
    build: &mut Building,
    delta: f32,
    liquids: &[Liquid],
    filter: impl Fn(&Liquid) -> bool,
) {
    update_filter_with_multiplier(
        amount,
        build,
        delta,
        liquids,
        filter,
        base.multiplier.get(build),
    );
}
pub(crate) fn update_filter_with_multiplier(
    amount: f32,
    build: &mut Building,
    delta: f32,
    liquids: &[Liquid],
    filter: impl Fn(&Liquid) -> bool,
    multiplier: f32,
) {
    if let Some(liquid) = get_consumed(build, liquids, filter) {
        let amount = amount * build.edelta(delta) * multiplier;
        build.liquids.as_mut().unwrap().remove(liquid, amount);
    }
}
pub(crate) fn filter_efficiency(
    base: &Consume,
    amount: f32,
    build: &Building,
    delta: f32,
    liquids: &[Liquid],
    filter: impl Fn(&Liquid) -> bool,
) -> f32 {
    filter_efficiency_with_multiplier(
        amount,
        build,
        delta,
        liquids,
        filter,
        base.multiplier.get(build),
    )
}
pub(crate) fn filter_efficiency_with_multiplier(
    amount: f32,
    build: &Building,
    delta: f32,
    liquids: &[Liquid],
    filter: impl Fn(&Liquid) -> bool,
    multiplier: f32,
) -> f32 {
    let liquid = get_consumed(build, liquids, filter);
    let ed = build.edelta(delta);
    if ed <= 0.00000001 {
        return 0.0;
    }
    liquid.map_or(0.0, |id| {
        crate::arc::math::Mathf::min(
            build.liquids.as_ref().unwrap().get(id) / (amount * ed * multiplier),
            1.0,
        )
    })
}
