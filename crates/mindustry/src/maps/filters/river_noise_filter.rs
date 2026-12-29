// Source: core/src/mindustry/maps/filters/RiverNoiseFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider};
use crate::{arc::util::noise::Ridged, ctype::ContentRef};

#[derive(Clone, Debug)]
pub struct RiverNoiseFilter {
    pub seed: i32,
    pub scale: f32,
    pub threshold: f32,
    pub threshold2: f32,
    pub octaves: f32,
    pub falloff: f32,
    pub floor: ContentRef,
    pub floor2: ContentRef,
    pub block: ContentRef,
    pub target: ContentRef,
}

impl RiverNoiseFilter {
    pub fn new(
        water: ContentRef,
        deep_water: ContentRef,
        sand_wall: ContentRef,
        air: ContentRef,
    ) -> Self {
        Self {
            seed: 0,
            scale: 40.0,
            threshold: 0.0,
            threshold2: 0.1,
            octaves: 1.0,
            falloff: 0.5,
            floor: water,
            floor2: deep_water,
            block: sand_wall,
            target: air,
        }
    }
}

impl GenerateFilter for RiverNoiseFilter {
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        _tiles: &impl TileProvider,
        content: &impl FilterContent,
    ) {
        let noise = Ridged::noise2d(
            self.seed.wrapping_add(1),
            input.x as f64,
            input.y as f64,
            self.octaves as i32,
            self.falloff as f64,
            (1.0f32 / self.scale) as f64,
        );
        if noise >= self.threshold
            && (self.target == content.air()
                || input.floor == self.target
                || input.block == self.target)
        {
            if self.floor != content.air() {
                input.floor = self.floor.clone();
            }
            if content.solid(&input.block)
                && self.block != content.air()
                && input.block != content.air()
            {
                input.block = self.block.clone();
            }
            if noise >= self.threshold2 && self.floor2 != content.air() {
                input.floor = self.floor2.clone();
            }
        }
    }
}
