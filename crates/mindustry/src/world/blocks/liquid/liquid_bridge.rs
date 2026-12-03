// Source: core/src/mindustry/world/blocks/liquid/LiquidBridge.java
use crate::world::blocks::distribution::item_bridge::ItemBridge;
use crate::{
    world::{Block, meta::BlockGroup},
};
#[derive(Clone, Debug, Default)]
pub struct LiquidBridge {
    pub bridge: ItemBridge,
}
impl LiquidBridge {
    pub fn apply(&self, block: &mut Block) {
        self.bridge.apply(block);
        block.has_items = false;
        block.has_liquids = true;
        block.outputs_liquid = true;
        block.can_overdrive = false;
        block.group = BlockGroup::Liquids;
        block.env_enabled = -1;
    }
}
