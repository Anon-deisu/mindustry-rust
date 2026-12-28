// Source: core/src/mindustry/world/blocks/environment/StaticWall.java
use super::Prop;
use crate::{
    arc::math::Mathf, core::World, ctype::ContentRef, graphics::cache_layer::CacheLayer,
    world::Block,
};

#[derive(Debug)]
pub struct StaticWall {
    pub prop: Prop,
    pub autotile: bool,
    pub autotile_mid_variants: i32,
}
impl StaticWall {
    pub fn new(block: &mut Block) -> Self {
        let prop = Prop::new(block);
        block.breakable = false;
        block.always_replace = false;
        block.unit_move_breakable = false;
        block.solid = true;
        block.cache_layer = CacheLayer::WALLS;
        block.variants = 2;
        block.allow_rectangle_placement = true;
        block.instant_build = true;
        block.ignore_build_darkness = true;
        block.placeable_liquid = true;
        block.place_effect = "rotateBlock".into();
        Self {
            prop,
            autotile: false,
            autotile_mid_variants: 1,
        }
    }
    pub fn can_replace(&self, world: &World, block: &Block, other: &Block) -> bool {
        world.static_wall(&other.reference()).is_some() || block.can_replace(other)
    }
    pub fn variant(&self, x: i32, y: i32, max: i32) -> i32 {
        let position = ((x as i16 as i32) << 16) | ((y as i16 as u16) as i32);
        Mathf::random_seed_i32(position as i64, 0, (max - 1).max(0))
    }
    pub fn check_autotile_same(&self, reference: &ContentRef, other: Option<&Block>) -> bool {
        other.is_some_and(|block| &block.reference() == reference)
    }
    pub fn large_region_matches(
        &self,
        reference: &ContentRef,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        mut block_at: impl FnMut(i32, i32) -> ContentRef,
    ) -> bool {
        x < width - 1
            && y < height - 1
            && [(x + 1, y), (x, y + 1), (x, y), (x + 1, y + 1)]
                .iter()
                .all(|&(tx, ty)| &block_at(tx, ty) == reference)
    }
}
