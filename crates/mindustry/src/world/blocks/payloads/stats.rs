// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/Constructor.java
// Source: core/src/mindustry/world/consumers/ConsumePowerDynamic.java
use super::{PayloadDefinition, PayloadRuntime};
use crate::{
    core::World,
    world::{
        consumers::ConsumerContext,
        meta::{Stat, StatUnit, StatValue, Stats},
    },
};
impl PayloadRuntime {
    pub fn compute_stats(
        world: &mut World,
        reference: &crate::ctype::ContentRef,
        localize: impl FnMut(&str) -> String,
    ) -> Option<Stats> {
        let handle = world.payloads.definitions.get(&reference.object_id())?.clone();
        let guard = handle.borrow();
        let definition = &*guard;
        let block = world.blocks.resolve_mut(reference);
        if let PayloadDefinition::Units(config) = definition {
            if let Some(time) = config.stats_time_period() {
                block.stats.time_period = time;
            }
        }
        block.set_stats(
            localize,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        let stats = &mut block.content.stats;
        match definition {
            PayloadDefinition::Units(config) => config.set_stats(stats),
            PayloadDefinition::Extra(config) => config.add_stats(stats),
            PayloadDefinition::Conveyor(config) => stats.add(
                Stat::PAYLOAD_CAPACITY,
                StatValue::Squared {
                    value: config.payload_limit,
                    unit: StatUnit::BLOCKS_SQUARED,
                },
            ),
            PayloadDefinition::Router(config) => stats.add(
                Stat::PAYLOAD_CAPACITY,
                StatValue::Squared {
                    value: config.conveyor.payload_limit,
                    unit: StatUnit::BLOCKS_SQUARED,
                },
            ),
            PayloadDefinition::Constructor(config) => {
                stats.add(
                    Stat::OUTPUT,
                    StatValue::Text(format!(
                        "{}x{} ~ {}x{}",
                        config.min_block_size,
                        config.min_block_size,
                        config.max_block_size,
                        config.max_block_size
                    )),
                );
                stats.add_percent(Stat::BUILD_SPEED, config.producer.build_speed);
            }
            _ => {}
        }
        if let Some(loader) = definition.as_loader() {
            if loader.dynamic_power_active && loader.displayed_power_usage != 0.0 {
                stats.add_number(
                    Stat::POWER_USE,
                    loader.displayed_power_usage * 60.0,
                    StatUnit::POWER_SECOND,
                );
            }
        }
        Some(stats.clone())
    }
}
