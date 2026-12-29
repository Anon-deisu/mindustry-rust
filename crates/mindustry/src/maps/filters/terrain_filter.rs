// Source: core/src/mindustry/maps/filters/TerrainFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider, generate_filter::noise};
use crate::ctype::ContentRef;

#[derive(Clone, Debug)]
pub struct TerrainFilter {
    pub seed: i32,
    pub scale: f32,
    pub threshold: f32,
    pub octaves: f32,
    pub falloff: f32,
    pub magnitude: f32,
    pub circle_scale: f32,
    pub tilt: f32,
    pub floor: ContentRef,
    pub block: ContentRef,
}

impl TerrainFilter {
    pub fn new(air: ContentRef, stone_wall: ContentRef) -> Self {
        Self {
            seed: 0,
            scale: 40.0,
            threshold: 0.9,
            octaves: 3.0,
            falloff: 0.5,
            magnitude: 1.0,
            circle_scale: 2.1,
            tilt: 0.0,
            floor: air,
            block: stone_wall,
        }
    }
}

impl GenerateFilter for TerrainFilter {
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        _tiles: &impl TileProvider,
        content: &impl FilterContent,
    ) {
        let (dx, dy) = (
            input.x as f32 / input.width as f32 - 0.5,
            input.y as f32 / input.height as f32 - 0.5,
        );
        let distance = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        let noise = noise(
            self.seed,
            input.x as f32,
            input.y as f32 + input.x as f32 * self.tilt,
            self.scale,
            self.magnitude,
            self.octaves,
            self.falloff,
        ) + distance * self.circle_scale;
        if self.floor != content.air() {
            input.floor = self.floor.clone();
        }
        if noise >= self.threshold {
            input.block = self.block.clone();
        }
    }
}
