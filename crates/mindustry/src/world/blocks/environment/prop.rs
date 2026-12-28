// Source: core/src/mindustry/world/blocks/environment/Prop.java
use super::wobble_prop::variant_region;
use crate::{
    graphics::{
        Layer,
        draw::{DrawList, RegionSource},
    },
    world::{Block, Tile, draw::sprite},
};

#[derive(Debug)]
pub struct Prop {
    pub layer: f32,
}
impl Prop {
    pub fn new(block: &mut Block) -> Self {
        block.breakable = true;
        block.always_replace = true;
        block.instant_deconstruct = true;
        block.unit_move_breakable = true;
        block.break_effect = "breakProp".into();
        block.break_sound = "rockBreak".into();
        Self {
            layer: Layer::BLOCK_PROP,
        }
    }
    pub fn draw_base(
        &self,
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        draw.z = self.layer;
        sprite(
            draw,
            &variant_region(block, tile, regions),
            tile.worldx(),
            tile.worldy(),
            0.0,
        );
    }
}
