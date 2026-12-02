// Source: core/src/mindustry/world/blocks/environment/RemoveOre.java
use super::OverlayFloor;
use crate::{ContentId, core::World, world::Tile};
#[derive(Clone, Debug)]
pub struct RemoveOre {
    pub overlay: OverlayFloor,
}
impl RemoveOre {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut overlay = OverlayFloor::new(id, name);
        let block = &mut overlay.floor.block;
        block.allow_rectangle_placement = true;
        block.instant_build = true;
        block.ignore_build_darkness = true;
        block.placeable_liquid = true;
        block.in_editor = false;
        block.variants = 0;
        Self { overlay }
    }
    pub fn can_place_on(&self, tile: &Tile) -> bool {
        tile.overlay != 0
    }
    pub fn can_replace(&self) -> bool {
        true
    }
    pub fn place_ended(&self, world: &mut World, x: i32, y: i32) {
        world.set_overlay(x, y, 0);
    }
}
