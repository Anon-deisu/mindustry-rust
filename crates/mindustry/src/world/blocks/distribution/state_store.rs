// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/Tile.java
//! Subclass state follows the Building allocation; tile positions only index live bindings.
use super::runtime::LogisticsState;
use crate::{TilePosition, world::BuildingRef};
use std::{
    collections::BTreeMap,
    ops::{Index, IndexMut},
};

#[derive(Debug, Default)]
pub struct LogisticsStateStore {
    objects: BTreeMap<u64, LogisticsState>,
    tiles: BTreeMap<TilePosition, u64>,
}
impl LogisticsStateStore {
    /// A replacement Tiles array has no current coordinate aliases yet. Original
    /// Building-owned states survive and are rebound as the editor publishes tiles.
    pub(crate) fn clear_tile_bindings(&mut self) {
        self.tiles.clear();
    }
    pub fn insert_for(
        &mut self,
        reference: &BuildingRef,
        tile: TilePosition,
        state: LogisticsState,
    ) -> Option<LogisticsState> {
        self.tiles.insert(tile, reference.object_id());
        self.objects.insert(reference.object_id(), state)
    }
    /// Restore the original receiver's state without publishing a coordinate alias.
    pub(crate) fn restore_ref(&mut self, reference: &BuildingRef, state: LogisticsState) -> Option<LogisticsState> {
        self.objects.insert(reference.object_id(), state)
    }
    /// Tile.build publication selects a live alias without creating subclass state.
    pub fn bind_tile(&mut self, reference: &BuildingRef, tile: TilePosition) {
        if self.objects.contains_key(&reference.object_id()) {
            self.tiles.insert(tile, reference.object_id());
        } else {
            self.tiles.remove(&tile);
        }
    }
    pub fn get_ref(&self, reference: &BuildingRef) -> Option<&LogisticsState> {
        self.objects.get(&reference.object_id())
    }
    pub fn get_ref_mut(&mut self, reference: &BuildingRef) -> Option<&mut LogisticsState> {
        self.objects.get_mut(&reference.object_id())
    }
    /// Borrow the original state by value without changing any live tile aliases.
    pub(crate) fn take_object(&mut self, reference: &BuildingRef) -> Option<LogisticsState> {
        self.objects.remove(&reference.object_id())
    }
    pub fn remove_ref(&mut self, reference: &BuildingRef) -> Option<LogisticsState> {
        let id = reference.object_id();
        self.tiles.retain(|_, owner| *owner != id);
        self.objects.remove(&id)
    }
    pub fn contains_key(&self, tile: &TilePosition) -> bool {
        self.tiles.contains_key(tile)
    }
    pub fn get(&self, tile: &TilePosition) -> Option<&LogisticsState> {
        self.tiles.get(tile).and_then(|id| self.objects.get(id))
    }
    pub fn get_mut(&mut self, tile: &TilePosition) -> Option<&mut LogisticsState> {
        let id = *self.tiles.get(tile)?;
        self.objects.get_mut(&id)
    }
    pub fn insert(&mut self, tile: TilePosition, state: LogisticsState) -> Option<LogisticsState> {
        let id = self.tiles[&tile];
        self.objects.insert(id, state)
    }
    pub fn remove(&mut self, tile: &TilePosition) -> Option<LogisticsState> {
        let id = self.tiles.remove(tile)?;
        self.objects.remove(&id)
    }
}
impl Index<&TilePosition> for LogisticsStateStore {
    type Output = LogisticsState;
    fn index(&self, tile: &TilePosition) -> &Self::Output {
        &self.objects[&self.tiles[tile]]
    }
}
impl IndexMut<&TilePosition> for LogisticsStateStore {
    fn index_mut(&mut self, tile: &TilePosition) -> &mut Self::Output {
        let id = self.tiles[tile];
        self.objects.get_mut(&id).unwrap()
    }
}
