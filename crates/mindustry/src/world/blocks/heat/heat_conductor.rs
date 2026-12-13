// Source: core/src/mindustry/world/blocks/heat/HeatConductor.java
use super::{HeatBlock, HeatConsumer};
use crate::{
    ContentId, EntityId,
    world::{Block, Building},
};
use std::collections::BTreeSet;

pub trait HeatContext {
    fn update_id(&self) -> i64;
    fn calculate_heat(
        &mut self,
        building: &Building,
        side_heat: &mut [f32; 4],
        came_from: &mut BTreeSet<EntityId>,
    ) -> f32;
}
#[derive(Clone)]
pub struct HeatConductor {
    pub drawer: crate::world::draw::Drawer,
    pub block: Block,
    pub visual_max_heat: f32,
    pub split_heat: bool,
}
impl HeatConductor {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.update = true;
        block.solid = true;
        block.rotate = true;
        block.rotate_draw = false;
        block.size = 3;
        block.no_update_disabled = true;
        Self {
            drawer: crate::world::draw::Drawer::default(),
            block,
            visual_max_heat: 15.0,
            split_heat: false,
        }
    }
}
pub struct HeatConductorBuild {
    pub base: Building,
    pub heat: f32,
    pub side_heat: [f32; 4],
    pub came_from: BTreeSet<EntityId>,
    pub last_heat_update: i64,
    pub visual_max_heat: f32,
    pub split_heat: bool,
}
impl HeatConductorBuild {
    pub fn new(base: Building, block: &HeatConductor) -> Self {
        Self {
            base,
            heat: 0.0,
            side_heat: [0.0; 4],
            came_from: BTreeSet::new(),
            last_heat_update: -1,
            visual_max_heat: block.visual_max_heat,
            split_heat: block.split_heat,
        }
    }
    pub fn update_heat(&mut self, block: &HeatConductor, context: &mut impl HeatContext) {
        if self.last_heat_update == context.update_id() {
            return;
        }
        self.last_heat_update = context.update_id();
        self.visual_max_heat = block.visual_max_heat;
        self.split_heat = block.split_heat;
        self.heat = if self.base.enabled {
            context.calculate_heat(&self.base, &mut self.side_heat, &mut self.came_from)
        } else {
            0.0
        };
    }
    pub fn warmup(&self) -> f32 {
        self.heat
    }
}
impl HeatBlock for HeatConductorBuild {
    fn heat(&self) -> f32 {
        self.heat
    }
    fn heat_frac(&self) -> f32 {
        self.heat / self.visual_max_heat / if self.split_heat { 3.0 } else { 1.0 }
    }
}
impl HeatConsumer for HeatConductorBuild {
    fn side_heat(&self) -> &[f32; 4] {
        &self.side_heat
    }
    fn heat_requirement(&self) -> f32 {
        self.visual_max_heat
    }
}
