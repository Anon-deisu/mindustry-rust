// Source: core/src/mindustry/world/blocks/production/HeatCrafter.java
use super::{CrafterModifiers, GenericCrafter, GenericCrafterBuild, ProductionBlock, ProductionContext};
use crate::world::{Block, Definition, blocks::heat::HeatConsumer};

pub struct HeatCrafter {
    pub crafter: GenericCrafter,
    pub heat_requirement: f32,
    pub overheat_scale: f32,
    pub max_efficiency: f32,
}
impl HeatCrafter {
    pub fn new(block: &mut Block) -> Self {
        Self {
            crafter: GenericCrafter::new(block),
            heat_requirement: 10.0,
            overheat_scale: 1.0,
            max_efficiency: 4.0,
        }
    }
}
pub struct HeatCrafterBuild {
    pub crafter: GenericCrafterBuild,
    pub side_heat: [f32; 4],
    pub heat: f32,
    pub heat_requirement: f32,
}
impl HeatCrafterBuild {
    pub fn new(crafter: GenericCrafterBuild, block: &HeatCrafter) -> Self {
        Self {
            crafter,
            side_heat: [0.0; 4],
            heat: 0.0,
            heat_requirement: block.heat_requirement,
        }
    }
    pub fn warmup_target(&self, block: &HeatCrafter) -> f32 {
        (self.heat / block.heat_requirement).clamp(0.0, 1.0)
    }
    pub fn efficiency_scale(&self, block: &HeatCrafter) -> f32 {
        let over = (self.heat - block.heat_requirement).max(0.0);
        ((self.heat / block.heat_requirement).clamp(0.0, 1.0)
            + over / block.heat_requirement * block.overheat_scale)
            .min(block.max_efficiency)
    }
    pub fn should_consume(&self, block: &HeatCrafter, definition: &Block) -> bool {
        (block.heat_requirement <= 0.0 || self.heat > 0.0)
            && self
                .crafter
                .should_consume(&block.crafter, definition, CrafterModifiers::default())
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        heat: f32,
        side_heat: [f32; 4],
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        self.heat = heat;
        self.side_heat = side_heat;
        let modifiers = {
            let config = definition.borrow();
            let ProductionBlock::HeatCrafter(block) = &*config else { unreachable!() };
            CrafterModifiers {
                warmup_target: self.warmup_target(block),
                ..CrafterModifiers::default()
            }
        };
        self.crafter
            .update_tile(definition, delta, modifiers, context)?;
        Ok(())
    }
}
impl HeatConsumer for HeatCrafterBuild {
    fn side_heat(&self) -> &[f32; 4] {
        &self.side_heat
    }
    fn heat_requirement(&self) -> f32 {
        self.heat_requirement
    }
}
