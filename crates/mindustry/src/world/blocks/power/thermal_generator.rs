// Source: core/src/mindustry/world/blocks/power/ThermalGenerator.java
use super::power_generator::{GeneratorBuild, PowerGenerator};
use crate::{
    type_::LiquidStack,
    world::{Block, meta::Attribute},
};
#[derive(Clone, Debug)]
pub struct ThermalGenerator {
    pub generator: PowerGenerator,
    pub generate_effect: String,
    pub effect_chance: f32,
    pub min_efficiency: f32,
    pub display_efficiency_scale: f32,
    pub display_efficiency: bool,
    pub output_liquid: Option<LiquidStack>,
    pub attribute: usize,
}
impl Default for ThermalGenerator {
    fn default() -> Self {
        Self {
            generator: PowerGenerator::default(),
            generate_effect: "none".into(),
            effect_chance: 0.05,
            min_efficiency: 0.0,
            display_efficiency_scale: 1.0,
            display_efficiency: true,
            output_liquid: None,
            attribute: Attribute::HEAT,
        }
    }
}
impl ThermalGenerator {
    pub fn apply(&self, block: &mut Block) {
        self.generator.apply(block);
        block.no_update_disabled = true;
    }
    pub fn init(&self, block: &mut Block) {
        self.init_before_block(block);
        self.init_after_block(block);
    }
    pub(crate) fn init_before_block(&self, block: &mut Block) {
        self.init_output(block);
        block.emit_light = true;
    }
    pub(crate) fn init_after_block(&self, block: &mut Block) {
        block.light_clip_size = block.light_clip_size.max(45.0 * block.size as f32 * 4.0);
    }
    /// Reapply the liquid output flags after a content patch.
    ///
    /// ThermalGenerator.java overrides `afterPatch()` for this exact case:
    /// patches may set `outputLiquid` after `init()` has already run.
    pub fn after_patch(&self, block: &mut Block) {
        self.init_output(block);
    }
    fn init_output(&self, block: &mut Block) {
        if self.output_liquid.is_some() {
            block.outputs_liquid = true;
            block.has_liquids = true;
        }
    }
    pub fn displayed_power_production(&self) -> f32 {
        self.generator.power_production / self.display_efficiency_scale
    }
    pub fn can_place_on(&self, attribute_sum: f32) -> bool {
        attribute_sum > self.min_efficiency
    }
}
#[derive(Clone, Debug, Default)]
pub struct ThermalGeneratorBuild {
    pub generator: GeneratorBuild,
    pub sum: f32,
}
impl ThermalGeneratorBuild {
    pub fn after_picked_up(&mut self) {
        self.sum = 0.0;
    }
}
