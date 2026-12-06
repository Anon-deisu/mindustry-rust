// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java
use super::Floor;
use crate::{ctype::ContentRef, world::Block};

#[derive(Debug)]
pub struct ShallowLiquid {
    pub floor: Floor,
    pub liquid_base: Option<ContentRef>,
    pub floor_base: Option<ContentRef>,
    pub liquid_opacity: f32,
}
impl ShallowLiquid {
    pub fn new(block: &mut Block, air: &ContentRef, registry: &crate::content::ContentRegistry) -> Self {
        Self {
            floor: Floor::new(block, air, registry),
            liquid_base: None,
            floor_base: None,
            liquid_opacity: 0.35,
        }
    }
    /// The arguments are the original source fields read before the target's
    /// mutable borrow; Java set copies these values and retains the two bases.
    pub fn set(
        &mut self,
        block: &mut Block,
        liquid: ContentRef,
        floor: ContentRef,
        variants: i32,
        status: Option<crate::type_::StatusEffectRef>,
        liquid_drop: Option<ContentRef>,
        cache_layer: i32,
    ) {
        self.liquid_base = Some(liquid);
        self.floor_base = Some(floor);
        self.floor.is_liquid = true;
        block.variants = variants;
        self.floor.status = status;
        self.floor.liquid_drop = liquid_drop;
        block.cache_layer = cache_layer;
        self.floor.shallow = true;
    }
}
