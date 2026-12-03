// Source: core/src/mindustry/world/blocks/environment/RemoveWall.java
use crate::{
    core::World,
    world::{Block, Tile},
    ContentId,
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
    pub fn place_ended(
        &self,
        world: &mut World,
        x: i32,
        y: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::place_ended_on_tile(world, &tile, combat, access, frame, None)
    }
    pub fn place_ended_on_tile(
        world: &mut World,
        tile: &crate::world::TileRef,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        world.set_block_on_tile(tile, 0, 0, 0, combat, access, frame, detached_unit)?;
        let overlay = world.resolve_tile(tile).overlay;
        if world.floors[&overlay].wall_ore {
            world.set_overlay_on_tile(tile, 0);
        }
        Ok(())
    }
}
