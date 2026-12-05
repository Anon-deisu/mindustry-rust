// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: Arc/arc-core/src/arc/graphics/g2d/SpriteCache.java
// Source: Arc/arc-core/src/arc/struct/IntSet.java
use super::{building_cache_layer::BuildingCacheLayer, draw::{DrawCommand, DrawList}};
use crate::{TeamId, world::TileRef};
use std::{cell::Cell, rc::Rc, sync::atomic::{AtomicU64, Ordering}};

pub const CHUNK_SIZE: i32 = 30;
pub const SPRITES_PER_CHUNK: usize = 30 * 30 * 6;
pub const SPRITES_PER_PAGE: usize = 16382 - (16382 % SPRITES_PER_CHUNK);
static NEXT_PAGE: AtomicU64 = AtomicU64::new(0);

/// Identity and lifetime of the actual SpriteCache allocation. Queued draws and
/// the native VBO retain this same object when the renderer reloads its world.
#[derive(Debug)]
pub struct CachePage {
    pub id: u64,
    disposed: Cell<bool>,
}
impl CachePage {
    fn new() -> Rc<Self> {
        Rc::new(Self { id: NEXT_PAGE.fetch_add(1, Ordering::Relaxed), disposed: Cell::new(false) })
    }
    pub fn is_disposed(&self) -> bool { self.disposed.get() }
    fn dispose(&self) { self.disposed.set(true); }
}
impl PartialEq for CachePage {
    fn eq(&self, other: &Self) -> bool { self.id == other.id }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CacheBatchDraw {
    pub page: Rc<CachePage>,
    pub cache_ids: Vec<usize>,
}
#[derive(Clone, Debug)]
pub struct CacheSlot {
    pub page: Rc<CachePage>,
    pub cache_id: usize,
    pub first_sprite: usize,
}
pub struct CacheUpload {
    pub slot: CacheSlot,
    pub commands: Vec<DrawCommand>,
}
struct CacheChunk {
    slots: [Option<CacheSlot>; BuildingCacheLayer::AMOUNT],
    dirty: [bool; BuildingCacheLayer::AMOUNT],
    last_seen_team: Option<TeamId>,
}
impl CacheChunk {
    fn new() -> Self {
        Self { slots: [None, None], dirty: [true; 2], last_seen_team: None }
    }
}
struct PageAllocation {
    page: Rc<CachePage>,
    caches: usize,
}

/// Source cache traversal retains the quadtree order supplied by processBlocks.
/// It never retains Building bodies or clones their state into a second owner.
pub struct BuildingCaches {
    width: i32,
    height: i32,
    chunks: Option<Vec<Option<CacheChunk>>>,
    pages: [Vec<PageAllocation>; BuildingCacheLayer::AMOUNT],
    visible: Vec<(i32, i32)>,
    visible_set: ChunkSet,
    dirty_chunks: ChunkSet,
    draws: [Vec<CacheBatchDraw>; BuildingCacheLayer::AMOUNT],
    pending_query: bool,
}
impl Default for BuildingCaches {
    fn default() -> Self { Self::new() }
}
impl BuildingCaches {
    pub fn new() -> Self {
        Self {
            width: 0, height: 0, chunks: None,
            pages: [Vec::new(), Vec::new()], visible: Vec::new(),
            visible_set: ChunkSet::new(), dirty_chunks: ChunkSet::new(),
            draws: [Vec::new(), Vec::new()], pending_query: false,
        }
    }
    pub fn reload(&mut self, width: i32, height: i32) {
        for pages in &mut self.pages {
            for page in pages.drain(..) { page.page.dispose(); }
        }
        self.width = (width as f32 / CHUNK_SIZE as f32).ceil() as i32;
        self.height = (height as f32 / CHUNK_SIZE as f32).ceil() as i32;
        self.chunks = Some((0..self.width * self.height).map(|_| None).collect());
        self.visible.clear();
        self.visible_set.clear();
        self.dirty_chunks.clear();
        self.draws.iter_mut().for_each(Vec::clear);
        self.pending_query = false;
    }
    pub fn recache(&mut self, layer: BuildingCacheLayer, tile: &TileRef) {
        let Some(chunks) = self.chunks.as_mut() else { return; };
        let (cx, cy) = (tile.x() / CHUNK_SIZE, tile.y() / CHUNK_SIZE);
        if cx < 0 || cy < 0 || cx >= self.width || cy >= self.height { return; }
        let Some(chunk) = chunks[(cx * self.height + cy) as usize].as_mut() else { return; };
        chunk.dirty[layer as usize] = true;
        let packed = pack(cx, cy);
        if self.visible_set.contains(packed) { self.dirty_chunks.add(packed); }
    }
    /// Invoke only when processBlocks recomputes its viewport/team lists, not
    /// every frame: recache events must survive a stationary camera.
    pub fn set_visible_chunks(&mut self, chunks: &[(i32, i32)], _team: TeamId) {
        self.visible.clear();
        self.visible_set.clear();
        self.dirty_chunks.clear();
        self.pending_query = true;
        for &(x, y) in chunks {
            if self.visible_set.add(pack(x, y)) { self.visible.push((x, y)); }
        }
    }
    pub fn prepare<E>(
        &mut self,
        team: TeamId,
        mut draw_chunk: impl FnMut(usize, i32, i32) -> Result<DrawList, E>,
    ) -> Result<Vec<CacheUpload>, E> {
        if !self.pending_query { return Ok(Vec::new()); }
        self.draws.iter_mut().for_each(Vec::clear);
        let mut uploads = Vec::new();
        for index in 0..self.visible.len() {
            let (cx, cy) = self.visible[index];
            self.cache_chunk_layers(team, cx, cy, &mut draw_chunk, &mut uploads)?;
            let chunk = self.chunks.as_ref().unwrap()[(cx * self.height + cy) as usize].as_ref().unwrap();
            for layer in 0..BuildingCacheLayer::AMOUNT {
                let slot = chunk.slots[layer].as_ref().unwrap();
                if let Some(draw) = self.draws[layer].iter_mut().find(|draw| Rc::ptr_eq(&draw.page, &slot.page)) {
                    draw.cache_ids.push(slot.cache_id);
                } else {
                    self.draws[layer].push(CacheBatchDraw { page: slot.page.clone(), cache_ids: vec![slot.cache_id] });
                }
            }
        }
        self.pending_query = false;
        Ok(uploads)
    }
    /// Source Draw.draw(layer0) refreshes only chunks marked dirty while they
    /// were visible, before either cached layer is submitted to the GPU.
    pub fn refresh_dirty<E>(
        &mut self,
        team: TeamId,
        mut draw_chunk: impl FnMut(usize, i32, i32) -> Result<DrawList, E>,
    ) -> Result<Vec<CacheUpload>, E> {
        let mut uploads = Vec::new();
        for packed in self.dirty_chunks.values() {
            self.cache_chunk_layers(team, (packed >> 16) as i16 as i32, packed as i16 as i32, &mut draw_chunk, &mut uploads)?;
        }
        self.dirty_chunks.clear();
        Ok(uploads)
    }
    fn cache_chunk_layers<E>(
        &mut self, team: TeamId, cx: i32, cy: i32,
        draw_chunk: &mut impl FnMut(usize, i32, i32) -> Result<DrawList, E>,
        uploads: &mut Vec<CacheUpload>,
    ) -> Result<(), E> {
        let index = (cx * self.height + cy) as usize;
        let chunk = self.chunks.as_mut().unwrap()[index].get_or_insert_with(CacheChunk::new);
        let changed_team = chunk.last_seen_team != Some(team);
        for layer in 0..BuildingCacheLayer::AMOUNT {
            let needs_cache = {
                let chunk = self.chunks.as_ref().unwrap()[index].as_ref().unwrap();
                changed_team || chunk.dirty[layer]
            };
            if !needs_cache { continue; }
            if self.chunks.as_ref().unwrap()[index].as_ref().unwrap().slots[layer].is_none() {
                let pages = &mut self.pages[layer];
                if pages.last().is_none_or(|page| (page.caches + 1) * SPRITES_PER_CHUNK > SPRITES_PER_PAGE) {
                    pages.push(PageAllocation { page: CachePage::new(), caches: 0 });
                }
                let page = pages.last_mut().unwrap();
                let slot = CacheSlot { page: page.page.clone(), cache_id: page.caches, first_sprite: page.caches * SPRITES_PER_CHUNK };
                page.caches += 1;
                self.chunks.as_mut().unwrap()[index].as_mut().unwrap().slots[layer] = Some(slot);
            }
            self.chunks.as_mut().unwrap()[index].as_mut().unwrap().last_seen_team = Some(team);
            let list = draw_chunk(layer, cx, cy)?;
            let chunk = self.chunks.as_mut().unwrap()[index].as_mut().unwrap();
            chunk.dirty[layer] = false;
            uploads.push(CacheUpload { slot: chunk.slots[layer].as_ref().unwrap().clone(), commands: list.commands });
        }
        Ok(())
    }
    pub fn draw_batches(&self, layer: usize) -> &[CacheBatchDraw] { &self.draws[layer] }
}
impl Drop for BuildingCaches {
    fn drop(&mut self) {
        for pages in &self.pages { for page in pages { page.page.dispose(); } }
    }
}
fn pack(x: i32, y: i32) -> i32 { ((x as i16 as i32) << 16) | (y & 0xffff) }

/// The three operations used here preserve Arc IntSet's Fibonacci placement,
/// resize and ascending-table traversal, including its leading zero value.
struct ChunkSet { table: Vec<i32>, size: usize, zero: bool }
impl ChunkSet {
    fn new() -> Self { Self { table: vec![0; 64], size: 0, zero: false } }
    fn clear(&mut self) { self.table.fill(0); self.size = 0; self.zero = false; }
    fn place(&self, value: i32) -> usize {
        ((value as i64 as u64).wrapping_mul(0x9e3779b97f4a7c15) >> (self.table.len().trailing_zeros().wrapping_neg() & 63)) as usize
    }
    fn contains(&self, key: i32) -> bool {
        if key == 0 { return self.zero; }
        let mut index = self.place(key);
        loop {
            let other = self.table[index];
            if other == 0 { return false; }
            if other == key { return true; }
            index = (index + 1) & (self.table.len() - 1);
        }
    }
    fn add(&mut self, key: i32) -> bool {
        if key == 0 {
            if self.zero { return false; }
            self.zero = true; self.size += 1; return true;
        }
        let mut index = self.place(key);
        loop {
            if self.table[index] == key { return false; }
            if self.table[index] == 0 { break; }
            index = (index + 1) & (self.table.len() - 1);
        }
        self.table[index] = key;
        self.size += 1;
        if self.size >= (self.table.len() as f32 * 0.8) as usize {
            let capacity = self.table.len() * 2;
            let old = std::mem::replace(&mut self.table, vec![0; capacity]);
            for key in old.into_iter().filter(|key| *key != 0) {
                let mut index = self.place(key);
                while self.table[index] != 0 { index = (index + 1) & (capacity - 1); }
                self.table[index] = key;
            }
        }
        true
    }
    fn values(&self) -> Vec<i32> {
        let mut out = Vec::with_capacity(self.size);
        if self.zero { out.push(0); }
        out.extend(self.table.iter().copied().filter(|key| *key != 0));
        out
    }
}
