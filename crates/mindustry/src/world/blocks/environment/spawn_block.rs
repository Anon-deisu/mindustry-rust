// Source: core/src/mindustry/world/blocks/environment/SpawnBlock.java
use super::OverlayFloor;
use crate::{ctype::ContentRef, world::Block};

#[derive(Debug)]
pub struct SpawnBlock {
    pub overlay: OverlayFloor,
}
impl SpawnBlock {
    pub fn new(block: &mut Block, air: &ContentRef, registry: &crate::content::ContentRegistry) -> Self {
        let mut overlay = OverlayFloor::new(block, air, registry);
        block.variants = 0;
        overlay.floor.needs_surface = false;
        Self { overlay }
    }
    pub fn draw_in_context(&self, editor_tile: bool) -> bool {
        editor_tile
    }
}
