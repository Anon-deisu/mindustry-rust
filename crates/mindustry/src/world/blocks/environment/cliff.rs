// Source: core/src/mindustry/world/blocks/environment/Cliff.java
use crate::{
    arc::graphics::Color,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, Tile, draw::sprite},
};
#[derive(Debug)]
pub struct Cliff {
    pub size: f32,
    pub(crate) declared_regions: Vec<String>,
}
impl Cliff {
    pub fn new(block: &mut Block) -> Self {
        block.breakable = false;
        block.always_replace = false;
        block.solid = true;
        block.cache_layer = 8;
        block.fills_tile = false;
        block.has_shadow = false;
        Self { size: 11.0, declared_regions: Vec::new() }
    }
    pub fn draw_base(
        &self,
        _block: &Block,
        tile: &Tile,
        floor_color: Color,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        draw.color = floor_color;
        draw.color.mul(1.6);
        sprite(
            draw,
            &regions.region(&format!("cliffmask{}", tile.data as u8)),
            tile.worldx(),
            tile.worldy(),
            0.0,
        );
        draw.color = Color::WHITE;
    }
    pub fn minimap_color(&self, mut floor_color: Color) -> u32 {
        floor_color.mul(1.2);
        floor_color.rgba()
    }
}
