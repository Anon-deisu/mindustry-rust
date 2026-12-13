// Source: core/src/mindustry/world/blocks/environment/EmptyFloor.java
use super::Floor;
use crate::ContentId;

#[derive(Clone, Debug)]
pub struct EmptyFloor {
    pub floor: Floor,
}
impl EmptyFloor {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut floor = Floor::new(id, name);
        floor.block.variants = 0;
        floor.can_shadow = false;
        floor.block.placeable_on = false;
        floor.block.solid = true;
        floor.draw_edge_out = false;
        floor.supports_being_overlaid = false;
        Self { floor }
    }
}
