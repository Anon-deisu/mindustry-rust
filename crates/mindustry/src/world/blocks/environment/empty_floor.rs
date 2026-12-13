// Source: core/src/mindustry/world/blocks/environment/EmptyFloor.java
use super::Floor;
use crate::{ctype::ContentRef, world::Block};

#[derive(Debug)]
pub struct EmptyFloor {
    pub floor: Floor,
}
impl EmptyFloor {
    pub fn new(block: &mut Block, air: &ContentRef, registry: &crate::content::ContentRegistry) -> Self {
        let mut floor = Floor::new(block, air, registry);
        block.variants = 0;
        floor.can_shadow = false;
        block.placeable_on = false;
        block.solid = true;
        floor.draw_edge_out = false;
        floor.supports_being_overlaid = false;
        Self { floor }
    }
}
