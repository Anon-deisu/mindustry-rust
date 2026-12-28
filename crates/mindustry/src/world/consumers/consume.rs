// Source: core/src/mindustry/world/consumers/Consume.java
use super::{
    ConsumeCoolant, ConsumeItemCharged, ConsumeItemDynamic, ConsumeItemEfficiency,
    ConsumeItemExplode, ConsumeItemExplosive, ConsumeItemFilter, ConsumeItemFlammable,
    ConsumeItemList, ConsumeItemRadioactive, ConsumeItems, ConsumeLiquid, ConsumeLiquidFilter,
    ConsumeLiquidFlammable, ConsumeLiquids, ConsumeLiquidsDynamic, ConsumePayloadDynamic,
    ConsumePayloadFilter, ConsumePayloads, ConsumePower, ConsumePowerDynamic, LandingPadLiquid,
};
use crate::world::{Block, Building};
use crate::{
    ContentId,
    type_::{Item, Liquid},
};

#[derive(Clone, Debug)]
pub enum ConsumeMultiplier {
    Function(fn(&Building) -> f32),
    Constant(f32),
}
impl ConsumeMultiplier {
    pub fn get(&self, build: &Building) -> f32 {
        match self {
            Self::Function(function) => function(build),
            Self::Constant(value) => *value,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Consume {
    pub optional: bool,
    pub booster: bool,
    pub update: bool,
    pub multiplier: ConsumeMultiplier,
}
impl Default for Consume {
    fn default() -> Self {
        Self {
            optional: false,
            booster: false,
            update: true,
            multiplier: ConsumeMultiplier::Constant(1.0),
        }
    }
}
impl Consume {
    pub fn optional(mut self, optional: bool, boost: bool) -> Self {
        self.optional = optional;
        self.booster = boost;
        self
    }
    pub fn boost(self) -> Self {
        self.optional(true, true)
    }
    pub fn update(mut self, update: bool) -> Self {
        self.update = update;
        self
    }
}

/// Virtual building predicates are supplied by the concrete building update.
#[derive(Clone, Copy, Debug)]
pub struct ConsumptionState {
    pub should_consume: bool,
    pub production_valid: bool,
    pub trigger_valid: bool,
    pub efficiency_scale: f32,
    pub cheating: bool,
    /// Anonymous item/payload filters read the concrete turret's own magazine.
    pub turret_ammo_ready: bool,
}
#[derive(Clone, Copy)]
pub struct ConsumerContext<'a> {
    pub items: &'a [Item],
    pub liquids: &'a [Liquid],
}
impl ConsumptionState {
    pub fn base(build: &Building) -> Self {
        Self {
            should_consume: build.enabled,
            production_valid: true,
            trigger_valid: false,
            efficiency_scale: 1.0,
            cheating: false,
            turret_ammo_ready: false,
        }
    }
}

#[derive(Debug)]
pub enum Consumer {
    LandingPadLiquid(LandingPadLiquid),
    Power(ConsumePower),
    PowerDynamic(ConsumePowerDynamic),
    Items(ConsumeItems),
    ItemDynamic(ConsumeItemDynamic),
    Liquid(ConsumeLiquid),
    Liquids(ConsumeLiquids),
    LiquidsDynamic(ConsumeLiquidsDynamic),
    PayloadDynamic(ConsumePayloadDynamic),
    Payloads(ConsumePayloads),
    PayloadFilter(ConsumePayloadFilter),
    ItemFilter(ConsumeItemFilter),
    TurretItemAmmo(super::TurretItemAmmo),
    ItemEfficiency(ConsumeItemEfficiency),
    ItemExplode(ConsumeItemExplode),
    ItemFlammable(ConsumeItemFlammable),
    ItemExplosive(ConsumeItemExplosive),
    ItemRadioactive(ConsumeItemRadioactive),
    ItemCharged(ConsumeItemCharged),
    ItemList(ConsumeItemList),
    LiquidFilter(ConsumeLiquidFilter),
    TurretLiquidAmmo(super::TurretLiquidAmmo),
    LiquidFlammable(ConsumeLiquidFlammable),
    Coolant(ConsumeCoolant),
}
impl Consumer {
    pub fn efficiency_with_multiplier(
        &self,
        build: &Building,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
        multiplier: Option<f32>,
    ) -> f32 {
        let Some(multiplier) = multiplier else {
            return self.efficiency(build, delta, state, content);
        };
        use super::consume_liquid_filter::filter_efficiency_with_multiplier;
        match self {
            Self::Items(c) => c.efficiency_with_multiplier(build, state.trigger_valid, multiplier),
            Self::Liquid(c) => {
                c.efficiency_with_multiplier(build, delta, state.efficiency_scale, multiplier)
            }
            Self::Liquids(c) => {
                c.efficiency_with_multiplier(build, delta, state.efficiency_scale, multiplier)
            }
            Self::LiquidFilter(c) => filter_efficiency_with_multiplier(
                c.amount,
                build,
                delta,
                content.liquids,
                c.filter,
                multiplier,
            ),
            Self::LiquidFlammable(c) => filter_efficiency_with_multiplier(
                c.amount,
                build,
                delta,
                content.liquids,
                |liquid| c.consumes(liquid),
                multiplier,
            ),
            Self::Coolant(c) => filter_efficiency_with_multiplier(
                c.amount,
                build,
                delta,
                content.liquids,
                |liquid| c.consumes(liquid),
                multiplier,
            ),
            _ => self.efficiency(build, delta, state, content),
        }
    }
    pub fn update_with_multiplier(
        &self,
        build: &mut Building,
        delta: f32,
        content: ConsumerContext<'_>,
        multiplier: Option<f32>,
    ) {
        let Some(multiplier) = multiplier else {
            self.update(build, delta, content);
            return;
        };
        use super::consume_liquid_filter::update_filter_with_multiplier;
        match self {
            Self::LandingPadLiquid(c) => c.liquid.update_with_multiplier(build, delta, multiplier),
            Self::Liquid(c) => c.update_with_multiplier(build, delta, multiplier),
            Self::Liquids(c) => c.update_with_multiplier(build, delta, multiplier),
            Self::LiquidFilter(c) => update_filter_with_multiplier(
                c.amount,
                build,
                delta,
                content.liquids,
                c.filter,
                multiplier,
            ),
            Self::LiquidFlammable(c) => update_filter_with_multiplier(
                c.amount,
                build,
                delta,
                content.liquids,
                |liquid| c.consumes(liquid),
                multiplier,
            ),
            Self::Coolant(c) => update_filter_with_multiplier(
                c.amount,
                build,
                delta,
                content.liquids,
                |liquid| c.consumes(liquid),
                multiplier,
            ),
            _ => self.update(build, delta, content),
        }
    }
    pub fn trigger_with_multiplier(
        &self,
        build: &mut Building,
        content: ConsumerContext<'_>,
        multiplier: Option<f32>,
    ) {
        match (self, multiplier) {
            (Self::Items(consumer), Some(multiplier)) => {
                consumer.trigger_with_multiplier(build, multiplier)
            }
            _ => self.trigger(build, content),
        }
    }
    pub fn display(&self, stats: &mut crate::world::meta::Stats, content: ConsumerContext<'_>) {
        use crate::world::meta::{Stat, StatUnit, StatValue, stat_values};
        let stat = if self.base().booster {
            Stat::BOOSTER
        } else {
            Stat::INPUT
        };
        match self {
            Self::LandingPadLiquid(c) => c.display(stats),
            Self::Power(c) => {
                if c.buffered {
                    stats.add_value(Stat::POWER_CAPACITY, c.capacity);
                } else if c.usage > 0.0 {
                    stats.add_number(Stat::POWER_USE, c.usage * 60.0, StatUnit::POWER_SECOND);
                }
            }
            Self::PowerDynamic(c) => {
                if c.displayed_power_usage != 0.0 {
                    stats.add_number(
                        Stat::POWER_USE,
                        c.displayed_power_usage * 60.0,
                        StatUnit::POWER_SECOND,
                    );
                }
            }
            Self::TurretItemAmmo(_)
            | Self::TurretLiquidAmmo(_)
            | Self::ItemDynamic(_)
            | Self::LiquidsDynamic(_)
            | Self::PayloadDynamic(_)
            | Self::Payloads(_)
            | Self::PayloadFilter(_) => {}
            Self::Items(c) => stats.add(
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
            Self::Liquid(c) => stats.add_liquid(stat, c.liquid, c.amount * 60.0, true),
            Self::Liquids(c) => stats.add(
                stat,
                stat_values::required_liquids(1.0, true, c.liquids.clone()),
            ),
            Self::ItemEfficiency(c) => c.display(stats, content.items),
            Self::ItemExplode(c) => c.display(stats),
            Self::ItemFlammable(c) => c.display(stats, content.items),
            Self::ItemExplosive(c) => c.display(stats, content.items),
            Self::ItemRadioactive(c) => c.display(stats, content.items),
            Self::ItemFilter(_) => {
                let stacks = content
                    .items
                    .iter()
                    .filter(|item| self.accepts_item(item))
                    .map(|item| crate::type_::ItemStack {
                        item: item.id,
                        amount: 1,
                    })
                    .collect();
                stats.add(
                    stat,
                    StatValue::Items {
                        stacks,
                        display_name: true,
                        time_period: (stats.time_period >= 0.0).then_some(stats.time_period),
                    },
                );
            }
            Self::ItemList(c) => stats.add(
                stat,
                StatValue::ItemFilter {
                    items: content
                        .items
                        .iter()
                        .filter(|item| c.consumes(item))
                        .map(|item| item.id)
                        .collect(),
                    time_period: stats.time_period,
                },
            ),
            Self::ItemCharged(c) => stats.add(
                stat,
                StatValue::ItemEfficiency {
                    entries: content
                        .items
                        .iter()
                        .filter(|item| c.consumes(item))
                        .map(|item| {
                            (
                                item.id,
                                c.item_efficiency_multiplier(item),
                                c.item_duration_multipliers
                                    .as_ref()
                                    .and_then(|multipliers| multipliers.get(&item.id).copied())
                                    .unwrap_or(1.0),
                            )
                        })
                        .collect(),
                    time_period: stats.time_period,
                },
            ),
            Self::LiquidFilter(c) => stats.add(
                stat,
                StatValue::Sequence(
                    content
                        .liquids
                        .iter()
                        .filter(|l| c.consumes(l))
                        .map(|l| stat_values::liquid(l.id, c.amount * 60.0, true))
                        .collect(),
                ),
            ),
            Self::LiquidFlammable(c) => stats.add(
                stat,
                StatValue::Sequence(
                    content
                        .liquids
                        .iter()
                        .filter(|l| c.consumes(l))
                        .map(|l| stat_values::liquid(l.id, c.amount * 60.0, true))
                        .collect(),
                ),
            ),
            Self::Coolant(c) => stats.add(
                stat,
                StatValue::Sequence(
                    content
                        .liquids
                        .iter()
                        .filter(|l| c.consumes(l))
                        .map(|l| stat_values::liquid(l.id, c.amount * 60.0, true))
                        .collect(),
                ),
            ),
        }
    }
    pub fn base(&self) -> &Consume {
        match self {
            Self::LandingPadLiquid(c) => &c.liquid.base,
            Self::Power(c) => &c.base,
            Self::PowerDynamic(c) => &c.power.base,
            Self::Items(c) => &c.base,
            Self::ItemDynamic(c) => &c.base,
            Self::Liquid(c) => &c.base,
            Self::Liquids(c) => &c.base,
            Self::LiquidsDynamic(c) => &c.base,
            Self::PayloadDynamic(c) => &c.base,
            Self::Payloads(c) => &c.base,
            Self::PayloadFilter(c) => &c.base,
            Self::ItemFilter(c) => &c.base,
            Self::TurretItemAmmo(c) => &c.base,
            Self::TurretLiquidAmmo(c) => &c.base,
            Self::ItemEfficiency(c) => &c.filter.base,
            Self::ItemExplode(c) => &c.base,
            Self::ItemFlammable(c) => &c.base,
            Self::ItemExplosive(c) => &c.base,
            Self::ItemRadioactive(c) => &c.base,
            Self::ItemCharged(c) => &c.base,
            Self::ItemList(c) => &c.base,
            Self::LiquidFilter(c) => &c.base,
            Self::LiquidFlammable(c) => &c.base,
            Self::Coolant(c) => &c.base,
        }
    }
    pub fn ignore(&self) -> bool {
        matches!(self, Self::Power(c) if c.buffered)
    }
    pub fn base_mut(&mut self) -> &mut Consume {
        match self {
            Self::LandingPadLiquid(c) => &mut c.liquid.base,
            Self::Power(c) => &mut c.base,
            Self::PowerDynamic(c) => &mut c.power.base,
            Self::Items(c) => &mut c.base,
            Self::ItemDynamic(c) => &mut c.base,
            Self::Liquid(c) => &mut c.base,
            Self::Liquids(c) => &mut c.base,
            Self::LiquidsDynamic(c) => &mut c.base,
            Self::PayloadDynamic(c) => &mut c.base,
            Self::Payloads(c) => &mut c.base,
            Self::PayloadFilter(c) => &mut c.base,
            Self::ItemFilter(c) => &mut c.base,
            Self::TurretItemAmmo(c) => &mut c.base,
            Self::TurretLiquidAmmo(c) => &mut c.base,
            Self::ItemEfficiency(c) => &mut c.filter.base,
            Self::ItemExplode(c) => &mut c.base,
            Self::ItemFlammable(c) => &mut c.base,
            Self::ItemExplosive(c) => &mut c.base,
            Self::ItemRadioactive(c) => &mut c.base,
            Self::ItemCharged(c) => &mut c.base,
            Self::ItemList(c) => &mut c.base,
            Self::LiquidFilter(c) => &mut c.base,
            Self::LiquidFlammable(c) => &mut c.base,
            Self::Coolant(c) => &mut c.base,
        }
    }
    pub fn is_power(&self) -> bool {
        matches!(self, Self::Power(_) | Self::PowerDynamic(_))
    }
    pub fn apply(&self, block: &mut Block, content: ConsumerContext<'_>) {
        match self {
            Self::LandingPadLiquid(c) => c.liquid.apply(block),
            Self::Power(c) => c.apply(block),
            Self::PowerDynamic(c) => c.power.apply(block),
            Self::Items(c) => c.apply(block),
            Self::ItemDynamic(_) => {
                block.has_items = true;
                block.accepts_items = true;
            }
            Self::Liquid(c) => c.apply(block),
            Self::Liquids(c) => c.apply(block),
            Self::LiquidsDynamic(_) => block.has_liquids = true,
            Self::PayloadDynamic(_) | Self::Payloads(_) | Self::PayloadFilter(_) => {}
            Self::ItemFilter(c) => c.apply(block, content.items),
            Self::TurretItemAmmo(c) => c.apply(block, content.items),
            Self::TurretLiquidAmmo(c) => c.apply(block, content.liquids),
            Self::ItemEfficiency(c) => c.filter.apply(block, content.items),
            Self::ItemExplode(c) => c.apply(block),
            Self::ItemFlammable(c) => c.apply(block, content.items),
            Self::ItemExplosive(c) => c.apply(block, content.items),
            Self::ItemRadioactive(c) => c.apply(block, content.items),
            Self::ItemCharged(c) => c.apply(block, content.items),
            Self::ItemList(c) => c.apply(block, content.items),
            Self::LiquidFilter(c) => c.apply(block, content.liquids),
            Self::LiquidFlammable(c) => c.apply(block, content.liquids),
            Self::Coolant(c) => c.apply(block, content.liquids),
        }
    }
    pub fn efficiency(
        &self,
        build: &Building,
        delta: f32,
        state: ConsumptionState,
        content: ConsumerContext<'_>,
    ) -> f32 {
        match self {
            Self::LandingPadLiquid(c) => c.efficiency(build),
            Self::Power(c) => c.efficiency(build),
            Self::PowerDynamic(c) => c.power.efficiency(build),
            Self::TurretItemAmmo(_) | Self::PayloadFilter(ConsumePayloadFilter { turret_ammo: true, .. }) => {
                if state.turret_ammo_ready { 1.0 } else { 0.0 }
            }
            // These consumers' concrete owner data is evaluated once in the
            // shared ConsumptionInputs pass below the canonical consumer list.
            Self::ItemDynamic(_)
            | Self::LiquidsDynamic(_)
            | Self::PayloadDynamic(_)
            | Self::Payloads(_)
            | Self::PayloadFilter(_) => 1.0,
            Self::ItemExplode(c) => c.efficiency(build),
            Self::Items(c) => c.efficiency(build, state.trigger_valid),
            Self::Liquid(c) => c.efficiency(build, delta, state.efficiency_scale),
            Self::Liquids(c) => c.efficiency(build, delta, state.efficiency_scale),
            Self::ItemFilter(c) => c.efficiency(build, content.items, state.trigger_valid),
            Self::TurretLiquidAmmo(c) => c.efficiency(build, delta, content.liquids),
            Self::ItemEfficiency(c) => {
                c.filter
                    .efficiency(build, content.items, state.trigger_valid)
            }
            Self::ItemFlammable(c) => c.efficiency(build, content.items, state.trigger_valid),
            Self::ItemExplosive(c) => c.efficiency(build, content.items, state.trigger_valid),
            Self::ItemRadioactive(c) => c.efficiency(build, content.items, state.trigger_valid),
            Self::ItemCharged(c) => c.efficiency(build, content.items, state.trigger_valid),
            Self::ItemList(c) => c.efficiency(build, content.items, state.trigger_valid),
            Self::LiquidFilter(c) => c.efficiency(build, delta, content.liquids),
            Self::LiquidFlammable(c) => c.efficiency(build, delta, content.liquids),
            Self::Coolant(c) => c.efficiency(build, delta, content.liquids),
        }
    }
    pub fn update(&self, build: &mut Building, delta: f32, content: ConsumerContext<'_>) {
        match self {
            // This consumer invokes world callbacks; its canonical pass uses
            // ConsumerRef::update_item_explode without retaining this borrow.
            Self::ItemExplode(_) => {
                unreachable!("ConsumeItemExplode updates through the canonical consumption pass")
            }
            Self::LandingPadLiquid(c) => c.liquid.update(build, delta),
            Self::Liquid(c) => c.update(build, delta),
            Self::Liquids(c) => c.update(build, delta),
            Self::LiquidFilter(c) => c.update(build, delta, content.liquids),
            Self::TurretLiquidAmmo(c) => c.update(build, delta, content.liquids),
            Self::LiquidFlammable(c) => c.update(build, delta, content.liquids),
            Self::Coolant(c) => c.update(build, delta, content.liquids),
            Self::Power(_)
            | Self::PowerDynamic(_)
            | Self::Items(_)
            | Self::ItemDynamic(_)
            | Self::LiquidsDynamic(_)
            | Self::PayloadDynamic(_)
            | Self::Payloads(_)
            | Self::PayloadFilter(_)
            | Self::ItemFilter(_)
            | Self::TurretItemAmmo(_)
            | Self::ItemEfficiency(_)
            | Self::ItemFlammable(_)
            | Self::ItemExplosive(_)
            | Self::ItemCharged(_)
            | Self::ItemList(_)
            | Self::ItemRadioactive(_) => {}
        }
    }
    pub fn trigger(&self, build: &mut Building, content: ConsumerContext<'_>) {
        match self {
            Self::Items(c) => c.trigger(build),
            Self::ItemFilter(c) => c.trigger(build, content.items),
            Self::TurretItemAmmo(c) => super::consume_item_filter::trigger_filter(
                build,
                content.items,
                |item| c.consumes(item),
            ),
            Self::ItemEfficiency(c) => c.filter.trigger(build, content.items),
            Self::ItemExplode(c) => c.trigger(build),
            Self::ItemFlammable(c) => c.trigger(build, content.items),
            Self::ItemExplosive(c) => c.trigger(build, content.items),
            Self::ItemRadioactive(c) => c.trigger(build, content.items),
            Self::ItemCharged(c) => c.trigger(build, content.items),
            Self::ItemList(c) => c.trigger(build, content.items),
            _ => {}
        }
    }

    pub fn is_item_filter(&self) -> bool {
        matches!(
            self,
            Self::ItemFilter(_)
                | Self::TurretItemAmmo(_)
                | Self::ItemEfficiency(_)
                | Self::ItemExplode(_)
                | Self::ItemFlammable(_)
                | Self::ItemExplosive(_)
                | Self::ItemCharged(_)
                | Self::ItemList(_)
                | Self::ItemRadioactive(_)
        )
    }
    pub fn is_liquid_filter(&self) -> bool {
        matches!(
            self,
            Self::LiquidFilter(_)
                | Self::TurretLiquidAmmo(_)
                | Self::LiquidFlammable(_)
                | Self::Coolant(_)
        )
    }
    pub fn accepts_item(&self, item: &Item) -> bool {
        match self {
            Self::ItemFilter(c) => c.consumes(item),
            Self::TurretItemAmmo(c) => c.consumes(item),
            Self::ItemEfficiency(c) => c.filter.consumes(item),
            Self::ItemExplode(c) => c.consumes(item),
            Self::ItemFlammable(c) => c.consumes(item),
            Self::ItemExplosive(c) => c.consumes(item),
            Self::ItemRadioactive(c) => c.consumes(item),
            Self::ItemCharged(c) => c.consumes(item),
            Self::ItemList(c) => c.consumes(item),
            Self::Items(c) => c
                .items
                .borrow()
                .iter()
                .any(|stack| stack.borrow().item == item.id),
            _ => false,
        }
    }
    pub fn consumed_item(&self, build: &Building, items: &[Item]) -> Option<ContentId> {
        match self {
            Self::ItemFilter(c) => c.get_consumed(build, items),
            Self::TurretItemAmmo(c) => super::consume_item_filter::get_consumed(
                build,
                items,
                |item| c.consumes(item),
            ),
            Self::ItemEfficiency(c) => c.filter.get_consumed(build, items),
            Self::ItemExplode(c) => c.get_consumed(build, items),
            Self::ItemFlammable(c) => c.get_consumed(build, items),
            Self::ItemExplosive(c) => c.get_consumed(build, items),
            Self::ItemRadioactive(c) => c.get_consumed(build, items),
            Self::ItemCharged(c) => c.get_consumed(build, items),
            Self::ItemList(c) => c.get_consumed(build, items),
            _ => None,
        }
    }
    pub fn efficiency_multiplier(&self, build: &Building, content: ConsumerContext<'_>) -> f32 {
        match self {
            Self::ItemFilter(c) => c.efficiency_multiplier(build, content.items),
            Self::TurretItemAmmo(_) => {
                if self.consumed_item(build, content.items).is_some() {
                    1.0
                } else {
                    0.0
                }
            }
            Self::ItemEfficiency(c) => c.filter.efficiency_multiplier(build, content.items),
            Self::ItemExplode(c) => c.efficiency_multiplier(build, content.items),
            Self::ItemFlammable(c) => c.efficiency_multiplier(build, content.items),
            Self::ItemExplosive(c) => c.efficiency_multiplier(build, content.items),
            Self::ItemRadioactive(c) => c.efficiency_multiplier(build, content.items),
            Self::ItemCharged(c) => c.efficiency_multiplier(build, content.items),
            Self::ItemList(c) => c.efficiency_multiplier(build, content.items),
            Self::LiquidFilter(c) => c.efficiency_multiplier(build, content.liquids),
            Self::TurretLiquidAmmo(c) => {
                if super::consume_liquid_filter::get_consumed(build, content.liquids, |liquid| {
                    c.consumes(liquid)
                })
                .is_some()
                {
                    1.0
                } else {
                    0.0
                }
            }
            Self::LiquidFlammable(c) => c.efficiency_multiplier(build, content.liquids),
            Self::Coolant(c) => {
                if c.get_consumed(build, content.liquids).is_some() {
                    1.0
                } else {
                    0.0
                }
            }
            _ => 1.0,
        }
    }
}
