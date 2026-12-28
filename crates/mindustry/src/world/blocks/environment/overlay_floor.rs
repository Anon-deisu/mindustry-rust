// Source: core/src/mindustry/world/blocks/environment/OverlayFloor.java
use super::{Floor, wobble_prop::variant_region};
use crate::{
    ctype::ContentRef,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, BlockKind, Tile, draw::sprite},
};

#[derive(Debug)]
pub struct OverlayFloor {
    pub floor: Floor,
}
impl OverlayFloor {
    pub fn new(block: &mut Block, air: &ContentRef) -> Self {
        let floor = Floor::new(block, air);
        block.kind = BlockKind::OverlayFloor;
        block.use_color = false;
        Self { floor }
    }
    pub fn can_place_on(&self, block_is_solid: bool) -> bool {
        !self.floor.wall_ore || block_is_solid
    }
    /// OverlayFloor draws just its own variant, without Floor's edge pass.
    pub fn draw_base(
        &self,
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let region = if self.floor.autotile {
            regions.region(&block.name)
        } else {
            variant_region(block, tile, regions)
        };
        sprite(draw, &region, tile.worldx(), tile.worldy(), 0.0);
    }
}
