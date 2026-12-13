// Source: core/src/mindustry/world/blocks/sandbox/PowerVoid.java
use crate::world::{
    Block,
    blocks::power::power_block,
    consumers::{ConsumePower, Consumer},
    meta::env,
};

#[derive(Clone, Debug, Default)]
pub struct PowerVoid;
impl PowerVoid {
    pub fn apply(&self, block: &mut Block) {
        power_block::apply(block);
        block.add_consumer(Consumer::Power(ConsumePower::new(f32::MAX, 0.0, false)));
        block.env_enabled = env::ANY;
        block.enable_draw_status = false;
    }
}
