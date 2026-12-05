// Source: core/src/mindustry/game/GameStats.java
use crate::{ContentId, ctype::ContentRef};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct GameStats {
    pub enemy_units_destroyed: i32,
    pub waves_lasted: i32,
    pub buildings_built: i32,
    pub buildings_deconstructed: i32,
    pub buildings_destroyed: i32,
    pub units_created: i32,
    pub placed_block_count: HashMap<ContentRef, i32>,
    pub destroyed_block_count: HashMap<ContentRef, i32>,
    pub core_item_count: HashMap<ContentId, i32>,
}

impl GameStats {
    pub fn get_placed(&self, block: &ContentRef) -> i32 {
        self.placed_block_count.get(block).copied().unwrap_or(0)
    }
    pub fn get_destroyed(&self, block: &ContentRef) -> i32 {
        self.destroyed_block_count.get(block).copied().unwrap_or(0)
    }
}
