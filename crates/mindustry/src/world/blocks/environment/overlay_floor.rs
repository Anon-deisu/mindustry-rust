// Source: core/src/mindustry/world/blocks/environment/OverlayFloor.java
use super::Floor;
use super::wobble_prop::variant_region;
use crate::{
    graphics::draw::{DrawList, RegionSource},
    world::{BlockKind, Tile, draw::sprite},
};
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
    pub fn draw_base(
        &self,
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        sprite(draw, &variant_region(block, tile, regions), tile.worldx(), tile.worldy(), 0.0);
    }
    pub fn can_place_on(&self, block_is_solid: bool) -> bool {
        !self.floor.wall_ore || block_is_solid
    }
}
