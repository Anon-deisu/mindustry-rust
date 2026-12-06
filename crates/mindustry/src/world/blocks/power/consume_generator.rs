// Source: core/src/mindustry/world/blocks/power/ConsumeGenerator.java
use super::power_generator::{GeneratorBuild, PowerGenerator};
use crate::{ContentId, type_::LiquidStack, world::Block};
use std::collections::BTreeMap;
#[derive(Clone, Debug)]
pub struct ConsumeGenerator {
    pub filter_item: Option<crate::world::consumers::ConsumerRef>,
    pub filter_liquid: Option<crate::world::consumers::ConsumerRef>,
    pub generator: PowerGenerator,
    pub item_duration: f32,
    pub warmup_speed: f32,
    pub effect_chance: f32,
    pub generate_effect: String,
    pub consume_effect: String,
    pub generate_effect_range: f32,
    pub base_light_radius: f32,
    pub output_liquid: Option<LiquidStack>,
    pub explode_on_full: bool,
    pub item_duration_multipliers: crate::type_::item::ItemMultiplierMap,
}
impl Default for ConsumeGenerator {
    fn default() -> Self {
        Self {
            filter_item: None,
            filter_liquid: None,
            generator: PowerGenerator::default(),
            item_duration: 120.0,
            warmup_speed: 0.05,
            effect_chance: 0.01,
            generate_effect: "none".into(),
            consume_effect: "none".into(),
            generate_effect_range: 3.0,
            base_light_radius: 65.0,
            output_liquid: None,
            explode_on_full: false,
            item_duration_multipliers: Default::default(),
        }
    }
}
impl ConsumeGenerator {
    pub fn apply(&self, block: &mut Block) {
        self.generator.apply(block);
    }
    pub fn init(&mut self, block: &mut Block) {
        self.after_patch(block);
        if let Some(output) = &self.output_liquid {
            block.outputs_liquid = true;
            block.has_liquids = true;
            if self.explode_on_full && self.generator.explosion_puddle_liquid.is_none() {
                self.generator.explosion_puddle_liquid = Some(output.liquid.clone());
            }
        }
        block.emit_light = true;
        block.light_radius = self.base_light_radius * block.size as f32;
    }
    pub fn after_patch(&mut self, block: &mut Block) {
        self.filter_item = block.find_consumer(|consumer| consumer.is_item_filter());
        self.filter_liquid = block.find_consumer(|consumer| consumer.is_liquid_filter());
        if let Some(consumer) = &self.filter_item {
            match &mut *consumer.borrow_mut() {
                crate::world::consumers::Consumer::ItemEfficiency(c) => {
                    c.item_duration_multipliers = Some(self.item_duration_multipliers.clone())
                }
                crate::world::consumers::Consumer::ItemFlammable(c) => {
                    c.item_duration_multipliers = Some(self.item_duration_multipliers.clone())
                }
                crate::world::consumers::Consumer::ItemExplosive(c) => {
                    c.item_duration_multipliers = Some(self.item_duration_multipliers.clone())
                }
                crate::world::consumers::Consumer::ItemCharged(c) => {
                    c.item_duration_multipliers = Some(self.item_duration_multipliers.clone())
                }
                crate::world::consumers::Consumer::ItemRadioactive(c) => {
                    c.item_duration_multipliers = Some(self.item_duration_multipliers.clone())
                }
                _ => {}
            }
        }
    }
}
#[derive(Clone, Debug)]
pub struct ConsumeGeneratorBuild {
    pub generator: GeneratorBuild,
    pub warmup: f32,
    pub total_time: f32,
    pub efficiency_multiplier: f32,
    pub item_duration_multiplier: f32,
}
impl Default for ConsumeGeneratorBuild {
    fn default() -> Self {
        Self {
            generator: GeneratorBuild::default(),
            warmup: 0.0,
            total_time: 0.0,
            efficiency_multiplier: 1.0,
            item_duration_multiplier: 1.0,
        }
    }
}
