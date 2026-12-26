// Source: core/src/mindustry/world/blocks/environment/TreeBlock.java
use super::wobble_prop::{variant_region, wobble};
use crate::{
    arc::math::Mathf,
    graphics::{
        draw::{DrawList, RegionSource},
        layer::Layer,
    },
    world::{draw::sprite, Block, Tile},
    ContentId,
};
#[derive(Clone, Debug)]
pub struct TreeBlock {
    pub block: Block,
    pub shadow_offset: f32,
}
impl TreeBlock {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.solid = true;
        block.clip_size = 90.0;
        block.custom_shadow = true;
        Self {
            block,
            shadow_offset: -4.0,
        }
    }
    pub fn draw_base(
        &self,
        tile: &Tile,
        time: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let (x, y) = (tile.worldx(), tile.worldy());
        let rotation = Mathf::random_seed_int(tile.pos() as i64, 0, 4) as f32 * 90.0
            + Mathf::sin_scaled(time + x, 50.0, 0.5)
            + Mathf::sin_scaled(time - y, 65.0, 0.9)
            + Mathf::sin_scaled(time + y - x, 85.0, 0.9);
        let region = regions.region(&self.block.name);
        let shadow = shadow_name(&self.block, tile);
        if regions.has_region(&shadow) {
            draw.z = Layer::POWER - 1.0;
            sprite(
                draw,
                &regions.region(&shadow),
                x + self.shadow_offset,
                y + self.shadow_offset,
                rotation,
            );
        }
        let variant = variant_region(&self.block, tile, regions);
        draw.z = Layer::POWER + 1.0;
        wobble(
            draw,
            &variant,
            x,
            y,
            region.width * region.scale,
            region.height * region.scale,
            rotation,
            time,
            30.0,
            0.2,
            1.0,
            1.0,
        );
    }
    /// TreeBlock draws its custom shadow in drawBase, not Block.drawShadow.
    pub fn draw_shadow(&self, _tile: &Tile, _draw: &mut DrawList) {}
}
pub(super) fn shadow_name(block: &Block, tile: &Tile) -> String {
    if block.variants == 0 {
        format!("{}-shadow", block.name)
    } else {
        format!(
            "{}-shadow{}",
            block.name,
            Mathf::random_seed_int(tile.pos() as i64, 0, block.variants - 1) + 1
        )
    }
}
