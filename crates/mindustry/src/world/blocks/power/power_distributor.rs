// Source: core/src/mindustry/world/blocks/power/PowerDistributor.java
use crate::world::Block;
pub fn apply(block: &mut Block) {
    super::power_block::apply(block);
    block.consumes_power = false;
    block.outputs_power = true;
}
