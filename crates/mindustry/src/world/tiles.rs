// Source: core/src/mindustry/world/Tiles.java
use super::{Tile, TileRef};
use crate::{TilePosition, ctype::ContentRef, entities::entity_pool::EntityHandle};
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Tiles {
    pub width: i32,
    pub height: i32,
    pub array: Vec<Tile>,
    pub(crate) retired: BTreeMap<u64, Tile>,
    /// MapEditor publishes each old Tile before assigning its new x/y. Keep
    /// that original body resolvable during Building.config() in this interval.
    published_unpositioned: BTreeMap<u64, usize>,
    /// The original Blocks.air object used by Tile's default constructor.
    air: ContentRef,
    empty: Tile,
    puddles: Vec<Option<EntityHandle>>,
    fires: Vec<Option<EntityHandle>>,
    tmp_floor_state: std::cell::RefCell<Option<Vec<i64>>>,
    tmp_block_state: std::cell::RefCell<Option<Vec<i64>>>,
}
impl Tiles {
    /// Rust initializes the array at construction, equivalent to Java new Tiles(...).fill().
    pub fn new(width: i32, height: i32, air: ContentRef) -> Self {
        let count = (width * height) as usize;
        Self {
            width,
            height,
            array: (0..width * height)
                .map(|i| Tile::new(i % width, i / width, air.clone()))
                .collect(),
            retired: BTreeMap::new(),
            published_unpositioned: BTreeMap::new(),
            empty: Tile::new(i16::MAX as i32 - 20, i16::MAX as i32 - 20, air.clone()),
            air,
            puddles: vec![None; count],
            fires: vec![None; count],
            tmp_floor_state: std::cell::RefCell::new(None),
            tmp_block_state: std::cell::RefCell::new(None),
        }
    }
    pub fn replace_grid(&mut self, width: i32, height: i32) {
        let mut next = Self::new(width, height, self.air.clone());
        std::mem::swap(&mut self.empty, &mut next.empty);
        std::mem::swap(&mut self.retired, &mut next.retired);
        for tile in self.array.drain(..) {
            next.retired.insert(tile.object_id(), tile);
        }
        *self = next;
    }
    pub fn empty_ref(&self) -> TileRef {
        self.empty.object_ref()
    }
    /// Publish an original retained Tile in the new editor grid, without cloning its body.
    /// Coordinate assignment is a separate step because Building.config() reads the old position.
    pub(crate) fn restore_grid_tile(&mut self, reference: &TileRef, x: i32, y: i32) {
        let tile = self.retired.remove(&reference.object_id()).unwrap();
        self.set(x, y, tile);
        self.published_unpositioned
            .insert(reference.object_id(), (y * self.width + x) as usize);
    }
    pub(crate) fn position_restored_tile(&mut self, reference: &TileRef, x: i32, y: i32) {
        let index = self
            .published_unpositioned
            .remove(&reference.object_id())
            .unwrap();
        self.array[index].set_coordinates(x, y);
    }
    pub fn empty(&self) -> &Tile {
        &self.empty
    }
    pub fn resolve(&self, reference: &TileRef) -> &Tile {
        if let Some(index) = self.published_unpositioned.get(&reference.object_id()) {
            return &self.array[*index];
        }
        if self.empty.object_id() == reference.object_id() {
            return &self.empty;
        }
        if let Some(tile) = self.get(reference.x(), reference.y()) {
            if tile.object_id() == reference.object_id() {
                return tile;
            }
        }
        &self.retired[&reference.object_id()]
    }
    pub fn resolve_mut(&mut self, reference: &TileRef) -> &mut Tile {
        if let Some(index) = self.published_unpositioned.get(&reference.object_id()) {
            return &mut self.array[*index];
        }
        if self.empty.object_id() == reference.object_id() {
            return &mut self.empty;
        }
        if self
            .get(reference.x(), reference.y())
            .is_some_and(|tile| tile.object_id() == reference.object_id())
        {
            return self.getn_mut(reference.x(), reference.y());
        }
        self.retired.get_mut(&reference.object_id()).unwrap()
    }
    pub fn fill(&mut self) {
        for i in 0..self.array.len() {
            self.seti(
                i,
                Tile::new(
                    i as i32 % self.width,
                    i as i32 / self.width,
                    self.air.clone(),
                ),
            );
        }
    }
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && x < self.width && y >= 0 && y < self.height
    }
    pub fn get(&self, x: i32, y: i32) -> Option<&Tile> {
        if self.in_bounds(x, y) {
            Some(&self.array[(y * self.width + x) as usize])
        } else {
            None
        }
    }
    pub fn get_mut(&mut self, x: i32, y: i32) -> Option<&mut Tile> {
        if self.in_bounds(x, y) {
            Some(&mut self.array[(y * self.width + x) as usize])
        } else {
            None
        }
    }
    pub fn getn(&self, x: i32, y: i32) -> &Tile {
        assert!(self.in_bounds(x, y));
        &self.array[(y * self.width + x) as usize]
    }
    pub fn getn_mut(&mut self, x: i32, y: i32) -> &mut Tile {
        assert!(self.in_bounds(x, y));
        &mut self.array[(y * self.width + x) as usize]
    }
    pub fn getc(&self, x: i32, y: i32) -> &Tile {
        self.getn(x.clamp(0, self.width - 1), y.clamp(0, self.height - 1))
    }
    pub fn geti(&self, index: usize) -> &Tile {
        &self.array[index]
    }
    pub fn geti_mut(&mut self, index: usize) -> &mut Tile {
        &mut self.array[index]
    }
    pub fn getp(&self, pos: TilePosition) -> Option<&Tile> {
        self.get((pos >> 16) as i16 as i32, pos as i16 as i32)
    }
    pub fn getp_mut(&mut self, pos: TilePosition) -> Option<&mut Tile> {
        self.get_mut((pos >> 16) as i16 as i32, pos as i16 as i32)
    }
    pub fn set(&mut self, x: i32, y: i32, tile: Tile) {
        self.seti((y * self.width + x) as usize, tile);
    }
    pub fn seti(&mut self, index: usize, tile: Tile) {
        let old = std::mem::replace(&mut self.array[index], tile);
        self.retired.insert(old.object_id(), old);
    }
    pub fn iter(&self) -> std::slice::Iter<'_, Tile> {
        self.array.iter()
    }
    pub fn iter_mut(&mut self) -> std::slice::IterMut<'_, Tile> {
        self.array.iter_mut()
    }
    pub fn each(&self, mut consumer: impl FnMut(i32, i32)) {
        for x in 0..self.width {
            for y in 0..self.height {
                consumer(x, y);
            }
        }
    }
    pub fn get_puddle(&self, pos: usize) -> Option<EntityHandle> {
        self.puddles[pos].clone()
    }
    pub fn set_puddle(&mut self, pos: usize, entity: Option<EntityHandle>) {
        self.puddles[pos] = entity;
    }
    pub fn get_fire(&self, pos: usize) -> Option<EntityHandle> {
        self.fires[pos].clone()
    }
    pub fn set_fire(&mut self, pos: usize, entity: Option<EntityHandle>) {
        self.fires[pos] = entity;
    }
    pub fn get_tmp_floor_state(&self, pos: usize) -> i64 {
        self.tmp_floor_state.borrow().as_ref().map_or(0, |a| a[pos])
    }
    pub fn get_tmp_block_state(&self, pos: usize) -> i64 {
        self.tmp_block_state.borrow().as_ref().map_or(0, |a| a[pos])
    }
    pub fn set_tmp_floor_state(&self, pos: usize, value: i64) {
        let len = self.array.len();
        self.tmp_floor_state
            .borrow_mut()
            .get_or_insert_with(|| vec![0; len])[pos] = value;
    }
    pub fn set_tmp_block_state(&self, pos: usize, value: i64) {
        let len = self.array.len();
        self.tmp_block_state
            .borrow_mut()
            .get_or_insert_with(|| vec![0; len])[pos] = value;
    }
}
impl<'a> IntoIterator for &'a Tiles {
    type Item = &'a Tile;
    type IntoIter = std::slice::Iter<'a, Tile>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
