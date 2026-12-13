// Source: core/src/mindustry/world/blocks/environment/TreeBlock.java
use super::wobble_prop::{variant_region, wobble};
use crate::{
    arc::math::Mathf,
    graphics::{
        draw::{DrawList, RegionSource},
        layer::Layer,
    },
    world::{draw::sprite, Block, Tile},
};
#[derive(Debug)]
pub struct TreeBlock {
    pub shadow_offset: f32,
    pub(crate) variant_shadows: Option<Vec<String>>,
}
impl TreeBlock {
    pub fn new(block: &mut Block) -> Self {
        block.solid = true;
        block.clip_size = 90.0;
        block.custom_shadow = true;
        Self {
            shadow_offset: -4.0,
            variant_shadows: None,
        }
    }
    pub fn draw_base(
        &self,
        block: &Block,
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
        // Block.load makes variant 1 the main region. TreeBlock uses its
        // dimensions even when the seeded UVs come from another variant.
        let region = if block.variants == 0 {
            regions.region(&block.name)
        } else {
            regions.region(&format!("{}1", block.name))
        };
        let shadow = regions.region(&shadow_name(block, tile, self.variant_shadows.as_deref()));
        if regions.is_found(&shadow) {
            draw.z = Layer::POWER - 1.0;
            sprite(
                draw,
                &shadow,
                x + self.shadow_offset,
                y + self.shadow_offset,
                rotation,
            );
        }
        let variant = variant_region(block, tile, regions);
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
pub(super) fn shadow_name(block: &Block, tile: &Tile, declared: Option<&[String]>) -> String {
    if block.variants == 0 {
        format!("{}-shadow", block.name)
    } else if let Some(declared) = declared {
        let index = Mathf::random_seed_int(tile.pos() as i64, 0, (declared.len() as i32 - 1).max(0));
        declared[index as usize].clone()
    } else {
        format!(
            "{}-shadow{}",
            block.name,
            Mathf::random_seed_int(tile.pos() as i64, 0, block.variants - 1) + 1
        )
    }
}
