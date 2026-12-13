// Source: core/src/mindustry/world/blocks/production/HeatCrafter.java
use super::{CrafterModifiers, GenericCrafter, GenericCrafterBuild, ProductionBlock, ProductionContext};
use crate::arc::math::Mathf;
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
    pub(super) fn efficiency_scale(&self, heat: f32) -> f32 {
        let over = Mathf::max(heat - self.heat_requirement, 0.0);
        Mathf::min(
            Mathf::clamp(heat / self.heat_requirement)
                + over / self.heat_requirement * self.overheat_scale,
            self.max_efficiency,
        )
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
        Mathf::clamp(self.heat / block.heat_requirement)
    }
    pub fn efficiency_scale(&self, block: &HeatCrafter) -> f32 {
        block.efficiency_scale(self.heat)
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
            self.heat_requirement = block.heat_requirement;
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
