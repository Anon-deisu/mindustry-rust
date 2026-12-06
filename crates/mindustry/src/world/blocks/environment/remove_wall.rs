// Source: core/src/mindustry/world/blocks/environment/RemoveWall.java
use crate::{
    content::Blocks,
    core::World,
    ctype::ContentRef,
    world::{Block, Tile},
};
#[derive(Debug)]
pub struct RemoveWall;
impl RemoveWall {
    pub fn new(block: &mut Block) -> Self {
        block.allow_rectangle_placement = true;
        block.place_effect = "rotateBlock".into();
        block.instant_build = true;
        block.ignore_build_darkness = true;
        block.placeable_liquid = true;
        block.in_editor = false;
        Self
    }
    pub fn can_place_on(&self, tile: &Tile, air: &ContentRef) -> bool {
        &tile.block != air
    }
    pub fn can_replace(&self, other: &Block, air: &ContentRef) -> bool {
        &other.reference() != air && !other.synthetic()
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
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let air = world.block_ref(Blocks::AIR);
        world.set_block_on_tile(
            tile,
            air.clone(),
            0,
            0,
            combat,
            access,
            frame,
            detached_unit.as_deref_mut(),
        )?;
        let overlay = world.resolve_tile(tile).overlay.clone();
        let wall_ore = world.floor(&overlay).unwrap().wall_ore;
        if wall_ore {
            world.set_overlay_on_tile(tile, air, access, combat, frame, detached_unit)?;
        }
        Ok(())
    }
}
