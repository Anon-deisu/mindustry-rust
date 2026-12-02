// Source: core/src/mindustry/world/blocks/production/ItemIncinerator.java
use super::{BuildingLease, ProductionContext, ProductionEffect};
use crate::{
    ContentId,
    world::{Block, Building, meta::BlockStatus},
};

#[derive(Clone)]
pub struct ItemIncinerator {
    pub block: Block,
    pub effect: String,
    pub effect_chance: f32,
}
impl ItemIncinerator {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.update = true;
        block.solid = true;
        Self {
            block,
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
    pub fn handle_item(&mut self, block: &ItemIncinerator, context: &mut impl ProductionContext) {
        if context.chance(block.effect_chance as f64) {
            context.effect(&self.base, ProductionEffect::Incinerate, 0.0, None);
        }
    }
}
