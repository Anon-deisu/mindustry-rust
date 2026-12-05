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
    pub fn init(&mut self, initialize_block: impl FnOnce(&mut Block)) {
        if self.accept_coolant {
            self.block.has_liquids = true;
            let mut coolant = ConsumeCoolant::new(self.coolant_use);
            coolant.base = coolant.base.optional(true, true);
            self.block.add_consumer(Consumer::Coolant(coolant));
        }

        // RepairPointBuild's target predicate is evaluated by the real power
        // request dispatch; the consumer stores the original configured usage.
        self.block.add_consumer(Consumer::Power(ConsumePower::new(
            self.power_use,
            0.0,
            false,
        )));
        self.block.clip_size = self
            .block
            .clip_size
            .max(self.block.size as f32 * TILE_SIZE + (self.repair_radius + TILE_SIZE) * 2.0);
        initialize_block(&mut self.block);
    }

    pub fn append_stats(&self, stats: &mut Stats, liquids: &[Liquid], strength_label: &str) {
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
                    liquids: liquids
                        .iter()
                        .filter(|liquid| self.block.consumes_liquid(liquid.id))
                        .map(|liquid| liquid.id)
                        .collect(),
                },
            );
        }
    }
}
