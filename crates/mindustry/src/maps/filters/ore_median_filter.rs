// Source: core/src/mindustry/maps/filters/OreMedianFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider};

#[derive(Clone, Debug)]
pub struct OreMedianFilter {
    pub radius: f32,
    pub percentile: f32,
}
impl Default for OreMedianFilter {
    fn default() -> Self {
        Self {
            radius: 2.0,
            percentile: 0.5,
        }
    }
}

impl GenerateFilter for OreMedianFilter {
    fn is_buffered(&self) -> bool {
        true
    }
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        tiles: &impl TileProvider,
        content: &impl FilterContent,
    ) {
        if input.overlay == content.spawn() {
            return;
        }
        let (cx, cy) = ((input.x / 2) * 2, (input.y / 2) * 2);
        if input.overlay != content.air() {
            let matching = [(1, 0), (0, 0), (1, 1), (0, 1)].iter().all(|&(dx, dy)| {
                let tile = input.tile(tiles, (cx + dx) as f32, (cy + dy) as f32);
                tile.overlay == &input.overlay && !content.is_static(tile.block)
            });
            if !matching {
                input.overlay = content.air();
            }
        }
        let radius = self.radius as i32;
        let mut overlays = Vec::new();
        for x in -radius..=radius {
            for y in -radius..=radius {
                if x * x + y * y > radius * radius {
                    continue;
                }
                let tile = input.tile(tiles, (input.x + x) as f32, (input.y + y) as f32);
                if tile.overlay != &content.spawn() {
                    overlays.push(content.block_id(tile.overlay));
                }
            }
        }
        overlays.sort_unstable();
        let overlay = overlays[((overlays.len() as f32 * self.percentile) as i32)
            .min(overlays.len() as i32 - 1) as usize];
        // This is the original explicit Vars.content.block(selectedId) boundary.
        input.overlay = content.current_ref(overlay);
    }
}
