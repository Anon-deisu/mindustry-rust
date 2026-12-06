// Source: Consume objects retained by Block.consumeBuilder, initialized arrays,
// subclass fields and display callbacks all refer to the same Java object.
use super::{Consume, ConsumeItems, ConsumePower, Consumer, ConsumerContext, ConsumptionState};
use crate::{ContentId, type_::Item, world::{Block, Building, meta::Stats}};
use std::{cell::{Ref, RefCell, RefMut}, rc::Rc};

#[derive(Clone, Debug)]
pub struct ConsumerRef(Rc<RefCell<Consumer>>);

impl PartialEq for ConsumerRef {
    fn eq(&self, other: &Self) -> bool { self.ptr_eq(other) }
}
impl Eq for ConsumerRef {}
impl std::hash::Hash for ConsumerRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.allocation_id(), state);
    }
}

impl ConsumerRef {
    pub fn new(consumer: Consumer) -> Self { Self(Rc::new(RefCell::new(consumer))) }
    pub fn borrow(&self) -> Ref<'_, Consumer> { self.0.borrow() }
    pub fn borrow_mut(&self) -> RefMut<'_, Consumer> { self.0.borrow_mut() }
    pub fn ptr_eq(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
    pub(crate) fn allocation_id(&self) -> usize { Rc::as_ptr(&self.0) as usize }
    pub(crate) fn reference_count(&self) -> usize { Rc::strong_count(&self.0) }
    pub fn base(&self) -> Ref<'_, Consume> { Ref::map(self.borrow(), Consumer::base) }
    pub fn base_mut(&self) -> RefMut<'_, Consume> { RefMut::map(self.borrow_mut(), Consumer::base_mut) }
    pub fn power(&self) -> Ref<'_, ConsumePower> {
        Ref::map(self.borrow(), |consumer| match consumer {
            Consumer::Power(power) => power,
            Consumer::PowerCondition(condition) => &condition.power,
            _ => unreachable!("consPower is a ConsumePower reference"),
        })
    }
    pub fn power_mut(&self) -> RefMut<'_, ConsumePower> {
        RefMut::map(self.borrow_mut(), |consumer| match consumer {
            Consumer::Power(power) => power,
            Consumer::PowerCondition(condition) => &mut condition.power,
            _ => unreachable!("consPower is a ConsumePower reference"),
        })
    }
    pub fn requested_power(&self, build: &Building, should_consume: bool) -> f32 {
        self.requested_power_with_inputs(build, should_consume, &super::consume_power_condition::PowerConditionInputs::None)
    }
    pub fn requested_power_with_inputs(&self, build: &Building, should_consume: bool, inputs: &super::consume_power_condition::PowerConditionInputs<'_>) -> f32 {
        let predicate = {
            let consumer = self.borrow();
            match &*consumer {
                Consumer::PowerCondition(condition) => condition.consume.clone(),
                Consumer::Power(power) => return power.requested_power(build, should_consume),
                _ => unreachable!("requestedPower uses consPower"),
            }
        };
        super::ConsumePowerCondition::requested_power(build, inputs, predicate.as_ref(), || self.power().usage)
    }
    /// UnitAssembler.shouldConsume invokes its retained consPayload/consItem
    /// objects, including after either object is removed from Block.consumers.
    pub fn requirement_efficiency(&self, build: &Building, inputs: &super::ConsumptionInputs<'_>) -> f32 {
        let consumer = self.borrow();
        match &*consumer {
            Consumer::ItemDynamic(c) => {
                let callback = c.items.clone(); drop(consumer);
                super::ConsumeItemDynamic::efficiency(build, inputs, callback.as_ref(), false,
                    |build| inputs.multiplier(build).unwrap_or_else(|| self.multiplier(build)))
            }
            Consumer::PayloadDynamic(_) => {
                drop(consumer);
                let multiplier = inputs.multiplier(build).unwrap_or_else(|| self.multiplier(build));
                let callback = match &*self.borrow() { Consumer::PayloadDynamic(c) => c.payloads.clone(), _ => unreachable!() };
                let array = callback.get(build, inputs);
                super::consume_payload_dynamic::efficiency_requirements(&array, || inputs.payload_inventory_optional(), multiplier)
            }
            _ => unreachable!("UnitAssembler retains its original dynamic requirement consumers"),
        }
    }
    pub fn efficiency_with_inputs(&self, build: &Building, delta: f32, state: ConsumptionState, content: ConsumerContext<'_>, inputs: &super::ConsumptionInputs<'_>) -> f32 {
        self.efficiency_resolved(build, delta, state, content, inputs, None)
    }
    pub fn efficiency_with_multiplier(&self, build: &Building, delta: f32, state: ConsumptionState, content: ConsumerContext<'_>, multiplier: Option<f32>) -> f32 {
        self.efficiency_resolved(build, delta, state, content, &super::ConsumptionInputs::default(), multiplier)
    }
    fn efficiency_resolved(&self, build: &Building, delta: f32, state: ConsumptionState, content: ConsumerContext<'_>, inputs: &super::ConsumptionInputs<'_>, explicit: Option<f32>) -> f32 {
        let consumer = self.borrow();
        match &*consumer {
            Consumer::ItemDynamic(c) => {
                let callback = c.items.clone(); drop(consumer);
                super::ConsumeItemDynamic::efficiency(build, inputs, callback.as_ref(), state.trigger_valid,
                    |build| explicit.or_else(|| inputs.multiplier(build)).unwrap_or_else(|| self.multiplier(build)))
            }
            Consumer::LiquidsDynamic(c) => {
                let callback = c.liquids.clone(); drop(consumer);
                super::ConsumeLiquidsDynamic::efficiency(build, inputs, callback.as_ref(), delta,
                    |build| explicit.or_else(|| inputs.multiplier(build)).unwrap_or_else(|| self.multiplier(build)))
            }
            Consumer::PayloadDynamic(_) => {
                drop(consumer);
                let multiplier = explicit.or_else(|| inputs.multiplier(build)).unwrap_or_else(|| self.multiplier(build));
                let callback = match &*self.borrow() { Consumer::PayloadDynamic(c) => c.payloads.clone(), _ => unreachable!() };
                let array = callback.get(build, inputs);
                super::consume_payload_dynamic::efficiency_requirements(&array, || inputs.payload_inventory_optional(), multiplier)
            }
            Consumer::Payloads(_) => {
                drop(consumer);
                let multiplier = explicit.or_else(|| inputs.multiplier(build)).unwrap_or_else(|| self.multiplier(build));
                let array = match &*self.borrow() { Consumer::Payloads(c) => c.payloads.clone(), _ => unreachable!() };
                super::consume_payload_dynamic::efficiency_requirements(&array, || inputs.payload_inventory_optional(), multiplier)
            }
            Consumer::PayloadFilter(c) => c.efficiency(|| inputs.payload_inventory_optional()),
            _ => { drop(consumer); self.efficiency_static_with_multiplier(build, delta, state, content, explicit.or_else(|| inputs.multiplier(build))) }
        }
    }
    pub fn update_with_inputs(&self, build: &mut Building, delta: f32, content: ConsumerContext<'_>, inputs: &super::ConsumptionInputs<'_>) {
        self.update_resolved(build, delta, content, inputs, None)
    }
    pub fn update_with_multiplier(&self, build: &mut Building, delta: f32, content: ConsumerContext<'_>, multiplier: Option<f32>) {
        self.update_resolved(build, delta, content, &super::ConsumptionInputs::default(), multiplier)
    }
    fn update_resolved(&self, build: &mut Building, delta: f32, content: ConsumerContext<'_>, inputs: &super::ConsumptionInputs<'_>, explicit: Option<f32>) {
        let consumer = self.borrow();
        if let Consumer::LiquidsDynamic(c) = &*consumer {
            let callback = c.liquids.clone(); drop(consumer);
            super::ConsumeLiquidsDynamic::update(build, inputs, callback.as_ref(), delta,
                |build| explicit.or_else(|| inputs.multiplier(build)).unwrap_or_else(|| self.multiplier(build)));
        } else {
            drop(consumer);
            self.update_static_with_multiplier(build, delta, content, explicit.or_else(|| inputs.multiplier(build)));
        }
    }
    pub fn trigger_with_inputs(&self, build: &mut Building, content: ConsumerContext<'_>, inputs: &super::ConsumptionInputs<'_>) {
        self.trigger_resolved(build, content, inputs, None)
    }
    pub fn trigger_with_multiplier(&self, build: &mut Building, content: ConsumerContext<'_>, multiplier: Option<f32>) {
        self.trigger_resolved(build, content, &super::ConsumptionInputs::default(), multiplier)
    }
    fn trigger_resolved(&self, build: &mut Building, content: ConsumerContext<'_>, inputs: &super::ConsumptionInputs<'_>, explicit: Option<f32>) {
        let consumer = self.borrow();
        match &*consumer {
            Consumer::ItemDynamic(c) => {
                let callback = c.items.clone(); drop(consumer);
                super::ConsumeItemDynamic::trigger(build, inputs, callback.as_ref(),
                    |build| explicit.or_else(|| inputs.multiplier(build)).unwrap_or_else(|| self.multiplier(build)));
            }
            Consumer::PayloadDynamic(_) => {
                drop(consumer);
                let multiplier = explicit.or_else(|| inputs.multiplier(build)).unwrap_or_else(|| self.multiplier(build));
                let callback = match &*self.borrow() { Consumer::PayloadDynamic(c) => c.payloads.clone(), _ => unreachable!() };
                let array = callback.get(build, inputs);
                super::consume_payload_dynamic::trigger_requirements(&array, || inputs.payload_inventory_optional(), multiplier);
            }
            Consumer::Payloads(_) => {
                drop(consumer);
                let multiplier = explicit.or_else(|| inputs.multiplier(build)).unwrap_or_else(|| self.multiplier(build));
                let array = match &*self.borrow() { Consumer::Payloads(c) => c.payloads.clone(), _ => unreachable!() };
                super::consume_payload_dynamic::trigger_requirements(&array, || inputs.payload_inventory_optional(), multiplier);
            }
            Consumer::PayloadFilter(c) => c.trigger(|| inputs.payload_inventory_optional()),
            _ => { drop(consumer); self.trigger_static_with_multiplier(build, content, explicit.or_else(|| inputs.multiplier(build))); }
        }
    }
    pub fn ignore(&self) -> bool { self.borrow().ignore() }
    pub fn is_power(&self) -> bool { self.borrow().is_power() }
    pub fn is_item_explode(&self) -> bool { matches!(&*self.borrow(), Consumer::ItemExplode(_)) }
    pub fn is_item_filter(&self) -> bool { self.borrow().is_item_filter() }
    pub fn is_liquid_filter(&self) -> bool { self.borrow().is_liquid_filter() }
    /// Source: core/src/mindustry/world/consumers/ConsumeLiquidBase.java
    pub fn is_liquid_base(&self) -> bool {
        matches!(&*self.borrow(), Consumer::LandingPadLiquid(_) | Consumer::Liquid(_)
            | Consumer::LiquidFilter(_) | Consumer::LiquidFlammable(_) | Consumer::Coolant(_))
    }
    pub fn apply(&self, block: &mut Block, content: ConsumerContext<'_>) {
        let consumer = self.borrow();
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
                Consumer::LiquidFlammable(c) => return c.consumes(liquid),
                Consumer::Coolant(c) => return c.consumes(liquid),
                Consumer::Liquid(c) => return c.liquid.as_ref() == Some(&liquid.reference()),
                Consumer::LandingPadLiquid(c) => return c.liquid.liquid.as_ref() == Some(&liquid.reference()),
                Consumer::Liquids(c) => return c.liquids.borrow().iter().any(|s| s.borrow().liquid == liquid.reference()),
                _ => return false,
            }
        };
        predicate(liquid)
    }
    pub fn consumed_item(&self, build: &Building, items: &crate::type_::ItemStore) -> Option<crate::ctype::ContentRef> {
        if !self.is_item_filter() { return None; }
        super::consume_item_filter::get_consumed(build, items, |item| self.accepts_item(item))
    }
    pub fn consumed_liquid(&self, build: &Building, liquids: &crate::type_::LiquidStore) -> Option<crate::type_::LiquidRef> {
        super::consume_liquid_filter::get_consumed(build, liquids, |liquid| self.accepts_liquid(liquid))
    }
    pub fn efficiency_multiplier(&self, build: &Building, content: ConsumerContext<'_>) -> f32 {
        if self.is_item_filter() {
            let consumed = self.consumed_item(build, content.items);
            if let Consumer::ItemList(consumer) = &*self.borrow() {
                return consumed.and_then(|id| consumer.item_multipliers.borrow().get(&id).copied()).unwrap_or(1.0);
            }
            let Some(id) = consumed else { return 0.0; };
            let item = content.items.resolve(&id);
            return match &*self.borrow() {
                Consumer::ItemFlammable(_) => item.flammability,
                Consumer::ItemExplosive(_) => item.explosiveness,
                Consumer::ItemRadioactive(_) => item.radioactivity,
                Consumer::ItemCharged(_) => item.charge,
                _ => 1.0,
            };
        }
        if self.is_liquid_filter() {
            let Some(id) = self.consumed_liquid(build, content.liquids) else { return 0.0; };
            return match &*self.borrow() {
                Consumer::LiquidFlammable(_) => content.liquids.resolve(&id).flammability,
                _ => 1.0,
            };
        }
        1.0
    }
    fn multiplier(&self, build: &Building) -> f32 {
        let multiplier = self.base().multiplier.clone();
        multiplier.get(build)
    }
    pub fn efficiency(&self, build: &Building, delta: f32, state: ConsumptionState, content: ConsumerContext<'_>) -> f32 {
        self.efficiency_with_multiplier(build, delta, state, content, None)
    }
    fn efficiency_static_with_multiplier(&self, build: &Building, delta: f32, state: ConsumptionState, content: ConsumerContext<'_>, multiplier: Option<f32>) -> f32 {
        if self.is_item_explode() { return 1.0; }
        if self.is_item_filter() {
            return if state.trigger_valid || self.consumed_item(build, content.items).is_some() { 1.0 } else { 0.0 };
        }
        if self.is_liquid_filter() {
            let liquid = self.consumed_liquid(build, content.liquids);
            let ed = build.edelta(delta);
            if ed <= 0.00000001 { return 0.0; }
            let Some(liquid) = liquid else { return 0.0; };
            let available = build.liquids.as_ref().unwrap().get(&liquid);
            let amount = match &*self.borrow() {
                Consumer::LiquidFilter(c) => c.amount,
                Consumer::LiquidFlammable(c) => c.amount,
                Consumer::Coolant(c) => c.amount,
                _ => unreachable!(),
            } * ed;
            let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
            return crate::arc::math::Mathf::min(available / (amount * multiplier), 1.0);
        }
        let consumer = self.borrow();
        match &*consumer {
            Consumer::Items(c) => {
                if state.trigger_valid { return 1.0; }
                let items = c.items.clone();
                drop(consumer);
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                if items.iter().all(|stack| {
                            let stack = stack.borrow();
                    let inventory = build.items.as_ref().unwrap();
                    (stack.item.as_ref().unwrap().id() as usize) < inventory.length()
                        && inventory.has_amount(stack.item.as_ref().unwrap(), ConsumeItems::required_amount(stack.amount, multiplier))
                }) { 1.0 } else { 0.0 }
            }
            Consumer::Liquid(c) => {
                let ed = build.edelta(delta) * state.efficiency_scale;
                if ed <= 0.00000001 { return 0.0; }
                let available = build.liquids.as_ref().unwrap().get(c.liquid.as_ref().unwrap());
                let amount = c.amount * ed;
                drop(consumer);
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                crate::arc::math::Mathf::min(available / (amount * multiplier), 1.0)
            }
            Consumer::Liquids(_) => {
                drop(consumer);
                // ConsumeLiquids reads its array after evaluating the multiplier.
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                let ed = build.edelta(delta) * state.efficiency_scale;
                if ed <= 0.00000001 { return 0.0; }
                let consumer = self.borrow();
                let Consumer::Liquids(c) = &*consumer else { unreachable!() };
                c.liquids.borrow().iter().fold(1.0, |min, stack| {
                    let stack = stack.borrow();
                    crate::arc::math::Mathf::min(
                        build.liquids.as_ref().unwrap().get(&stack.liquid)
                            / (stack.amount * ed * multiplier), min,
                    )
                })
            }
            _ => consumer.efficiency(build, delta, state, content),
        }
    }
    pub fn update(&self, build: &mut Building, delta: f32, content: ConsumerContext<'_>) {
        self.update_with_multiplier(build, delta, content, None);
    }
    fn update_static_with_multiplier(&self, build: &mut Building, delta: f32, content: ConsumerContext<'_>, multiplier: Option<f32>) {
        if self.is_liquid_filter() {
            let Some(liquid) = self.consumed_liquid(build, content.liquids) else { return; };
            let amount = match &*self.borrow() {
                Consumer::LiquidFilter(c) => c.amount,
                Consumer::LiquidFlammable(c) => c.amount,
                Consumer::Coolant(c) => c.amount,
                _ => unreachable!(),
            } * build.edelta(delta);
            let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
            build.liquids.as_mut().unwrap().remove(&liquid, amount * multiplier);
            return;
        }
        let consumer = self.borrow();
        match &*consumer {
            // World callbacks run in the canonical consumer pass, not while
            // this local-only update holds the consumer's RefCell borrow.
            Consumer::ItemExplode(_) => unreachable!("ConsumeItemExplode updates through the canonical consumption pass"),
            Consumer::LandingPadLiquid(c) => {
                let liquid = c.liquid.liquid.as_ref().unwrap().clone();
                let amount = c.liquid.amount * build.edelta(delta);
                drop(consumer);
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                build.liquids.as_mut().unwrap().remove(&liquid, amount * multiplier);
            }
            Consumer::Liquid(c) => {
                let liquid = c.liquid.as_ref().unwrap().clone();
                let amount = c.amount * build.edelta(delta);
                drop(consumer);
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                build.liquids.as_mut().unwrap().remove(&liquid, amount * multiplier);
            }
            Consumer::Liquids(_) => {
                drop(consumer);
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                let consumer = self.borrow();
                let Consumer::Liquids(c) = &*consumer else { unreachable!() };
                for stack in c.liquids.borrow().iter() {
                    let stack = stack.borrow();
                    let amount = stack.amount * build.edelta(delta) * multiplier;
                    build.liquids.as_mut().unwrap().remove(&stack.liquid, amount);
                }
            }
            _ => {}
        }
    }
    pub fn trigger(&self, build: &mut Building, content: ConsumerContext<'_>) {
        self.trigger_with_multiplier(build, content, None);
    }
    fn trigger_static_with_multiplier(&self, build: &mut Building, content: ConsumerContext<'_>, multiplier: Option<f32>) {
        if self.is_item_explode() { return; }
        if self.is_item_filter() {
            if let Some(item) = self.consumed_item(build, content.items) {
                build.items.as_mut().unwrap().remove(&item, 1);
            }
        } else if matches!(&*self.borrow(), Consumer::Items(_)) {
            let items = {
                let consumer = self.borrow();
                let Consumer::Items(c) = &*consumer else { unreachable!() };
                c.items.clone()
            };
            let length = items.len();
            for index in 0..length {
                let reference = items.get(index).unwrap();
                let (item, amount) = {
                    let stack = reference.borrow();
                    (stack.item.clone().unwrap(), stack.amount)
                };
                let multiplier = multiplier.unwrap_or_else(|| self.multiplier(build));
                build.items.as_mut().unwrap().remove(&item, ConsumeItems::required_amount(amount, multiplier));
            }
        }
    }
    pub fn display(&self, stats: &mut Stats, content: ConsumerContext<'_>) {
        use crate::world::meta::{Stat, StatValue, stat_values};
        let consumer = self.borrow();
        let stat = if consumer.base().booster { Stat::BOOSTER } else { Stat::INPUT };
        match &*consumer {
            Consumer::ItemFilter(c) => {
                let filter = c.filter;
                drop(consumer);
                let stacks = content.items.iter().filter(|item| filter(item))
                    .map(|item| crate::type_::ItemStackRef::from_item(item.reference(), 1)).collect();
                stats.add(stat, StatValue::Items {
                    stacks: crate::type_::ItemStackArrayRef::from_stacks(stacks),
                    display_name: true,
                    time_period: (stats.time_period >= 0.0).then_some(stats.time_period),
                });
            }
            Consumer::ItemEfficiency(c) => {
                let filter = c.filter.filter;
                drop(consumer);
                let entries = content.items.iter().filter(|item| filter(item)).map(|item| {
                    let consumer = self.borrow();
                    let Consumer::ItemEfficiency(c) = &*consumer else { unreachable!() };
                    let duration = c.item_duration_multipliers.as_ref()
                        .and_then(|durations| durations.borrow().get(&item.reference()).copied()).unwrap_or(1.0);
                    (item.reference(), 1.0, duration)
                }).collect();
                stats.add(stat, StatValue::ItemEfficiency { entries, time_period: stats.time_period });
            }
            Consumer::LiquidFilter(c) => {
                let amount = c.amount * 60.0;
                let filter = c.filter;
                drop(consumer);
                let values = content.liquids.iter().filter(|liquid| filter(liquid))
                    .map(|liquid| stat_values::liquid(liquid.reference(), amount, true)).collect();
                stats.add(stat, StatValue::Sequence(values));
            }
            _ => consumer.display(stats, content),
        }
    }
}

impl From<Consumer> for ConsumerRef {
    fn from(consumer: Consumer) -> Self { Self::new(consumer) }
}
