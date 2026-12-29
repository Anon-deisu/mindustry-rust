// Source: core/src/mindustry/world/blocks/production/GenericCrafter.java
// Source: core/src/mindustry/world/blocks/production/AttributeCrafter.java
// Source: core/src/mindustry/world/blocks/production/WallCrafter.java
// Source: core/src/mindustry/world/blocks/production/Drill.java
// Source: core/src/mindustry/world/blocks/production/BeamDrill.java
// Source: core/src/mindustry/world/blocks/production/BurstDrill.java
// Source: core/src/mindustry/world/blocks/production/Pump.java
// Source: core/src/mindustry/world/blocks/production/SolidPump.java
// Source: core/src/mindustry/world/blocks/production/Fracker.java
// Source: core/src/mindustry/world/blocks/production/Separator.java
// Source: core/src/mindustry/world/blocks/production/HeatCrafter.java
// Source: core/src/mindustry/world/blocks/heat/HeatProducer.java
use super::{ProductionBlock, ProductionRuntime};
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    world::{
        Block,
        consumers::{Consumer, ConsumerContext},
        meta::{
            SpeedBoosterLiquids, Stat, StatUnit, StatValue, Stats, stat_value::AttributeOutput,
            stat_values,
        },
    },
};
use std::collections::BTreeMap;

impl ProductionRuntime {
    pub fn compute_stats(
        world: &mut World,
        reference: &ContentRef,
        is_menu: bool,
        mut localize: impl FnMut(&str) -> String,
    ) -> Option<Stats> {
        let handle = world.production.blocks.get(&reference.object_id())?.clone();
        let definition = handle.borrow();
        let mut stats = {
            let block = world.blocks.resolve_mut(reference);
            if let Some(crafter) = definition.crafter() {
                block.stats.time_period = crafter.craft_time;
            }
            match &*definition {
                ProductionBlock::Separator(separator) => {
                    block.stats.time_period = separator.craft_time
                }
                ProductionBlock::Fracker(fracker) => {
                    block.stats.time_period = fracker.item_use_time
                }
                _ => {}
            }
            block.set_stats(
                &mut localize,
                ConsumerContext {
                    items: &world.items,
                    liquids: &world.liquids,
                },
            );
            // Move the original Stats value while subclass methods use World.
            // The Block body remains in its canonical owner throughout.
            std::mem::take(&mut block.stats)
        };
        let block = world.resolve_block(reference);
        if let Some(crafter) = definition.crafter() {
            if (block.has_items && block.item_capacity > 0) || crafter.output_items.is_some() {
                stats.add_number(
                    Stat::PRODUCTION_TIME,
                    crafter.craft_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
            if let Some(outputs) = &crafter.output_items {
                stats.add(
                    Stat::OUTPUT,
                    StatValue::Items {
                        stacks: outputs.clone(),
                        display_name: true,
                        time_period: Some(crafter.craft_time),
                    },
                );
            }
            if let Some(outputs) = &crafter.output_liquids {
                stats.add(Stat::OUTPUT, stat_values::liquids(1.0, true, outputs));
            }
        }
        match &*definition {
            ProductionBlock::Drill(drill) => {
                append_drillables(
                    &mut stats,
                    world,
                    &block,
                    drill.drill_time,
                    drill.hardness_drill_multiplier,
                    (block.size * block.size) as f32,
                    drill.tier,
                    drill.blocked_items.as_deref(),
                    &drill.drill_multipliers,
                    false,
                    is_menu,
                );
                stats.add_number(
                    Stat::DRILL_SPEED,
                    60.0 / drill.drill_time * (block.size * block.size) as f32,
                    StatUnit::ITEMS_SECOND,
                );
                if drill.liquid_boost_intensity != 1.0 {
                    append_speed_boosters(
                        &mut stats,
                        &block,
                        drill.liquid_boost_intensity * drill.liquid_boost_intensity,
                        &mut localize,
                    );
                }
            }
            ProductionBlock::BurstDrill(burst) => {
                let drill = &burst.drill;
                append_drillables(
                    &mut stats,
                    world,
                    &block,
                    drill.drill_time,
                    drill.hardness_drill_multiplier,
                    (block.size * block.size) as f32,
                    drill.tier,
                    drill.blocked_items.as_deref(),
                    &drill.drill_multipliers,
                    false,
                    is_menu,
                );
                stats.add_number(
                    Stat::DRILL_SPEED,
                    60.0 / drill.drill_time * (block.size * block.size) as f32,
                    StatUnit::ITEMS_SECOND,
                );
                if drill.liquid_boost_intensity != 1.0 {
                    append_speed_boosters(
                        &mut stats,
                        &block,
                        drill.liquid_boost_intensity,
                        &mut localize,
                    );
                }
            }
            ProductionBlock::BeamDrill(drill) => {
                append_drillables(
                    &mut stats,
                    world,
                    &block,
                    drill.drill_time,
                    0.0,
                    block.size as f32,
                    drill.tier,
                    drill.blocked_items.as_deref(),
                    &drill.drill_multipliers,
                    true,
                    is_menu,
                );
                stats.add_number(
                    Stat::DRILL_SPEED,
                    60.0 / drill.drill_time * block.size as f32,
                    StatUnit::ITEMS_SECOND,
                );
                if drill.optional_boost_intensity != 1.0 {
                    append_speed_boosters(
                        &mut stats,
                        &block,
                        drill.optional_boost_intensity,
                        &mut localize,
                    );
                }
            }
            ProductionBlock::Pump(pump) => stats.add_number(
                Stat::OUTPUT,
                60.0 * pump.pump_amount * (block.size * block.size) as f32,
                StatUnit::LIQUID_SECOND,
            ),
            ProductionBlock::SolidPump(pump) => append_solid_pump(&mut stats, block, pump),
            ProductionBlock::Fracker(fracker) => {
                append_solid_pump(&mut stats, block, &fracker.pump);
                stats.add_number(
                    Stat::PRODUCTION_TIME,
                    fracker.item_use_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
            ProductionBlock::Separator(separator) => {
                for (item, percent) in separator.output_percentages() {
                    stats.add(
                        Stat::OUTPUT,
                        StatValue::ItemPercent {
                            item,
                            percent,
                            display_name: true,
                        },
                    );
                }
                stats.add_number(
                    Stat::PRODUCTION_TIME,
                    separator.craft_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
            ProductionBlock::HeatCrafter(heat) => {
                stats.add_number(Stat::INPUT, heat.heat_requirement, StatUnit::HEAT_UNITS);
                stats.add_number(
                    Stat::MAX_EFFICIENCY,
                    (heat.max_efficiency * 100.0) as i32 as f32,
                    StatUnit::PERCENT,
                );
            }
            ProductionBlock::HeatProducer(heat) => {
                stats.add_number(Stat::OUTPUT, heat.heat_output, StatUnit::HEAT_UNITS)
            }
            ProductionBlock::AttributeCrafter(attribute) => {
                let size = block.size as f32;
                stats.add(
                    if attribute.base_efficiency <= 0.0001 {
                        Stat::TILES
                    } else {
                        Stat::AFFINITIES
                    },
                    StatValue::Attribute {
                        attribute: attribute.attribute,
                        floating: block.floating,
                        scale: attribute.boost_scale * size * size,
                        start_zero: !attribute.display_efficiency,
                        check_floors: true,
                        output: (attribute.output_scale > 0.0).then(|| AttributeOutput {
                            scale: attribute.output_scale * size * size,
                            stacks: attribute.crafter.output_items.clone(),
                            time_period: attribute.crafter.craft_time,
                        }),
                    },
                );
            }
            ProductionBlock::WallCrafter(crafter) => {
                stats.add_item(Stat::OUTPUT, crafter.output);
                stats.add(
                    Stat::TILES,
                    StatValue::Attribute {
                        attribute: crafter.attribute,
                        floating: block.floating,
                        scale: 1.0,
                        start_zero: true,
                        check_floors: false,
                        output: None,
                    },
                );
                stats.add_number(
                    Stat::DRILL_SPEED,
                    60.0 / crafter.drill_time * block.size as f32,
                    StatUnit::ITEMS_SECOND,
                );
                if let Some(consumer) = &crafter.item_consumer {
                    stats.time_period = crafter.boost_item_use_time;
                    if let Consumer::Items(items) = &*consumer.borrow() {
                        stats.replace(
                            Stat::BOOSTER,
                            StatValue::ItemBoosters {
                                unit: format!(
                                    "{{0}}{}",
                                    StatUnit::TIMES_SPEED.localized(&mut localize)
                                ),
                                time_period: stats.time_period,
                                speed_boost: crafter.item_boost_intensity,
                                range_boost: 0.0,
                                stacks: items.items.clone(),
                            },
                        );
                    }
                }
                if crafter.liquid_boost_intensity != 1.0 {
                    append_speed_boosters(
                        &mut stats,
                        &block,
                        crafter.liquid_boost_intensity,
                        &mut localize,
                    );
                }
            }
            _ => {}
        }
        world.blocks.resolve_mut(reference).stats = stats;
        Some(world.resolve_block(reference).stats.clone())
    }
}
fn append_solid_pump(stats: &mut Stats, block: &Block, pump: &super::SolidPump) {
    stats.remove(&Stat::OUTPUT);
    stats.add_liquid(
        Stat::OUTPUT,
        pump.result,
        60.0 * pump.pump.pump_amount,
        true,
    );
    if let Some(attribute) = pump.attribute {
        stats.add_attribute(
            if pump.base_efficiency > 0.0001 {
                Stat::AFFINITIES
            } else {
                Stat::TILES
            },
            attribute,
            block.floating,
            1.0,
            pump.base_efficiency <= 0.001,
        );
    }
}
fn append_drillables(
    stats: &mut Stats,
    world: &World,
    _block: &Block,
    drill_time: f32,
    hardness_multiplier: f32,
    size: f32,
    tier: i32,
    blocked: Option<&[ContentId]>,
    multipliers: &BTreeMap<ContentId, f32>,
    walls: bool,
    is_menu: bool,
) {
    let mut blocks = Vec::new();
    for block in world.blocks.active() {
        let Some(item) = block.item_drop else {
            continue;
        };
        if world.items[item as usize].hardness > tier
            || blocked.is_some_and(|items| items.contains(&item))
        {
            continue;
        }
        if walls {
            if world
                .floor(&block.reference())
                .is_some_and(|floor| floor.wall_ore)
                || world.static_wall(&block.reference()).is_some()
            {
                blocks.push(block.reference());
            }
        } else if world
            .floor(&block.reference())
            .is_some_and(|floor| !floor.wall_ore)
            && (is_menu || world.block_indexer.is_block_present(block.id))
        {
            blocks.push(block.reference());
        }
    }
    stats.add(
        Stat::DRILL_TIER,
        StatValue::Drillables {
            drill_time,
            hardness_multiplier,
            size,
            multipliers: Some(
                multipliers
                    .iter()
                    .map(|(&id, &value)| (id, value))
                    .collect(),
            ),
            blocks,
        },
    );
}
fn append_speed_boosters(
    stats: &mut Stats,
    block: &Block,
    speed: f32,
    localize: &mut impl FnMut(&str) -> String,
) {
    let Some(consumer) = block.find_consumer(|consumer| {
        matches!(
            consumer,
            Consumer::Liquid(_)
                | Consumer::LandingPadLiquid(_)
                | Consumer::LiquidFilter(_)
                | Consumer::LiquidFlammable(_)
                | Consumer::Coolant(_)
        ) && consumer.base().booster
    }) else {
        return;
    };
    let amount = {
        let consumer = consumer.borrow();
        match &*consumer {
            Consumer::Liquid(c) => c.amount,
            Consumer::LandingPadLiquid(c) => c.liquid.amount,
            Consumer::LiquidFilter(c) => c.amount,
            Consumer::LiquidFlammable(c) => c.amount,
            Consumer::Coolant(c) => c.amount,
            _ => unreachable!(),
        }
    };
    stats.replace(
        Stat::BOOSTER,
        StatValue::SpeedBoosters {
            unit: format!("{{0}}{}", StatUnit::TIMES_SPEED.localized(localize)),
            amount,
            speed,
            strength: false,
            liquids: SpeedBoosterLiquids::Consumer(consumer),
        },
    );
}
