// Source: core/src/mindustry/world/TileGen.java
use crate::{content::Blocks, ctype::ContentRef, world::BlockStore};

/// Mutable output reused by procedural tile passes. Each layer retains the
/// actual content object selected by the generator.
#[derive(Clone, Debug)]
pub struct TileGen {
    pub floor: ContentRef,
    pub block: ContentRef,
    pub overlay: ContentRef,
}
impl TileGen {
    pub fn new(blocks: &BlockStore) -> Self {
        Self {
            floor: blocks.current_ref(Blocks::STONE),
            block: blocks.current_ref(Blocks::AIR),
            overlay: blocks.current_ref(Blocks::AIR),
        }
    }
    pub fn reset(&mut self, blocks: &BlockStore) {
        *self = Self::new(blocks);
    }
}
