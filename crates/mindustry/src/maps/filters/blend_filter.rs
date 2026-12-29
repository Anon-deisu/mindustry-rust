// Source: core/src/mindustry/maps/filters/BlendFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider};
use crate::ctype::ContentRef;

#[derive(Clone, Debug)]
pub struct BlendFilter {
    pub radius: f32,
    pub block: ContentRef,
    pub floor: ContentRef,
    pub ignore: ContentRef,
}

impl BlendFilter {
    pub fn new(sand: ContentRef, sand_water: ContentRef, air: ContentRef) -> Self {
        Self {
            radius: 2.0,
            block: sand,
            floor: sand_water,
            ignore: air,
        }
    }
}

impl GenerateFilter for BlendFilter {
    fn is_buffered(&self) -> bool {
        true
    }
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        tiles: &impl TileProvider,
        content: &impl FilterContent,
    ) {
        if input.floor == self.block
            || self.block == content.air()
            || input.floor == self.ignore
            || (!content.is_floor(&self.floor)
                && (input.block == self.block || input.block == self.ignore))
        {
            return;
        }
        let radius = self.radius as i32;
        for x in -radius..=radius {
            for y in -radius..=radius {
                if x * x + y * y > radius * radius {
                    continue;
                }
                let tile = input.tile(tiles, (input.x + x) as f32, (input.y + y) as f32);
                if tile.floor == &self.block
                    || tile.block == &self.block
                    || tile.overlay == &self.block
                {
                    if content.is_floor(&self.floor) {
                        input.floor = self.floor.clone();
                    } else {
                        input.block = self.floor.clone();
                    }
                    return;
                }
            }
        }
    }
}
