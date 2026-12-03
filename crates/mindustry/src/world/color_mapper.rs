// Source: core/src/mindustry/world/ColorMapper.java
use crate::{content::Blocks, world::Block, ContentId};
use std::collections::HashMap;

/// The original palette captured by ContentLoader.loadColors, not a nearest-color matcher.
#[derive(Debug, Default)]
pub struct ColorMapper {
    color_to_block: HashMap<u32, ContentId>,
}

impl ColorMapper {
    pub fn load(&mut self, blocks: &[Block]) {
        self.color_to_block.clear();
        for block in blocks {
            self.color_to_block.insert(block.map_color.rgba(), block.id);
        }
        self.color_to_block.insert(0x000000ff, Blocks::AIR);
    }

    pub fn get(&self, rgba: u32) -> ContentId {
        self.color_to_block
            .get(&rgba)
            .copied()
            .unwrap_or(Blocks::AIR)
    }
}
