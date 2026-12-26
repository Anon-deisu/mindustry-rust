// Source: core/src/mindustry/world/blocks/environment/RemoveWall.java
use crate::{
    ContentId,
    core::World,
    world::{Block, Tile},
};
#[derive(Clone, Debug)]
pub struct RemoveWall {
    pub block: Block,
}
impl RemoveWall {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.allow_rectangle_placement = true;
        block.instant_build = true;
        block.ignore_build_darkness = true;
        block.placeable_liquid = true;
        block.in_editor = false;
        Self { block }
    }
    pub fn can_place_on(&self, tile: &Tile) -> bool {
        tile.block != 0
    }
    pub fn can_replace(&self, other: &Block) -> bool {
        other.id != 0 && !other.synthetic()
    }
    pub fn place_ended(&self, world: &mut World, x: i32, y: i32) {
        world.set_block(x, y, 0, 0, 0);
        let overlay = world.tile(x, y).unwrap().overlay;
        if world.floors[&overlay].wall_ore {
            world.set_overlay(x, y, 0);
        }
    }
}
