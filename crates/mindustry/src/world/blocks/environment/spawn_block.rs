// Source: core/src/mindustry/world/blocks/environment/SpawnBlock.java
use super::OverlayFloor;
use crate::ContentId;

#[derive(Clone, Debug)]
pub struct SpawnBlock {
    pub overlay: OverlayFloor,
}
impl SpawnBlock {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut overlay = OverlayFloor::new(id, name);
        overlay.floor.block.variants = 0;
        overlay.floor.needs_surface = false;
        Self { overlay }
    }
    pub fn draw_in_context(&self, editor_tile: bool) -> bool {
        editor_tile
    }
}
