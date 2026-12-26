// Source: core/src/mindustry/world/blocks/environment/OverlayFloor.java
use super::Floor;
use crate::{ContentId, world::BlockKind};

#[derive(Clone, Debug)]
pub struct OverlayFloor {
    pub floor: Floor,
}
impl OverlayFloor {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut floor = Floor::new(id, name);
        floor.block.kind = BlockKind::OverlayFloor;
        floor.block.use_color = false;
        Self { floor }
    }
    pub fn can_place_on(&self, block_is_solid: bool) -> bool {
        !self.floor.wall_ore || block_is_solid
    }
}
