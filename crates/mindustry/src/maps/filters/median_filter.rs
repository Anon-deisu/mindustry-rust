// Source: core/src/mindustry/maps/filters/MedianFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider};

#[derive(Clone, Debug)]
pub struct MedianFilter {
    pub radius: f32,
    pub percentile: f32,
}
impl Default for MedianFilter {
    fn default() -> Self {
        Self {
            radius: 2.0,
            percentile: 0.5,
        }
    }
}

impl GenerateFilter for MedianFilter {
    fn is_buffered(&self) -> bool {
        true
    }
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        tiles: &impl TileProvider,
        content: &impl FilterContent,
    ) {
        let radius = self.radius as i32;
        let mut floors = Vec::new();
        let mut blocks = Vec::new();
        for x in -radius..=radius {
            for y in -radius..=radius {
                if x * x + y * y > radius * radius {
                    continue;
                }
                let tile = input.tile(tiles, (input.x + x) as f32, (input.y + y) as f32);
                blocks.push(content.block_id(tile.block));
                floors.push(content.block_id(tile.floor));
            }
        }
        floors.sort_unstable();
        blocks.sort_unstable();
        let floor = floors[((floors.len() as f32 * self.percentile) as i32)
            .min(floors.len() as i32 - 1) as usize];
        let block = blocks[((blocks.len() as f32 * self.percentile) as i32)
            .min(blocks.len() as i32 - 1) as usize];
        // MedianFilter intentionally reduces samples to IDs, then asks the
        // current content loader for the selected entries.
        input.floor = content.current_ref(floor);
        let block = content.current_ref(block);
        if !content.synthetic(&block) && !content.synthetic(&input.block) {
            input.block = block;
        }
    }
}
