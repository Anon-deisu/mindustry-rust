// Source: core/src/mindustry/maps/filters/NoiseFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider, generate_filter::noise};
use crate::ctype::ContentRef;

#[derive(Clone, Debug)]
pub struct NoiseFilter {
    pub seed: i32,
    pub scale: f32,
    pub threshold: f32,
    pub octaves: f32,
    pub falloff: f32,
    pub tilt: f32,
    pub floor: ContentRef,
    pub block: ContentRef,
    pub target: ContentRef,
}

impl NoiseFilter {
    pub fn new(stone: ContentRef, stone_wall: ContentRef, air: ContentRef) -> Self {
        Self {
            seed: 0,
            scale: 40.0,
            threshold: 0.5,
            octaves: 3.0,
            falloff: 0.5,
            tilt: 0.0,
            floor: stone,
            block: stone_wall,
            target: air,
        }
    }
}

impl GenerateFilter for NoiseFilter {
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        _tiles: &impl TileProvider,
        content: &impl FilterContent,
    ) {
        let noise = noise(
            self.seed,
            input.x as f32,
            input.y as f32 + input.x as f32 * self.tilt,
            self.scale,
            1.0,
            self.octaves,
            self.falloff,
        );
        if noise > self.threshold
            && (self.target == content.air()
                || input.floor == self.target
                || input.block == self.target)
        {
            if self.floor != content.air() {
                input.floor = self.floor.clone();
            }
            if self.block != content.air()
                && input.block != content.air()
                && !content.synthetic(&input.block)
            {
                input.block = self.block.clone();
            }
        }
    }
}
