// Source: core/src/mindustry/maps/filters/ClearFilter.java
use super::{FilterContent, GenerateFilter, GenerateInput, TileProvider};
use crate::ctype::ContentRef;

#[derive(Clone, Debug)]
pub struct ClearFilter {
    pub target: ContentRef,
    pub replace: ContentRef,
    pub ignore: ContentRef,
}

impl ClearFilter {
    pub fn new(stone: ContentRef, air: ContentRef) -> Self {
        Self {
            target: stone,
            replace: air.clone(),
            ignore: air,
        }
    }
}

impl GenerateFilter for ClearFilter {
    fn apply_tile(
        &self,
        input: &mut GenerateInput,
        _tiles: &impl TileProvider,
        content: &impl FilterContent,
    ) {
        if self.ignore != content.air()
            && (input.block == self.ignore
                || input.floor == self.ignore
                || input.overlay == self.ignore)
        {
            return;
        }
        if input.block == self.target
            || input.floor == self.target
            || (content.is_overlay(&self.target) && input.overlay == self.target)
        {
            if self.replace == content.air() {
                if input.overlay == self.target {
                    input.overlay = content.air();
                } else {
                    input.block = content.air();
                }
            } else if content.is_overlay(&self.replace) {
                input.overlay = self.replace.clone();
            } else if content.is_floor(&self.replace) {
                input.floor = self.replace.clone();
            } else {
                input.block = self.replace.clone();
            }
        }
    }
}
