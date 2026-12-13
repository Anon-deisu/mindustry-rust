// Source: core/src/mindustry/maps/filters/ScatterFilter.java
use crate::{ContentId, arc::math::Mathf, world::Tiles};
use super::{FilterContent, GenerateFilter, GenerateInput};

#[derive(Clone, Debug)]
pub struct ScatterFilter {
    pub seed: i32,
    pub chance: f32,
    pub floor_onto: ContentId,
    pub floor: ContentId,
    pub block: ContentId,
}

impl ScatterFilter {
    pub fn new(air: ContentId) -> Self { Self { seed: 0, chance: 0.013, floor_onto: air, floor: air, block: air } }
    fn chance_at(&self, x: i32, y: i32) -> f32 {
        let packed = ((x as i64) << 32) | y.wrapping_add(self.seed) as u32 as i64;
        Mathf::random_seed(packed)
    }
}

impl GenerateFilter for ScatterFilter {
    fn apply_tile(&self, input: &mut GenerateInput, _tiles: &Tiles, content: &impl FilterContent) {
        if self.block != content.air() && (input.floor == self.floor_onto || self.floor_onto == content.air())
            && input.block == content.air() && self.chance_at(input.x, input.y) <= self.chance {
            if content.is_overlay(self.block) { input.overlay = self.block; } else { input.block = self.block; }
        }
        if self.floor != content.air() && (input.floor == self.floor_onto || self.floor_onto == content.air())
            && self.chance_at(input.x, input.y) <= self.chance { input.floor = self.floor; }
    }
}
