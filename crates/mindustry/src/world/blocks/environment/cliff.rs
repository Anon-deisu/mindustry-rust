// Source: core/src/mindustry/world/blocks/environment/Cliff.java
use crate::{
    ContentId,
    arc::graphics::Color,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, Tile, draw::sprite},
};
#[derive(Clone, Debug)]
pub struct Cliff {
    pub block: Block,
    pub size: f32,
}
impl Cliff {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.breakable = false;
        block.always_replace = false;
        block.solid = true;
        block.cache_layer = 8;
        block.fills_tile = false;
        block.has_shadow = false;
        Self { block, size: 11.0 }
    }
    pub fn draw_base(
        &self,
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
