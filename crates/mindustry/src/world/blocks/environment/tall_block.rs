// Source: core/src/mindustry/world/blocks/environment/TallBlock.java
use super::{tree_block::shadow_name, wobble_prop::variant_region};
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::{
        draw::{DrawList, RegionSource},
        layer::Layer,
    },
    world::{draw::sprite, Block, Tile},
};
#[derive(Debug)]
pub struct TallBlock {
    pub shadow_offset: f32,
    pub(crate) variant_shadows: Option<Vec<String>>,
    pub layer: f32,
    pub shadow_layer: f32,
    pub rotation_rand: f32,
    pub shadow_alpha: f32,
}
impl TallBlock {
    pub fn new(block: &mut Block) -> Self {
        block.solid = true;
        block.clip_size = 90.0;
        block.custom_shadow = true;
        Self {
            shadow_offset: -3.0,
            variant_shadows: None,
            layer: Layer::POWER + 1.0,
            shadow_layer: Layer::POWER - 1.0,
            rotation_rand: 20.0,
            shadow_alpha: 0.6,
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        block.has_shadow = true;
    }
    pub fn draw_base(&self, block: &Block, tile: &Tile, regions: &impl RegionSource, draw: &mut DrawList) {
        let rotation =
            Mathf::random_seed_range(tile.pos().wrapping_add(1) as i64, self.rotation_rand);
        draw.z = self.shadow_layer;
        draw.color = Color::new(0.0, 0.0, 0.0, self.shadow_alpha);
        sprite(
            draw,
            &regions.region(&shadow_name(block, tile, self.variant_shadows.as_deref())),
            tile.worldx() + self.shadow_offset,
            tile.worldy() + self.shadow_offset,
            rotation,
        );
        draw.color = Color::WHITE;
        draw.z = self.layer;
        sprite(
            draw,
            &variant_region(block, tile, regions),
            tile.worldx(),
            tile.worldy(),
            rotation,
        );
    }
    /// TallBlock draws its custom shadow in drawBase, not Block.drawShadow.
    pub fn draw_shadow(&self, _tile: &Tile, _draw: &mut DrawList) {}
}
