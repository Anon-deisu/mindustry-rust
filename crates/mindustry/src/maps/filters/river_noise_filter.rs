// Source: core/src/mindustry/maps/filters/RiverNoiseFilter.java
use crate::{ContentId, arc::util::noise::Ridged, world::Tiles};
use super::{FilterContent, GenerateFilter, GenerateInput};

#[derive(Clone, Debug)]
pub struct RiverNoiseFilter {
    pub seed: i32, pub scale: f32, pub threshold: f32, pub threshold2: f32, pub octaves: f32, pub falloff: f32,
    pub floor: ContentId, pub floor2: ContentId, pub block: ContentId, pub target: ContentId,
}

impl RiverNoiseFilter {
    pub fn new(water: ContentId, deep_water: ContentId, sand_wall: ContentId, air: ContentId) -> Self {
        Self { seed: 0, scale: 40.0, threshold: 0.0, threshold2: 0.1, octaves: 1.0, falloff: 0.5,
            floor: water, floor2: deep_water, block: sand_wall, target: air }
    }
}

impl GenerateFilter for RiverNoiseFilter {
    fn apply_tile(&self, input: &mut GenerateInput, _tiles: &Tiles, content: &impl FilterContent) {
        let noise = Ridged::noise2d(self.seed.wrapping_add(1), input.x as f64, input.y as f64,
            self.octaves as i32, self.falloff as f64, (1.0f32 / self.scale) as f64);
        if noise >= self.threshold && (self.target == content.air() || input.floor == self.target || input.block == self.target) {
            if self.floor != content.air() { input.floor = self.floor; }
            if content.solid(input.block) && self.block != content.air() && input.block != content.air() { input.block = self.block; }
            if noise >= self.threshold2 && self.floor2 != content.air() { input.floor = self.floor2; }
        }
    }
}
