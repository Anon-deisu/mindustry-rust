// Source: core/src/mindustry/world/blocks/production/GenericCrafter.java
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
    core::World,
    world::{
        consumers::{Consumer, ConsumerContext},
        meta::{stat_values, Stat, StatUnit, StatValue, Stats},
        Block,
    },
    ContentId,
};
use std::collections::BTreeMap;

impl ProductionRuntime {
    pub fn compute_stats(
        &self,
        world: &World,
        id: ContentId,
        is_menu: bool,
        mut localize: impl FnMut(&str) -> String,
    ) -> Option<Stats> {
        let definition = self.blocks.get(&id)?;
        let mut block = definition.block().clone();
        if let Some(crafter) = definition.crafter() {
            block.stats.time_period = crafter.craft_time;
        }
        match definition {
            ProductionBlock::Separator(separator) => block.stats.time_period = separator.craft_time,
            ProductionBlock::Fracker(fracker) => block.stats.time_period = fracker.item_use_time,
            ProductionBlock::WallCrafter(crafter) if crafter.item_consumer.is_some() => {
                block.stats.time_period = crafter.boost_item_use_time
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
        let mut stats = block.stats.clone();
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
        match definition {
            ProductionBlock::Drill(drill) => {
                append_drillables(
                    &mut stats,
                    world,
                    &block,
                    drill.drill_time,
                    drill.hardness_drill_multiplier,
                    (block.size * block.size) as f32,
                    drill.tier,
                    &drill.blocked_items,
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
                        world,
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
                    0.0,
                    (block.size * block.size) as f32,
                    drill.tier,
                    &drill.blocked_items,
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
                        world,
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
                    &drill.blocked_items,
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
                        world,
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
            ProductionBlock::SolidPump(pump) => append_solid_pump(&mut stats, pump),
            ProductionBlock::Fracker(fracker) => {
                append_solid_pump(&mut stats, &fracker.pump);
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
                stats.add_attribute(
                    if attribute.base_efficiency <= 0.0001 {
                        Stat::TILES
                    } else {
                        Stat::AFFINITIES
                    },
                    attribute.attribute,
                    block.floating,
                    attribute.boost_scale * (block.size * block.size) as f32,
                    !attribute.display_efficiency,
                );
            }
            ProductionBlock::WallCrafter(crafter) => {
                stats.add_item(Stat::OUTPUT, crafter.output);
                stats.add_attribute(Stat::TILES, crafter.attribute, block.floating, 1.0, false);
                stats.add_number(
                    Stat::DRILL_SPEED,
                    60.0 / crafter.drill_time * block.size as f32,
                    StatUnit::ITEMS_SECOND,
                );
                if crafter.liquid_boost_intensity != 1.0 {
                    append_speed_boosters(
                        &mut stats,
                        world,
                        &block,
                        crafter.liquid_boost_intensity,
                        &mut localize,
                    );
                }
            }
            _ => {}
        }
        Some(stats)
    }
}
fn append_solid_pump(stats: &mut Stats, pump: &super::SolidPump) {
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
            pump.pump.block.floating,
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
    blocked: &[ContentId],
    multipliers: &BTreeMap<ContentId, f32>,
    walls: bool,
    is_menu: bool,
) {
    let mut blocks = Vec::new();
    for block in &world.blocks {
        let Some(item) = block.item_drop else {
            continue;
        };
        if world.items[item as usize].hardness > tier || blocked.contains(&item) {
            continue;
        }
        if walls {
            if world
                .floors
                .get(&block.id)
                .is_some_and(|floor| floor.wall_ore)
                || block.is_static()
            {
                blocks.push(block.id);
            }
        } else if world
            .floors
            .get(&block.id)
            .is_some_and(|floor| !floor.wall_ore)
            && (is_menu
                || world.tiles.iter().any(|tile| {
                    tile.floor == block.id || tile.overlay == block.id || tile.block == block.id
                }))
        {
            blocks.push(block.id);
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
    world: &World,
    block: &Block,
    speed: f32,
    localize: &mut impl FnMut(&str) -> String,
) {
    for consumer in &block.consumers {
        if !consumer.base().booster {
            continue;
        }
        let (amount, liquids) = match consumer {
            Consumer::Liquid(c) => (c.amount, vec![c.liquid]),
            Consumer::LiquidFilter(c) => (
                c.amount,
                world
                    .liquids
                    .iter()
                    .filter(|liquid| c.consumes(liquid))
                    .map(|liquid| liquid.id)
                    .collect(),
            ),
            Consumer::LiquidFlammable(c) => (
                c.amount,
                world
                    .liquids
                    .iter()
                    .filter(|liquid| c.consumes(liquid))
                    .map(|liquid| liquid.id)
                    .collect(),
            ),
            Consumer::Coolant(c) => (
                c.amount,
                world
                    .liquids
                    .iter()
                    .filter(|liquid| c.consumes(liquid))
                    .map(|liquid| liquid.id)
                    .collect(),
            ),
            _ => continue,
        };
        stats.replace(
            Stat::BOOSTER,
            StatValue::SpeedBoosters {
                unit: format!("{{0}}{}", StatUnit::TIMES_SPEED.localized(localize)),
                amount,
                speed,
                strength: false,
                liquids,
            },
        );
        break;
    }
}
