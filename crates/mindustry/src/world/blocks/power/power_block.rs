// Source: core/src/mindustry/world/blocks/power/PowerBlock.java
use crate::world::{Block, meta::BlockGroup};
pub fn apply(block: &mut Block) {
    block.update = true;
    block.solid = true;
    block.has_power = true;
    block.group = BlockGroup::Power;
}
