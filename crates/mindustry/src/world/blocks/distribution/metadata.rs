// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/power/ThermalGenerator.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/Junction.java
use super::runtime::{LogisticsBlock, LogisticsRuntime};
use crate::{
    ContentId, TeamId,
    core::World,
    game::Rules,
    world::{
        Block,
        meta::{Stat, StatUnit, StatValue, Stats},
    },
};

impl LogisticsRuntime {
    pub fn is_accessible(&self, block: &Block) -> Option<bool> {
        match self.definitions.get(&block.id) {
            Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_)) => Some(true),
            _ => None,
        }
    }
    pub fn ambient_volume(world: &World, building: &crate::world::Building) -> Option<f32> {
        let definition = world.logistics.definitions.get(&building.block)?;
        if !matches!(
            definition,
            LogisticsBlock::Conveyor(_)
                | LogisticsBlock::ArmoredConveyor(_)
                | LogisticsBlock::SolarGenerator(_)
                | LogisticsBlock::ThermalGenerator(_)
                | LogisticsBlock::ConsumeGenerator(_)
        ) {
            return None;
        }
        let state = &world.logistics.states[&building.tile];
        let (audible, volume) = match state {
            super::runtime::LogisticsState::Conveyor(state) => {
                (state.should_ambient_sound(), building.efficiency)
            }
            super::runtime::LogisticsState::SolarGenerator(state) => {
                (building.should_consume(), state.ambient_volume())
            }
            super::runtime::LogisticsState::ThermalGenerator(state) => {
                (building.should_consume(), state.generator.ambient_volume())
            }
            super::runtime::LogisticsState::ConsumeGenerator(state) => {
                (building.should_consume(), state.generator.ambient_volume())
            }
            _ => unreachable!("a registered ambient override has its matching building state"),
        };
        Some(if audible {
            world.block(building.block).ambient_sound_volume * volume
        } else {
            0.0
        })
    }
    pub fn can_place_on(
        &self,
        world: &World,
        id: ContentId,
        x: i32,
        y: i32,
        _rotation: i32,
        team: TeamId,
        rules: &Rules,
    ) -> Option<bool> {
        let definition = self.definitions.get(&id)?;
        let block = world.block(id);
        match definition {
            LogisticsBlock::Core(config) => {
                let Some(tile) = world.tile(x, y) else {
                    return Some(false);
                };
                if rules.editor || rules.core_build_and_config {
                    return Some(true);
                }
                let offset = -(block.size - 1) / 2;
                let mut all_zone = true;
                let mut existing_core = false;
                for dx in 0..block.size {
                    for dy in 0..block.size {
                        let Some(part) = world.tile(x + offset + dx, y + offset + dy) else {
                            return Some(false);
                        };
                        all_zone &= world
                            .floors
                            .get(&part.floor)
                            .is_some_and(|floor| floor.allow_core_placement);
                        existing_core |= matches!(
                            self.definitions.get(&part.block),
                            Some(LogisticsBlock::Core(_))
                        );
                    }
                }
                if all_zone && !existing_core {
                    return Some(true);
                }
                let Some(core) = world.team_core_positions(team).first().copied() else {
                    return Some(false);
                };
                if !rules.infinite_resources
                    && !world
                        .build_at(core)
                        .unwrap()
                        .items
                        .as_ref()
                        .unwrap()
                        .has_stacks(&block.requirements, rules.build_cost_multiplier)
                {
                    return Some(false);
                }
                Some(
                    matches!(
                        self.definitions.get(&tile.block),
                        Some(LogisticsBlock::Core(_))
                    ) && block.size > world.block(tile.block).size
                        && (!config.requires_core_zone || all_zone),
                )
            }
            LogisticsBlock::ThermalGenerator(config) => {
                let offset = -(block.size - 1) / 2;
                let mut sum = 0.0;
                for dx in 0..block.size {
                    for dy in 0..block.size {
                        let Some(tile) = world.tile(x + offset + dx, y + offset + dy) else {
                            return Some(false);
                        };
                        sum += world.block(tile.floor).attributes.get(config.attribute);
                    }
                }
                Some(config.can_place_on(sum))
            }
            _ => None,
        }
    }
    pub fn can_break(
        &self,
        world: &World,
        id: ContentId,
        x: i32,
        y: i32,
        rules: &Rules,
    ) -> Option<bool> {
        if !matches!(self.definitions.get(&id), Some(LogisticsBlock::Core(_))) {
            return None;
        }
        Some(
            rules.editor
                || (rules.core_build_and_config
                    && world.build(x, y).is_some_and(|building| {
                        matches!(
                            self.definitions.get(&building.block),
                            Some(LogisticsBlock::Core(_))
                        ) && world.team_core_positions(building.team).len() > 1
                    })),
        )
    }
    pub fn can_replace(&self, block: &Block, other: &Block) -> Option<bool> {
        if matches!(
            self.definitions.get(&block.id),
            Some(LogisticsBlock::Core(_))
        ) {
            Some(
                block.can_replace(other)
                    || (matches!(
                        self.definitions.get(&other.id),
                        Some(LogisticsBlock::Core(_))
                    ) && block.size >= other.size
                        && block.id != other.id),
            )
        } else {
            None
        }
    }
    pub fn stats_time_period(&self, id: ContentId) -> Option<f32> {
        match self.definitions.get(&id) {
            Some(LogisticsBlock::ConsumeGenerator(config)) => Some(config.item_duration),
            _ => None,
        }
    }
    pub fn append_stats(&self, id: ContentId, block: &Block, stats: &mut Stats) {
        let Some(definition) = self.definitions.get(&id) else {
            return;
        };
        match definition {
            LogisticsBlock::DuctBridge(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.speed,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::ItemBridge(config) => {
                if config.transport_time != 0.0 {
                    stats.add_number(
                        Stat::ITEMS_MOVED,
                        60.0 / config.transport_time,
                        StatUnit::ITEMS_SECOND,
                    );
                }
            }
            LogisticsBlock::BufferedItemBridge(config) => {
                if config.bridge.transport_time != 0.0 {
                    stats.add_number(
                        Stat::ITEMS_MOVED,
                        60.0 / config.bridge.transport_time,
                        StatUnit::ITEMS_SECOND,
                    );
                }
                stats.add_number(
                    Stat::ITEMS_MOVED,
                    config.displayed_speed,
                    StatUnit::ITEMS_SECOND,
                );
            }
            LogisticsBlock::LiquidBridge(config) => {
                if config.bridge.transport_time != 0.0 {
                    stats.add_number(
                        Stat::ITEMS_MOVED,
                        60.0 / config.bridge.transport_time,
                        StatUnit::ITEMS_SECOND,
                    );
                }
            }
            LogisticsBlock::Unloader(config) => {
                stats.add_number(Stat::SPEED, 60.0 / config.speed, StatUnit::ITEMS_SECOND)
            }
            LogisticsBlock::DirectionalUnloader(config) => {
                stats.add_number(Stat::SPEED, 60.0 / config.speed, StatUnit::ITEMS_SECOND)
            }
            LogisticsBlock::Duct(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.speed,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::DuctRouter(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.speed * block.item_capacity as f32,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::StackRouter(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.router.speed * block.item_capacity as f32,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::OverflowDuct(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.speed,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::DuctJunction(_) => stats.remove(&Stat::ITEM_CAPACITY),
            LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => stats
                .add_number(
                    Stat::ITEMS_MOVED,
                    config.displayed_speed,
                    StatUnit::ITEMS_SECOND,
                ),
            LogisticsBlock::Junction(config) => {
                stats.add_number(
                    Stat::ITEMS_MOVED,
                    config.displayed_speed,
                    StatUnit::ITEMS_SECOND,
                );
                stats.add(
                    Stat::ITEM_CAPACITY,
                    StatValue::Sequence(vec![
                        StatValue::Number {
                            value: config.capacity as f32,
                            unit: StatUnit::ITEMS,
                            merge: false,
                        },
                        StatValue::Text("@unit.perSide".into()),
                    ]),
                );
            }
            LogisticsBlock::LiquidJunction => stats.remove(&Stat::LIQUID_CAPACITY),
            LogisticsBlock::PowerNode(config) => {
                stats.add_number(Stat::POWER_RANGE, config.laser_range, StatUnit::BLOCKS);
                stats.add_number(
                    Stat::POWER_CONNECTIONS,
                    config.max_nodes as f32,
                    StatUnit::NONE,
                );
            }
            LogisticsBlock::SolarGenerator(config) => stats.add_number(
                Stat::BASE_POWER_GENERATION,
                config.generator.power_production * 60.0,
                StatUnit::POWER_SECOND,
            ),
            LogisticsBlock::ThermalGenerator(config) => {
                stats.add_attribute(
                    Stat::TILES,
                    config.attribute,
                    block.floating,
                    (block.size * block.size) as f32 * config.display_efficiency_scale,
                    !config.display_efficiency,
                );
                stats.add_number(
                    Stat::BASE_POWER_GENERATION,
                    config.generator.power_production * 60.0 / config.display_efficiency_scale,
                    StatUnit::POWER_SECOND,
                );
                if let Some(output) = &config.output_liquid {
                    stats.add_liquid(
                        Stat::OUTPUT,
                        output.liquid,
                        output.amount * (block.size * block.size) as f32 * 60.0,
                        true,
                    );
                }
            }
            LogisticsBlock::ConsumeGenerator(config) => {
                stats.add_number(
                    Stat::BASE_POWER_GENERATION,
                    config.generator.power_production * 60.0,
                    StatUnit::POWER_SECOND,
                );
                if block.has_items {
                    stats.add_number(
                        Stat::PRODUCTION_TIME,
                        config.item_duration / 60.0,
                        StatUnit::SECONDS,
                    );
                }
                if let Some(output) = &config.output_liquid {
                    stats.add_liquid(Stat::OUTPUT, output.liquid, output.amount * 60.0, true);
                }
            }
            _ => {}
        }
    }
}
