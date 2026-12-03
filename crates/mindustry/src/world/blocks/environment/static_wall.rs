// Source: core/src/mindustry/world/blocks/environment/StaticWall.java
use super::Prop;
use crate::{arc::math::Mathf, world::Block, ContentId};

#[derive(Clone, Debug)]
pub struct StaticWall {
    pub prop: Prop,
    pub autotile: bool,
    pub autotile_mid_variants: i32,
}
impl StaticWall {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut prop = Prop::new(id, name);
        let block = &mut prop.block;
        block.breakable = false;
        block.always_replace = false;
        block.unit_move_breakable = false;
        block.solid = true;
        block.cache_layer = 8;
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
    pub fn can_replace(&self, other: &Block) -> bool {
        other.is_static() || self.prop.block.can_replace(other)
    }
    pub fn variant(&self, x: i32, y: i32, max: i32) -> i32 {
        let position = ((x as i16 as i32) << 16) | ((y as i16 as u16) as i32);
        Mathf::random_seed_i32(position as i64, 0, (max - 1).max(0))
    }
    pub fn check_autotile_same(&self, other: Option<&Block>) -> bool {
        other.is_some_and(|block| block.id == self.prop.block.id)
    }
    pub fn large_region_matches(
        &self,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        mut block_at: impl FnMut(i32, i32) -> ContentId,
    ) -> bool {
        x < width - 1
            && y < height - 1
            && [(x + 1, y), (x, y + 1), (x, y), (x + 1, y + 1)]
                .iter()
                .all(|&(tx, ty)| block_at(tx, ty) == self.prop.block.id)
    }
}
