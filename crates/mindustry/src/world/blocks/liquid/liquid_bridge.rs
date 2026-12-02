// Source: core/src/mindustry/world/blocks/liquid/LiquidBridge.java
use crate::world::blocks::distribution::item_bridge::{ItemBridge, ItemBridgeBuild};
use crate::{
    TilePosition,
    core::World,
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
    pub fn update(
        &self,
        state: &mut ItemBridgeBuild,
        world: &mut World,
        position: TilePosition,
        delta: f32,
    ) {
        let current = world
            .build_at(position)
            .unwrap()
            .liquids
            .as_ref()
            .unwrap()
            .current();
        if let Some(other) = state.update_base(&self.bridge, world, position, delta) {
            if state.warmup >= 0.25 {
                state.moved |= world.move_liquid(position, other, current) > 0.05;
            }
        } else {
            world.dump_liquid_scaled(position, current, 1.0);
        }
    }
}
