// Source: core/src/mindustry/world/CachedTile.java
//! A tile reused by map preview loading.
//!
//! Java's `CachedTile` deliberately suppresses tile change events and keeps a
//! stable object while its coordinates and block/data fields are replaced.
//! Preview loading only needs that identity and mutation behaviour, so this
//! wrapper exposes the existing `Tile` API through `Deref` while retaining one
//! tile allocation for the whole preview pass.
use super::Tile;
use crate::ctype::ContentRef;
use std::ops::{Deref, DerefMut};

#[derive(Debug)]
pub struct CachedTile {
    tile: Tile,
}

impl CachedTile {
    pub fn new(air: ContentRef) -> Self {
        Self {
            tile: Tile::new(0, 0, air),
        }
    }

    pub fn as_tile(&self) -> &Tile {
        &self.tile
    }

    pub fn as_tile_mut(&mut self) -> &mut Tile {
        &mut self.tile
    }

    /// Reuses this tile object for another preview coordinate.  Existing
    /// `TileRef`s continue to observe the moved coordinate, matching Java.
    pub fn set_coordinates(&mut self, x: i32, y: i32) {
        self.tile.set_coordinates(x, y);
    }
}

impl Deref for CachedTile {
    type Target = Tile;

    fn deref(&self) -> &Self::Target {
        &self.tile
    }
}

impl DerefMut for CachedTile {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.tile
    }
}
