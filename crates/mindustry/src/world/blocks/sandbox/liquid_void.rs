// Source: core/src/mindustry/world/blocks/sandbox/LiquidVoid.java
use crate::{
    ContentId,
    world::{
        Block, Building,
        meta::{BlockGroup, env},
    },
};
#[derive(Clone, Debug, Default)]
pub struct LiquidVoid;
impl LiquidVoid {
    pub fn apply(&self, block: &mut Block) {
        block.has_liquids = true;
        block.solid = true;
        block.update = true;
        block.group = BlockGroup::Liquids;
        block.env_enabled = env::ANY;
        block.liquid_capacity = 10000.;
    }
    pub fn accept_liquid(building: &Building) -> bool {
        building.enabled
    }
    pub fn handle_liquid(building: &mut Building, liquid: &crate::ctype::ContentRef, amount: f32) {
        building
            .liquids
            .as_mut()
            .unwrap()
            .handle_flow(liquid, amount);
    }
    pub fn placed(building: &mut Building) {
        building.liquids.as_mut().unwrap().clear();
    }
}
