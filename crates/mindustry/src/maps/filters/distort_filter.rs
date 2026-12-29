// Source: core/src/mindustry/maps/filters/DistortFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider, generate_filter::noise};

#[derive(Clone, Debug)]
pub struct DistortFilter {
    pub seed: i32,
    pub scale: f32,
    pub magnitude: f32,
}
impl Default for DistortFilter {
    fn default() -> Self {
        Self {
            seed: 0,
            scale: 40.0,
            magnitude: 5.0,
        }
    }
}

impl GenerateFilter for DistortFilter {
    fn is_buffered(&self) -> bool {
        true
    }
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        tiles: &impl TileProvider,
        content: &impl FilterContent,
    ) {
        let x = input.x as f32
            + noise(
                self.seed,
                input.x as f32,
                input.y as f32,
                self.scale,
                self.magnitude,
                1.0,
                0.0,
            )
            - self.magnitude / 2.0;
        let y = input.y as f32
            + noise(
                self.seed.wrapping_add(1),
                input.x as f32,
                input.y as f32,
                self.scale,
                self.magnitude,
                1.0,
                0.0,
            )
            - self.magnitude / 2.0;
        let tile = input.tile(tiles, x, y);
        input.floor = tile.floor.clone();
        if !content.synthetic(tile.block) && !content.synthetic(&input.block) {
            input.block = tile.block.clone();
        }
        input.overlay = tile.overlay.clone();
    }
}
