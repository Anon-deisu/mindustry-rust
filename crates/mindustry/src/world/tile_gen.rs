// Source: core/src/mindustry/world/TileGen.java
use crate::{ContentId, content::Blocks};

/// Mutable output reused by procedural tile passes.
#[derive(Clone, Copy, Debug)]
pub struct TileGen {
    pub floor: ContentId,
    pub block: ContentId,
    pub overlay: ContentId,
}

impl Default for TileGen {
    fn default() -> Self {
        Self {
            floor: Blocks::STONE,
            block: Blocks::AIR,
            overlay: Blocks::AIR,
        }
    }
}
impl TileGen {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}
