// Source: Consume objects retained by Block.consumeBuilder, initialized arrays,
// subclass fields and display callbacks all refer to the same Java object.
use super::{
    Consume, ConsumeItems, ConsumePower, Consumer, ConsumerContext, ConsumptionInputs,
    ConsumptionState,
};
use crate::{
    ContentId,
    type_::Item,
    world::{Block, Building, meta::Stats},
};
use std::{
    cell::{Ref, RefCell, RefMut},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub struct ConsumerRef(Rc<RefCell<Consumer>>);

impl PartialEq for ConsumerRef {
    fn eq(&self, other: &Self) -> bool {
        self.ptr_eq(other)
    }
}
impl Eq for ConsumerRef {}
impl std::hash::Hash for ConsumerRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.allocation_id(), state);
    }
}

impl ConsumerRef {
    pub fn new(consumer: Consumer) -> Self {
        Self(Rc::new(RefCell::new(consumer)))
    }
    pub fn borrow(&self) -> Ref<'_, Consumer> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, Consumer> {
        self.0.borrow_mut()
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
    pub(crate) fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
    pub(crate) fn reference_count(&self) -> usize {
        Rc::strong_count(&self.0)
    }
    pub fn base(&self) -> Ref<'_, Consume> {
        Ref::map(self.borrow(), Consumer::base)
    }
    pub fn base_mut(&self) -> RefMut<'_, Consume> {
        RefMut::map(self.borrow_mut(), Consumer::base_mut)
    }
    pub fn power(&self) -> Ref<'_, ConsumePower> {
        Ref::map(self.borrow(), |consumer| match consumer {
            Consumer::Power(power) => power,
            Consumer::PowerDynamic(power) => &power.power,
            _ => unreachable!("consPower is a ConsumePower reference"),
        })
    }
    pub fn power_mut(&self) -> RefMut<'_, ConsumePower> {
        RefMut::map(self.borrow_mut(), |consumer| match consumer {
            Consumer::Power(power) => power,
            Consumer::PowerDynamic(power) => &mut power.power,
            _ => unreachable!("consPower is a ConsumePower reference"),
        })
    }
    pub fn ignore(&self) -> bool {
        self.borrow().ignore()
    }
    pub fn is_power(&self) -> bool {
        self.borrow().is_power()
    }
    pub fn is_item_explode(&self) -> bool {
        matches!(&*self.borrow(), Consumer::ItemExplode(_))
    }
    pub(super) fn is_liquids_dynamic(&self) -> bool {
        matches!(&*self.borrow(), Consumer::LiquidsDynamic(_))
    }
    pub fn is_item_filter(&self) -> bool {
        self.borrow().is_item_filter()
    }
    pub fn is_liquid_filter(&self) -> bool {
        self.borrow().is_liquid_filter()
    }
    pub fn is_liquid_base(&self) -> bool {
        matches!(
            &*self.borrow(),
            Consumer::LandingPadLiquid(_)
                | Consumer::Liquid(_)
                | Consumer::LiquidFilter(_)
                | Consumer::TurretLiquidAmmo(_)
                | Consumer::LiquidFlammable(_)
                | Consumer::Coolant(_)
        )
    }
    pub fn apply(&self, block: &mut Block, content: ConsumerContext<'_>) {
        let consumer = self.borrow();
        // ConsumePower.apply installs this exact object, including a power
        // consumer supplied by direct assignment to the reflected builder.
        if consumer.is_power() {
            block.cons_power = Some(self.clone());
        }
        match &*consumer {
            Consumer::ItemFilter(c) => {
                let filter = c.filter;
                drop(consumer);
                super::consume_item_filter::apply_filter(block, content.items, filter);
            }
            Consumer::ItemEfficiency(c) => {
                let filter = c.filter.filter;
                drop(consumer);
                super::consume_item_filter::apply_filter(block, content.items, filter);
            }
            Consumer::LiquidFilter(c) => {
                let filter = c.filter;
                drop(consumer);
                super::consume_liquid_filter::apply_filter(block, content.liquids, filter);
            }
            _ => consumer.apply(block, content),
        }
    }
    pub fn accepts_item(&self, item: &Item) -> bool {
        // Custom predicates execute without holding their receiver's borrow.
        let predicate = {
            let consumer = self.borrow();
            match &*consumer {
                Consumer::ItemFilter(c) => c.filter,
                Consumer::ItemEfficiency(c) => c.filter.filter,
                _ => return consumer.accepts_item(item),
            }
        };
        predicate(item)
    }
    pub fn accepts_liquid(&self, liquid: &crate::type_::Liquid) -> bool {
        let predicate = {
            let consumer = self.borrow();
            match &*consumer {
                Consumer::LiquidFilter(c) => c.filter,
                Consumer::TurretLiquidAmmo(c) => return c.consumes(liquid),
                Consumer::LiquidFlammable(c) => return c.consumes(liquid),
                Consumer::Coolant(c) => return c.consumes(liquid),
                Consumer::Liquid(c) => return c.liquid == liquid.id,
                Consumer::LandingPadLiquid(c) => return c.liquid.liquid == liquid.id,
                Consumer::Liquids(c) => {
                    return c
                        .liquids
                        .borrow()
                        .iter()
                        .any(|s| s.borrow().liquid == liquid.id);
                }
                _ => return false,
            }
        };
        predicate(liquid)
    }
    pub fn consumed_item(&self, build: &Building, items: &[Item]) -> Option<ContentId> {
        if !self.is_item_filter() {
            return None;
        }
        super::consume_item_filter::get_consumed(build, items, |item| self.accepts_item(item))
    }
    pub fn consumed_liquid(
        &self,
        build: &Building,
        liquids: &[crate::type_::Liquid],
    ) -> Option<ContentId> {
        super::consume_liquid_filter::get_consumed(build, liquids, |liquid| {
            self.accepts_liquid(liquid)
        })
    }
    pub fn efficiency_multiplier(&self, build: &Building, content: ConsumerContext<'_>) -> f32 {
        if self.is_item_filter() {
            let consumed = self.consumed_item(build, content.items);
            if let Consumer::ItemList(consumer) = &*self.borrow() {
                return consumed
                    .and_then(|id| consumer.item_multipliers.get(&id).copied())
                    .unwrap_or(1.0);
            }
            let Some(id) = consumed else {
                return 0.0;
            };
            let item = &content.items[id as usize];
            return self.item_efficiency_multiplier(item);
        }
        if self.is_liquid_filter() {
            let Some(id) = self.consumed_liquid(build, content.liquids) else {
                return 0.0;
            };
            return match &*self.borrow() {
                Consumer::LiquidFlammable(_) => content.liquids[id as usize].flammability,
                _ => 1.0,
            };
        }
        1.0
    }
    pub(super) fn multiplier(&self, build: &Building) -> f32 {
        let multiplier = self.base().multiplier.clone();
        multiplier.get(build)
    }
    pub fn efficiency(
        &self,
        build: &Building,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
    ) -> f32 {
        self.efficiency_with_inputs(build, delta, state, content, &ConsumptionInputs::default())
    }
    pub(crate) fn efficiency_with_inputs(
        &self,
        build: &Building,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        inputs: &ConsumptionInputs,
    ) -> f32 {
        if self.is_item_explode() {
            return 1.0;
        }
        if matches!(
            &*self.borrow(),
            Consumer::TurretItemAmmo(_) | Consumer::TurretLiquidAmmo(_)
        ) {
            return self.borrow().efficiency(build, delta, state, content);
        }
        if self.is_item_filter() {
            return if state.trigger_valid || self.consumed_item(build, content.items).is_some() {
                1.0
            } else {
                0.0
            };
        }
        if self.is_liquid_filter() {
            let liquid = self.consumed_liquid(build, content.liquids);
            let ed = build.edelta(delta);
            if ed <= 0.00000001 {
                return 0.0;
            }
            let Some(liquid) = liquid else {
                return 0.0;
            };
            let available = build.liquids.as_ref().unwrap().get(liquid);
            let amount = match &*self.borrow() {
                Consumer::LiquidFilter(c) => c.amount,
                Consumer::LiquidFlammable(c) => c.amount,
                Consumer::Coolant(c) => c.amount,
                _ => unreachable!(),
            } * ed;
            let multiplier = inputs.multiplier(self, build);
            return crate::arc::math::Mathf::min(available / (amount * multiplier), 1.0);
        }
        let consumer = self.borrow();
        match &*consumer {
            Consumer::Items(_) | Consumer::ItemDynamic(_) => {
                if state.trigger_valid {
                    return 1.0;
                }
                let Some(items) = inputs.item_stacks(&consumer) else {
                    return 0.0;
                };
                drop(consumer);
                ConsumeItems::stack_efficiency(&items, build, inputs.multiplier(self, build))
            }
            Consumer::LiquidsDynamic(_) => {
                drop(consumer);
                inputs.liquid_efficiency(self, build, delta)
            }
            Consumer::Payloads(_) | Consumer::PayloadDynamic(_) => {
                drop(consumer);
                inputs.payload_efficiency(self, build)
            }
            Consumer::PayloadFilter(filter) if !filter.turret_ammo => {
                if inputs.payload_inventory.as_ref().is_some_and(|inventory| {
                    filter.fitting.iter().any(|content| inventory.contains(content))
                }) {
                    1.0
                } else {
                    0.0
                }
            }
            Consumer::Liquid(c) => {
                let ed = build.edelta(delta) * state.efficiency_scale;
                if ed <= 0.00000001 {
                    return 0.0;
                }
                let available = build.liquids.as_ref().unwrap().get(c.liquid);
                let amount = c.amount * ed;
                drop(consumer);
                let multiplier = inputs.multiplier(self, build);
                crate::arc::math::Mathf::min(available / (amount * multiplier), 1.0)
            }
            Consumer::Liquids(_) => {
                drop(consumer);
                // ConsumeLiquids reads its array after evaluating the multiplier.
                let multiplier = inputs.multiplier(self, build);
                let ed = build.edelta(delta) * state.efficiency_scale;
                if ed <= 0.00000001 {
                    return 0.0;
                }
                let consumer = self.borrow();
                let Consumer::Liquids(c) = &*consumer else {
                    unreachable!()
                };
                c.liquids.borrow().iter().fold(1.0, |min, stack| {
                    let stack = stack.borrow();
                    crate::arc::math::Mathf::min(
                        build.liquids.as_ref().unwrap().get(stack.liquid)
                            / (stack.amount * ed * multiplier),
                        min,
                    )
                })
            }
            _ => consumer.efficiency(build, delta, state, content),
        }
    }
    pub fn update(&self, build: &mut Building, delta: f32, content: ConsumerContext<'_>) {
        self.update_with_multiplier(build, delta, content, None);
    }
    pub fn update_with_multiplier(
        &self,
        build: &mut Building,
        delta: f32,
        content: ConsumerContext<'_>,
        multiplier: Option<f32>,
    ) {
        if let Consumer::TurretLiquidAmmo(filter) = &*self.borrow() {
            filter.update(build, delta, content.liquids);
            return;
        }
        if self.is_liquid_filter() {
            let Some(liquid) = self.consumed_liquid(build, content.liquids) else {
                return;
            };
            let amount = match &*self.borrow() {
                Consumer::LiquidFilter(c) => c.amount,
                Consumer::LiquidFlammable(c) => c.amount,
                Consumer::Coolant(c) => c.amount,
                _ => unreachable!(),
            } * build.edelta(delta);
            let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
            build
                .liquids
                .as_mut()
                .unwrap()
                .remove(liquid, amount * multiplier);
            return;
        }
        let consumer = self.borrow();
        match &*consumer {
            // World callbacks run in the canonical consumer pass, not while
            // this local-only update holds the consumer's RefCell borrow.
            Consumer::ItemExplode(_) => {
                unreachable!("ConsumeItemExplode updates through the canonical consumption pass")
            }
            Consumer::LandingPadLiquid(c) => {
                let liquid = c.liquid.liquid;
                let amount = c.liquid.amount * build.edelta(delta);
                drop(consumer);
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                build
                    .liquids
                    .as_mut()
                    .unwrap()
                    .remove(liquid, amount * multiplier);
            }
            Consumer::Liquid(c) => {
                let liquid = c.liquid;
                let amount = c.amount * build.edelta(delta);
                drop(consumer);
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                build
                    .liquids
                    .as_mut()
                    .unwrap()
                    .remove(liquid, amount * multiplier);
            }
            Consumer::Liquids(_) => {
                drop(consumer);
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                let consumer = self.borrow();
                let Consumer::Liquids(c) = &*consumer else {
                    unreachable!()
                };
                for stack in c.liquids.borrow().iter() {
                    let stack = stack.borrow();
                    let amount = stack.amount * build.edelta(delta) * multiplier;
                    build.liquids.as_mut().unwrap().remove(stack.liquid, amount);
                }
            }
            _ => {}
        }
    }
    pub fn trigger(&self, build: &mut Building, content: ConsumerContext<'_>) {
        self.trigger_with_inputs(build, content, &ConsumptionInputs::default());
    }
    pub(crate) fn trigger_with_inputs(
        &self,
        build: &mut Building,
        content: ConsumerContext<'_>,
        inputs: &ConsumptionInputs,
    ) {
        if self.is_item_explode() {
            return;
        }
        if self.is_item_filter() {
            if let Some(item) = self.consumed_item(build, content.items) {
                build.items.as_mut().unwrap().remove(item, 1);
            }
            return;
        }
        let consumer = self.borrow();
        match &*consumer {
            Consumer::Items(_) | Consumer::ItemDynamic(_) => {
                let items = inputs.item_stacks(&consumer);
                drop(consumer);
                if let Some(items) = items {
                    ConsumeItems::trigger_stacks(&items, build, |build| {
                        inputs.multiplier(self, build)
                    });
                }
            }
            Consumer::Payloads(_) | Consumer::PayloadDynamic(_) => {
                drop(consumer);
                inputs.trigger_payloads(self, build);
            }
            Consumer::PayloadFilter(filter) => {
                if let Some(mut inventory) = inputs.payload_inventory.clone()
                    && let Some(content) = filter
                        .fitting
                        .iter()
                        .find(|content| inventory.contains(content))
                {
                    inventory.remove_one(content.clone());
                }
            }
            _ => {}
        }
    }
    fn item_efficiency_multiplier(&self, item: &Item) -> f32 {
        match &*self.borrow() {
            Consumer::ItemFlammable(_) => item.flammability,
            Consumer::ItemExplosive(_) => item.explosiveness,
            Consumer::ItemRadioactive(_) => item.radioactivity,
            Consumer::ItemCharged(c) => c.item_efficiency_multiplier(item),
            _ => 1.0,
        }
    }
    pub(crate) fn item_efficiency_stat(&self, item: &Item) -> (f32, f32) {
        let consumer = self.borrow();
        let durations = match &*consumer {
            Consumer::ItemEfficiency(c) => &c.item_duration_multipliers,
            Consumer::ItemFlammable(c) => &c.item_duration_multipliers,
            Consumer::ItemExplosive(c) => &c.item_duration_multipliers,
            Consumer::ItemRadioactive(c) => &c.item_duration_multipliers,
            Consumer::ItemCharged(c) => &c.item_duration_multipliers,
            _ => unreachable!(),
        };
        let duration = durations
            .as_ref()
            .and_then(|map| map.get(&item.id).copied())
            .unwrap_or(1.0);
        (self.item_efficiency_multiplier(item), duration)
    }

    pub fn display(&self, stats: &mut Stats, _content: ConsumerContext<'_>) {
        use crate::world::meta::{Stat, StatUnit, StatValue, stat_values};
        let consumer = self.borrow();
        let stat = if consumer.base().booster {
            Stat::BOOSTER
        } else {
            Stat::INPUT
        };
        match &*consumer {
            Consumer::LandingPadLiquid(c) => c.display(stats),
            Consumer::Power(c) => {
                if c.buffered {
                    stats.add_value(Stat::POWER_CAPACITY, c.capacity);
                } else if c.usage > 0.0 {
                    stats.add_number(Stat::POWER_USE, c.usage * 60.0, StatUnit::POWER_SECOND);
                }
            }
            Consumer::PowerDynamic(c) => {
                if c.displayed_power_usage != 0.0 {
                    stats.add_number(
                        Stat::POWER_USE,
                        c.displayed_power_usage * 60.0,
                        StatUnit::POWER_SECOND,
                    );
                }
            }
            Consumer::TurretItemAmmo(_)
            | Consumer::TurretLiquidAmmo(_)
            | Consumer::ItemDynamic(_)
            | Consumer::LiquidsDynamic(_)
            | Consumer::PayloadDynamic(_) => {}
            Consumer::PayloadFilter(c) => {
                if !c.turret_ammo {
                    stats.add(stat, StatValue::PayloadList {
                        entries: c.fitting.clone(),
                    });
                }
            }
            Consumer::Payloads(c) => {
                for stack in c.payloads.borrow().iter() {
                    stats.add(Stat::INPUT, StatValue::RequiredPayload {
                        stack: stack.clone(),
                    });
                }
            }
            Consumer::Items(c) => stats.add(
                stat,
                stat_values::required_items(
                    c.items.clone(),
                    true,
                    if stats.time_period < 0.0 {
                        None
                    } else {
                        Some(stats.time_period)
                    },
                ),
            ),
            Consumer::Liquid(c) => stats.add_liquid(stat, c.liquid, c.amount * 60.0, true),
            Consumer::Liquids(c) => stats.add(
                stat,
                stat_values::required_liquids(1.0, true, c.liquids.clone()),
            ),
            Consumer::ItemExplode(c) => c.display(stats),
            Consumer::ItemFilter(_) | Consumer::ItemList(_) => stats.add(
                stat,
                StatValue::ItemFilter {
                    consumer: self.clone(),
                    time_period: stats.time_period,
                },
            ),
            Consumer::ItemEfficiency(_)
            | Consumer::ItemFlammable(_)
            | Consumer::ItemExplosive(_)
            | Consumer::ItemRadioactive(_)
            | Consumer::ItemCharged(_) => stats.add(
                stat,
                StatValue::ItemEfficiency {
                    consumer: self.clone(),
                    time_period: stats.time_period,
                },
            ),
            Consumer::LiquidFilter(c) => stats.add(
                stat,
                StatValue::LiquidFilter {
                    consumer: self.clone(),
                    amount: c.amount * 60.0,
                },
            ),
            Consumer::Coolant(c) => stats.add(
                stat,
                StatValue::LiquidFilter {
                    consumer: self.clone(),
                    amount: c.amount * 60.0,
                },
            ),
            Consumer::LiquidFlammable(c) => stats.add(
                stat,
                StatValue::LiquidEfficiency {
                    consumer: self.clone(),
                    amount: c.amount * 60.0,
                },
            ),
        }
    }
}

impl From<Consumer> for ConsumerRef {
    fn from(consumer: Consumer) -> Self {
        Self::new(consumer)
    }
}
