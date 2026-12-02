// Source: core/src/mindustry/world/blocks/production/Incinerator.java
use super::{BuildingLease, ProductionContext, ProductionEffect, approach};
use crate::{
    ContentId,
    arc::graphics::Color,
    world::{Block, Building, meta::BlockStatus},
};

#[derive(Clone)]
pub struct Incinerator {
    pub block: Block,
    pub effect: String,
    pub flame_color: Color,
}
impl Incinerator {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.has_power = true;
        block.has_liquids = true;
        block.update = true;
        block.solid = true;
        Self {
            block,
            effect: "fuelburn".into(),
            flame_color: Color::new(1.0, 173.0 / 255.0, 157.0 / 255.0, 1.0),
        }
    }
}
pub struct IncineratorBuild {
    pub base: BuildingLease,
    pub heat: f32,
}
impl IncineratorBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base: BuildingLease::new(base),
            heat: 0.0,
        }
    }
    pub fn update_tile(&mut self, delta: f32) {
        self.heat = approach(self.heat, self.base.efficiency, 0.04 * delta);
    }
    pub fn status(&self) -> BlockStatus {
        if !self.base.enabled {
            BlockStatus::LogicDisable
        } else if self.heat > 0.5 {
            BlockStatus::Active
        } else {
            BlockStatus::NoInput
        }
    }
    pub fn accept_item(&self) -> bool {
        self.heat > 0.5 && self.base.enabled
    }
    pub fn accept_liquid(&self, incinerable: bool) -> bool {
        self.heat > 0.5 && incinerable && self.base.enabled
    }
    pub fn handle_item(&mut self, context: &mut impl ProductionContext) {
        if context.chance(0.3) {
            context.effect(&self.base, ProductionEffect::Incinerate, 0.0, None);
        }
    }
    pub fn handle_liquid(&mut self, context: &mut impl ProductionContext) {
        if context.chance(0.02) {
            context.effect(&self.base, ProductionEffect::Incinerate, 0.0, None);
        }
    }
}
