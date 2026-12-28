// Source: core/src/mindustry/world/blocks/units/RepairTurret.java
use super::repair_turret::RepairTurret;
use crate::{
    type_::Liquid,
    world::{
        Block, TILE_SIZE,
        consumers::{ConsumeCoolant, ConsumePower, Consumer},
        meta::{Stat, StatUnit, StatValue, Stats},
    },
};

impl RepairTurret {
    pub fn init(&mut self, block: &mut Block, initialize_block: impl FnOnce(&mut Block)) {
        if self.accept_coolant {
            block.has_liquids = true;
            let mut coolant = ConsumeCoolant::new(self.coolant_use);
            coolant.base = coolant.base.optional(true, true);
            block.add_consumer(Consumer::Coolant(coolant));
        }

        // Unlike RepairPointBuild.shouldConsume(), the condition ignores enabled.
        block.add_consumer(Consumer::Power(ConsumePower::conditional(
            self.power_use,
            |state| state.target.is_some(),
        )));
        block.clip_size = block
            .clip_size
            .max(block.size as f32 * TILE_SIZE + (self.repair_radius + TILE_SIZE) * 2.0);
        initialize_block(block);
    }

    pub fn append_stats(
        &self,
        block: &Block,
        stats: &mut Stats,
        liquids: &[Liquid],
        strength_label: &str,
    ) {
        stats.add_number(
            Stat::RANGE,
            self.repair_radius / TILE_SIZE,
            StatUnit::BLOCKS,
        );
        stats.add_number(
            Stat::REPAIR_SPEED,
            self.repair_speed * 60.0,
            StatUnit::PER_SECOND,
        );
        if self.accept_coolant {
            stats.remove(&Stat::BOOSTER);
            stats.add(
                Stat::BOOSTER,
                StatValue::SpeedBoosters {
                    unit: strength_label.to_owned(),
                    amount: self.coolant_use,
                    speed: self.coolant_multiplier,
                    strength: true,
                    liquids: crate::world::meta::SpeedBoosterLiquids::Static(
                        liquids
                            .iter()
                            .filter(|liquid| block.consumes_liquid(liquid.id))
                            .map(|liquid| liquid.id)
                            .collect(),
                    ),
                },
            );
        }
    }
}
