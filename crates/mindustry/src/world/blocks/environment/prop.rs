// Source: core/src/mindustry/world/blocks/environment/Prop.java
use crate::{world::Block, ContentId};

#[derive(Clone, Debug)]
pub struct Prop {
    pub block: Block,
    pub layer: f32,
}
impl Prop {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.breakable = true;
        block.always_replace = true;
        block.instant_deconstruct = true;
        block.unit_move_breakable = true;
        block.break_effect = "breakProp".into();
        block.break_sound = "rockBreak".into();
        Self { block, layer: 32.0 }
    }
}
