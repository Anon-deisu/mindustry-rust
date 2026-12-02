// Source: core/src/mindustry/world/blocks/environment/SteamVent.java
use super::Floor;
use crate::{
    ContentId,
    world::{TILE_SIZE, Tiles, meta::BlockFlag},
};

#[derive(Clone, Debug)]
pub struct SteamVent {
    pub floor: Floor,
    pub parent: ContentId,
    pub effect_spacing: f32,
}
impl SteamVent {
    pub const OFFSETS: [(i32, i32); 9] = [
        (-1, -1),
        (0, -1),
        (0, 0),
        (-1, 0),
        (-2, 0),
        (-2, -1),
        (-2, -2),
        (-1, -2),
        (0, -2),
    ];
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut floor = Floor::new(id, name);
        floor.block.variants = 2;
        floor.block.flags = vec![BlockFlag::SteamVent];
        Self {
            floor,
            parent: 0,
            effect_spacing: 15.0,
        }
    }
    pub fn check_adjacent(&self, tiles: &Tiles, x: i32, y: i32) -> bool {
        Self::OFFSETS.iter().all(|&(dx, dy)| {
            tiles
                .get(x + dx, y + dy)
                .is_some_and(|tile| tile.floor == self.floor.block.id)
        })
    }
    pub fn is_center_vent(&self, tiles: &Tiles, x: i32, y: i32) -> bool {
        tiles.get(x + 1, y + 1).is_some_and(|tile| {
            tile.floor == self.floor.block.id && self.check_adjacent(tiles, x + 1, y + 1)
        })
    }
    pub fn render_update(
        &self,
        tiles: &Tiles,
        x: i32,
        y: i32,
        data: &mut f32,
        delta: f32,
    ) -> Option<(f32, f32)> {
        if tiles.get(x - 1, y - 1).is_some_and(|tile| tile.block == 0) {
            *data += delta;
            if *data >= self.effect_spacing {
                *data = 0.0;
                return Some((
                    x as f32 * TILE_SIZE - TILE_SIZE,
                    y as f32 * TILE_SIZE - TILE_SIZE,
                ));
            }
        }
        None
    }
}
