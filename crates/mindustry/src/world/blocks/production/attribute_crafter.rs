// Source: core/src/mindustry/world/blocks/production/AttributeCrafter.java
use super::{
    CrafterModifiers, GenericCrafter, GenericCrafterBuild, ProductionBlock, ProductionContext,
};
use crate::{
    arc::math::Mathf,
    world::{Block, Definition},
};

pub struct AttributeCrafter {
    pub crafter: GenericCrafter,
    pub attribute: usize,
    pub base_efficiency: f32,
    pub max_boost: f32,
    pub min_efficiency: f32,
    pub display_efficiency: bool,
    pub display_scaled_output: bool,
    pub scale_liquid_consumption: bool,
    pub output_scale: f32,
    pub boost_scale: f32,
}
impl AttributeCrafter {
    pub fn new(block: &mut Block) -> Self {
        Self {
            crafter: GenericCrafter::new(block),
            attribute: crate::world::meta::Attribute::HEAT,
            base_efficiency: 1.0,
            max_boost: 1.0,
            min_efficiency: -1.0,
            display_efficiency: true,
            display_scaled_output: true,
            scale_liquid_consumption: false,
            output_scale: 0.0,
            boost_scale: 1.0,
        }
    }
    pub fn can_place_on(&self, attribute_sum: f32) -> bool {
        self.base_efficiency + attribute_sum >= self.min_efficiency
    }
    pub fn efficiency_multiplier(&self, attrsum: f32, environment_attribute: f32) -> f32 {
        self.base_efficiency
            + Mathf::min(self.max_boost, self.boost_scale * attrsum)
            + environment_attribute
    }
    pub fn output_multiplier(&self, attrsum: f32, environment_attribute: f32) -> f32 {
        self.base_efficiency
            + Mathf::min(self.max_boost, self.output_scale * attrsum)
            + environment_attribute
    }
    pub fn modifiers(&self, attrsum: f32, environment_attribute: f32) -> CrafterModifiers {
        CrafterModifiers {
            progress_multiplier: self.efficiency_multiplier(attrsum, environment_attribute),
            output_multiplier: if self.output_scale > 0.0 {
                self.output_multiplier(attrsum, environment_attribute)
            } else {
                1.0
            },
            warmup_target: 1.0,
        }
    }
}

pub struct AttributeCrafterBuild {
    pub crafter: GenericCrafterBuild,
    pub attrsum: f32,
}
impl AttributeCrafterBuild {
    pub fn new(crafter: GenericCrafterBuild) -> Self {
        Self {
            crafter,
            attrsum: 0.0,
        }
    }
    pub fn efficiency_multiplier(
        &self,
        block: &AttributeCrafter,
        environment_attribute: f32,
    ) -> f32 {
        block.efficiency_multiplier(self.attrsum, environment_attribute)
    }
    pub fn output_multiplier(&self, block: &AttributeCrafter, environment_attribute: f32) -> f32 {
        block.output_multiplier(self.attrsum, environment_attribute)
    }
    pub fn efficiency_scale(&self, block: &AttributeCrafter, environment_attribute: f32) -> f32 {
        if block.scale_liquid_consumption {
            self.efficiency_multiplier(block, environment_attribute)
        } else {
            1.0
        }
    }
    pub fn modifiers(
        &self,
        block: &AttributeCrafter,
        environment_attribute: f32,
    ) -> CrafterModifiers {
        block.modifiers(self.attrsum, environment_attribute)
    }
    pub fn picked_up(&mut self) {
        self.attrsum = 0.0;
        self.crafter.warmup = 0.0;
    }
    pub fn on_proximity_update(&mut self, attribute_sum: f32) {
        self.attrsum = attribute_sum;
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        environment_attribute: f32,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        let modifiers = {
            let config = definition.borrow();
            let ProductionBlock::AttributeCrafter(block) = &*config else {
                unreachable!()
            };
            self.modifiers(block, environment_attribute)
        };
        self.crafter
            .update_tile(definition, delta, modifiers, context)?;
        Ok(())
    }
}
