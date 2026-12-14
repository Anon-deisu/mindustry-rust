// Source: core/src/mindustry/world/CachedTile.java
//! A detached tile used by map and terrain previews.
use super::{BuildingRef, Tile};
use crate::ctype::ContentRef;

#[derive(Debug)]
pub struct CachedTile {
    tile: Tile,
}

impl CachedTile {
    pub fn new(air: ContentRef) -> Self {
        let mut tile = Tile::new(0, 0, air);
        tile.kind = super::tile::TileKind::Cached;
        Self { tile }
    }

    /// CachedTile.preChanged deliberately skips proximity updates and tile events.
    fn pre_changed(&mut self) {}

    /// Mirrors Tile.setBlock through CachedTile's changeBuild override.
    pub fn set_block(
        &mut self,
        block: ContentRef,
        has_building: bool,
        entity_provider: impl FnOnce(&mut Tile) -> BuildingRef,
    ) {
        self.pre_changed();
        self.tile.block = block;
        self.change_build(has_building, entity_provider);
    }

    /// The caller initializes the block-specific building and its modules.
    pub fn change_build(
        &mut self,
        has_building: bool,
        entity_provider: impl FnOnce(&mut Tile) -> BuildingRef,
    ) {
        self.tile.build = None;
        if has_building {
            self.tile.build = Some(entity_provider(&mut self.tile));
        }
    }

    /// MapIO's CachedTile subclass overrides setBlock and assigns its Block directly.
    pub(crate) fn set_block_reference(tile: &mut Tile, block: ContentRef) {
        tile.block = block;
    }

    pub fn set_position(&mut self, x: i32, y: i32) {
        self.tile.set_coordinates(x, y);
    }

    /// Returns the underlying object for storage in `Tiles`-owned retained objects.
    pub fn into_tile(self) -> Tile {
        self.tile
    }

    pub fn tile(&self) -> &Tile {
        &self.tile
    }

    pub fn tile_mut(&mut self) -> &mut Tile {
        &mut self.tile
    }
}
