// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MemoryBlock.java
// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
use super::runtime::{LogicDefinition, LogicRuntime};
use crate::world::{
    Block, TILE_SIZE,
    meta::{Stat, StatUnit, StatValue, Stats},
};

impl LogicRuntime {
    pub fn append_stats(&self, block: &Block, stats: &mut Stats) {
        let Some(definition) = self.definitions.get(&block.reference().object_id()) else {
            return;
        };
        match &*definition.borrow() {
            LogicDefinition::Processor(config) if !block.privileged => {
                stats.add_number(Stat::LINK_RANGE, config.range / TILE_SIZE, StatUnit::BLOCKS);
                stats.add_number(
                    Stat::INSTRUCTIONS,
                    config.instructions_per_tick.wrapping_mul(60) as f32,
                    StatUnit::PER_SECOND,
                );
            }
            LogicDefinition::Memory(config) => {
                stats.add_value(Stat::MEMORY_CAPACITY, config.memory_capacity as f32);
            }
            LogicDefinition::Display(config) => display_size(stats, config.display_size),
            LogicDefinition::TileableDisplay(config) => {
                display_size(stats, config.display.display_size);
            }
            _ => {}
        }
    }
}

fn display_size(stats: &mut Stats, size: i32) {
    stats.add(Stat::DISPLAY_SIZE, StatValue::Text(format!("{size}x{size}")));
}
