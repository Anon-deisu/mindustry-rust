// Source: core/src/mindustry/world/blocks/environment/StaticProp.java
use super::Prop;
use crate::world::Block;

#[derive(Debug)]
pub struct StaticProp {
    pub prop: Prop,
}
impl StaticProp {
    pub fn new(block: &mut Block) -> Self {
        let prop = Prop::new(block);
        block.draw_dynamic = false;
        block.draw_cached = true;
        Self { prop }
    }
}
