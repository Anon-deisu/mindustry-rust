// Source: core/src/mindustry/world/ColorMapper.java
use crate::{ctype::ContentRef, world::BlockStore};
use std::collections::HashMap;

/// The original palette captured by ContentLoader.loadColors, not a nearest-color matcher.
#[derive(Debug)]
pub struct ColorMapper {
    color_to_block: HashMap<u32, ContentRef>,
    air: ContentRef,
}

impl ColorMapper {
    pub fn new(air: ContentRef) -> Self {
        Self {
            color_to_block: HashMap::new(),
            air,
        }
    }

    pub fn load(&mut self, blocks: &BlockStore) {
        self.color_to_block.clear();
        for block in blocks.active() {
            self.color_to_block
                .insert(block.map_color.rgba(), block.reference());
        }
        self.color_to_block.insert(0x000000ff, self.air.clone());
    }

    pub fn get(&self, rgba: u32) -> ContentRef {
        self.color_to_block.get(&rgba).unwrap_or(&self.air).clone()
    }
}
