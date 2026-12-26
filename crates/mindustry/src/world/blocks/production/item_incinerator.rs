// Source: core/src/mindustry/world/blocks/production/ItemIncinerator.java
use super::{BuildingLease, ProductionBlock, ProductionContext, ProductionEffect};
use crate::world::{Block, Building, Definition, meta::BlockStatus};

pub struct ItemIncinerator {
    pub effect: String,
    pub effect_chance: f32,
}
impl ItemIncinerator {
    pub fn new(block: &mut Block) -> Self {
        block.update = true;
        block.solid = true;
        Self {
            effect: "incinerateSlag".into(),
            effect_chance: 0.2,
        }
    }
}
pub struct ItemIncineratorBuild {
    pub base: BuildingLease,
}
impl ItemIncineratorBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base: BuildingLease::new(base),
        }
    }
    pub fn status(&self) -> BlockStatus {
        if !self.base.enabled {
            BlockStatus::LogicDisable
        } else if self.base.efficiency > 0.0 {
            BlockStatus::Active
        } else {
            BlockStatus::NoInput
        }
    }
    pub fn accept_item(&self) -> bool {
        self.base.efficiency > 0.0
    }
    pub fn handle_item(
        &mut self,
        definition: &Definition<ProductionBlock>,
        context: &mut impl ProductionContext,
    ) {
        let chance = {
            let config = definition.borrow();
            let ProductionBlock::ItemIncinerator(block) = &*config else {
                unreachable!()
            };
            block.effect_chance
        };
        if context.chance(chance as f64) {
            context.effect(&self.base, ProductionEffect::Incinerate, 0.0, None);
        }
    }
}
