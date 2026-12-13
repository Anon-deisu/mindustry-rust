// Source: core/src/mindustry/world/blocks/power/SolarGenerator.java
use super::{
    power_generator::{GeneratorBuild, PowerGenerator},
    runtime::PowerEnvironment,
};
use crate::world::{Block, meta::Attribute};
#[derive(Clone, Debug, Default)]
pub struct SolarGenerator {
    pub generator: PowerGenerator,
}
impl SolarGenerator {
    pub fn apply(&self, block: &mut Block) {
        self.generator.apply(block);
        block.flags.clear();
        block.env_enabled = -1;
    }
    pub fn update(
        &self,
        state: &mut GeneratorBuild,
        enabled: bool,
        environment: &PowerEnvironment,
    ) {
        state.production_efficiency = if enabled {
            environment.solar_multiplier
                * (environment.attributes.get(Attribute::LIGHT)
                    + if environment.lighting {
                        1.0 - environment.ambient_alpha
                    } else {
                        1.0
                    })
                .max(0.0)
        } else {
            0.0
        };
    }
}
