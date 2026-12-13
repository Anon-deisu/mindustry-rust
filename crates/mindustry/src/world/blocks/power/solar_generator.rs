// Source: core/src/mindustry/world/blocks/power/SolarGenerator.java
use super::{
    power_generator::{GeneratorBuild, PowerGenerator},
    runtime::PowerEnvironment,
};
use crate::{arc::math::Mathf, game::GameState, world::{Block, meta::Attribute}};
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
            Self::efficiency(
                environment.solar_multiplier, environment.attributes.get(Attribute::LIGHT),
                environment.lighting, environment.ambient_alpha,
            )
        } else {
            0.0
        };
    }

    /// Unit payloads update before the building pass refreshes PowerEnvironment.
    pub(crate) fn update_in_frame(&self, state: &mut GeneratorBuild, enabled: bool, game: &GameState) {
        state.production_efficiency = if enabled {
            let rules = game.rules.borrow();
            Self::efficiency(
                rules.solar_multiplier, game.env_attrs.get(Attribute::LIGHT),
                rules.lighting, rules.ambient_light.a,
            )
        } else {
            0.0
        };
    }

    fn efficiency(multiplier: f32, light: f32, lighting: bool, ambient_alpha: f32) -> f32 {
        multiplier * Mathf::max_zero(light + if lighting { 1.0 - ambient_alpha } else { 1.0 })
    }
}
