// Source: core/src/mindustry/world/blocks/environment/OverlayFloor.java
use super::Floor;
use crate::world::BlockKind;
use crate::{ctype::ContentRef, world::Block};

#[derive(Debug)]
pub struct OverlayFloor {
    pub floor: Floor,
}
impl OverlayFloor {
    pub fn new(block: &mut Block, air: &ContentRef, registry: &crate::content::ContentRegistry) -> Self {
        let floor = Floor::new(block, air, registry);
        block.kind = BlockKind::OverlayFloor;
        block.use_color = false;
        Self { floor }
    }
    pub fn can_place_on(&self, block_is_solid: bool) -> bool {
        !self.floor.wall_ore || block_is_solid
    }
}
