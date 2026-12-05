// Source: core/src/mindustry/world/blocks/environment/Prop.java
use crate::world::Block;

#[derive(Debug)]
pub struct Prop {
    pub layer: f32,
}
impl Prop {
    pub fn new(block: &mut Block) -> Self {
        block.breakable = true;
        block.always_replace = true;
        block.instant_deconstruct = true;
        block.unit_move_breakable = true;
        block.break_effect = "breakProp".into();
        block.break_sound = "rockBreak".into();
        Self { layer: 32.0 }
    }
}
