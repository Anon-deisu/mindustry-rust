// Source: core/src/mindustry/maps/filters/ClearFilter.java
use crate::{ContentId, world::Tiles};
use super::{FilterContent, GenerateFilter, GenerateInput};

#[derive(Clone, Debug)]
pub struct ClearFilter { pub target: ContentId, pub replace: ContentId, pub ignore: ContentId }

impl ClearFilter {
    pub fn new(stone: ContentId, air: ContentId) -> Self { Self { target: stone, replace: air, ignore: air } }
}

impl GenerateFilter for ClearFilter {
    fn apply_tile(&self, input: &mut GenerateInput, _tiles: &Tiles, content: &impl FilterContent) {
        if self.ignore != content.air() && (input.block == self.ignore || input.floor == self.ignore || input.overlay == self.ignore) { return; }
        if input.block == self.target || input.floor == self.target || (content.is_overlay(self.target) && input.overlay == self.target) {
            if self.replace == content.air() {
                if input.overlay == self.target { input.overlay = content.air(); } else { input.block = content.air(); }
            } else if content.is_overlay(self.replace) { input.overlay = self.replace;
            } else if content.is_floor(self.replace) { input.floor = self.replace;
            } else { input.block = self.replace; }
        }
    }
}
