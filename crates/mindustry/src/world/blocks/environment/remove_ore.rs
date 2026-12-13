// Source: core/src/mindustry/world/blocks/environment/RemoveOre.java
use super::OverlayFloor;
use crate::{core::World, world::Tile};
use crate::{ctype::ContentRef, world::Block};
#[derive(Debug)]
pub struct RemoveOre {
    pub overlay: OverlayFloor,
}
impl RemoveOre {
    pub fn new(block: &mut Block, air: &ContentRef, registry: &crate::content::ContentRegistry) -> Self {
        let overlay = OverlayFloor::new(block, air, registry);
        block.allow_rectangle_placement = true;
        block.instant_build = true;
        block.ignore_build_darkness = true;
        block.placeable_liquid = true;
        block.in_editor = false;
        block.variants = 0;
        Self { overlay }
    }
    pub fn can_place_on(&self, tile: &Tile, air: &ContentRef) -> bool {
        &tile.overlay != air
    }
    pub fn can_replace(&self) -> bool {
        true
    }
    pub fn place_ended(
        &self,
        world: &mut World,
        x: i32,
        y: i32,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::place_ended_on_tile(world, &tile, access, combat, frame, None)
    }
    pub fn place_ended_on_tile(
        world: &mut World,
        tile: &crate::world::TileRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let air = world.block_ref(crate::content::Blocks::AIR);
        world.set_overlay_on_tile(tile, air, access, combat, frame, detached_unit)
    }
}
