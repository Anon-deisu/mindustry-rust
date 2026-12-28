// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
use super::UnitDefinition;
use crate::world::meta::{Stat, StatUnit, StatValue, Stats};
impl UnitDefinition {
    pub fn stats_time_period(&self) -> Option<f32> {
        match self {
            Self::Reconstructor(config) => Some(config.construct_time),
            Self::Block(_) | Self::Factory(_) | Self::Assembler(_) | Self::AssemblerModule(_) => {
                None
            }
        }
    }
    pub fn set_stats(&self, stats: &mut Stats) {
        match self {
            Self::Block(_) => {}
            Self::Factory(config) => {
                stats.remove(&Stat::ITEM_CAPACITY);
                stats.add(
                    Stat::OUTPUT,
                    StatValue::UnitPlans {
                        plans: config
                            .plans
                            .iter()
                            .map(|plan| (plan.unit, plan.time, plan.requirements.clone()))
                            .collect(),
                    },
                );
            }
            Self::Reconstructor(config) => {
                stats.add_number(
                    Stat::PRODUCTION_TIME,
                    config.construct_time / 60.0,
                    StatUnit::SECONDS,
                );
                stats.add(
                    Stat::OUTPUT,
                    StatValue::UnitUpgrades {
                        upgrades: config.upgrades.clone(),
                    },
                );
            }
            Self::Assembler(config) => stats.add(
                Stat::OUTPUT,
                StatValue::AssemblerPlans {
                    plans: config
                        .plans
                        .iter()
                        .map(|plan| {
                            (
                                plan.unit,
                                plan.time,
                                plan.requirements.clone(),
                                plan.item_req.clone(),
                                plan.liquid_req.clone(),
                            )
                        })
                        .collect(),
                },
            ),
            Self::AssemblerModule(config) => stats.add_value(Stat::MODULE_TIER, config.tier as f32),
        }
    }
}
