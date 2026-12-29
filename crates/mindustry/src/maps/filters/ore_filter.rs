// Source: core/src/mindustry/maps/filters/OreFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider, generate_filter::noise};
use crate::ctype::ContentRef;

#[derive(Clone, Debug)]
pub struct OreFilter {
    pub seed: i32,
    pub scale: f32,
    pub threshold: f32,
    pub octaves: f32,
    pub falloff: f32,
    pub tilt: f32,
    pub ore: ContentRef,
    pub target: ContentRef,
}

impl OreFilter {
    pub fn new(ore_copper: ContentRef, air: ContentRef) -> Self {
        Self {
            seed: 0,
            scale: 23.0,
            threshold: 0.81,
            octaves: 2.0,
            falloff: 0.3,
            tilt: 0.0,
            ore: ore_copper,
            target: air,
        }
    }
}

impl GenerateFilter for OreFilter {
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
            && input.overlay != content.spawn()
            && (self.target == content.air()
                || input.floor == self.target
                || input.overlay == self.target)
            && content.has_surface(&input.floor)
        {
            input.overlay = self.ore.clone();
        }
    }
}
