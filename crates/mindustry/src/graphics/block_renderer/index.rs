// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/world/Tile.java
use super::{
    BlockRenderer, CacheLayer, DrawList, Layer, Rect, Rules, TILE_SIZE, Tile, Viewport, World,
    WorldEvent,
};
use crate::{
    TeamId,
    arc::math::geom::QuadTree,
    graphics::{DrawCommand, building_cache_layer::BuildingCacheLayer},
    world::{
        BuildingRef,
        blocks::{
            distribution::runtime::{power_connections_of, world_power_building},
            power::PowerNode,
        },
    },
};
use std::collections::{BTreeMap, BTreeSet};

/// TilePreChangeEvent removes a tile using its *old* clip rectangle. World
/// events reach the renderer after the tile has already changed in place.
struct TileTree {
    tree: QuadTree<usize>,
    previous: BTreeMap<usize, Rect>,
}

impl TileTree {
    fn new(bounds: Rect) -> Self {
        Self {
            tree: QuadTree::new(bounds),
            previous: BTreeMap::new(),
        }
    }

    fn remove(&mut self, index: usize) {
        if let Some(old) = self.previous.remove(&index) {
            self.tree.remove(index, &mut |_| old);
        }
    }

    fn insert(&mut self, index: usize, x: f32, y: f32, size: f32) {
        let mut clip = Rect::default();
        clip.set_centered_square(x, y, size);
        self.previous.insert(index, clip);
        self.tree.insert(index, &mut |i| self.previous[&i]);
    }

    fn intersect(&self, bounds: Rect, mut visit: impl FnMut(usize)) {
        self.tree
            .intersect_each(bounds, &mut |i| self.previous[&i], &mut visit);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Camera {
    x: i32,
    y: i32,
    range_x: i32,
    range_y: i32,
    team: TeamId,
}

type Chunk = (i32, i32);

struct CacheChunk {
    batch: usize,
    team: TeamId,
    commands: [Option<Vec<DrawCommand>>; BuildingCacheLayer::AMOUNT],
}

fn chunk(x: i32, y: i32) -> Chunk {
    (x / BlockRenderer::CHUNK_SIZE, y / BlockRenderer::CHUNK_SIZE)
}

pub(super) struct BlockIndex {
    blocks: TileTree,
    cached: TileTree,
    block_lights: TileTree,
    floor_lights: TileTree,
    overlay_lights: TileTree,
    cached_layers: BTreeMap<usize, BuildingCacheLayer>,
    cache: BTreeMap<Chunk, CacheChunk>,
    chunks: Vec<Chunk>,
    camera: Option<Camera>,
    pub tiles: Vec<usize>,
    pub extra: Vec<BuildingRef>,
    pub consumers: Vec<BuildingRef>,
    pub lights: Vec<usize>,
}

impl BlockIndex {
    pub fn new(world: &World, rules: &Rules) -> Self {
        let bounds = Rect::new(0.0, 0.0, world.unit_width(), world.unit_height());
        let mut index = Self {
            blocks: TileTree::new(bounds),
            cached: TileTree::new(bounds),
            block_lights: TileTree::new(bounds),
            floor_lights: TileTree::new(bounds),
            overlay_lights: TileTree::new(bounds),
            cached_layers: BTreeMap::new(),
            cache: BTreeMap::new(),
            chunks: Vec::new(),
            camera: None,
            tiles: Vec::new(),
            extra: Vec::new(),
            consumers: Vec::new(),
            lights: Vec::new(),
        };
        // Arc insert and fill partition and visit the same tiles differently.
        for tile in &world.tiles {
            index.record_block(world, tile);
            index.record_terrain(world, tile, rules, true, true);
        }
        index
    }

    fn record_block(&mut self, world: &World, tile: &Tile) {
        let block = world.resolve_block(&tile.block);
        let center = tile
            .build_id()
            .is_none_or(|id| world.buildings[&id].tile_ref().object_id() == tile.object_id());
        if !center {
            return;
        }
        let index = tile.array(world.width());
        let (x, y) = (tile.drawx(block), tile.drawy(block));
        if !block.is_air() && block.cache_layer == CacheLayer::NORMAL {
            self.blocks.insert(index, x, y, block.clip_size);
            self.block_lights.insert(index, x, y, block.light_clip_size);
        }
        if block.draw_cached {
            self.cached.insert(index, x, y, block.clip_size);
            self.cached_layers.insert(index, block.building_cache_layer);
        }
    }

    fn record_terrain(
        &mut self,
        world: &World,
        tile: &Tile,
        rules: &Rules,
        floor_changed: bool,
        overlay_changed: bool,
    ) {
        if world.resolve_block(&tile.block).obstructs_light {
            return;
        }
        let floor = world.resolve_block(&tile.floor);
        let overlay = world.resolve_block(&tile.overlay);
        let floor_light = floor_changed && floor.emit_light;
        let overlay_light = overlay_changed && overlay.emit_light;
        if !(floor_light || overlay_light)
            || world.get_darkness(tile.x.into(), tile.y.into(), rules) >= 3.0
        {
            return;
        }
        let index = tile.array(world.width());
        if floor_light {
            self.floor_lights
                .insert(index, tile.worldx(), tile.worldy(), floor.light_clip_size);
        }
        if overlay_light {
            self.overlay_lights.insert(
                index,
                tile.worldx(),
                tile.worldy(),
                overlay.light_clip_size,
            );
        }
    }

    pub fn change(&mut self, world: &World, tile: &Tile, rules: &Rules, event: &WorldEvent) {
        self.invalidate(tile);
        let index = tile.array(world.width());
        let block_changed = matches!(event, WorldEvent::TileChanged(_));
        let floor_changed = block_changed || matches!(event, WorldEvent::FloorChanged { .. });
        let overlay_changed = block_changed || matches!(event, WorldEvent::OverlayChanged { .. });
        if floor_changed {
            self.floor_lights.remove(index);
        }
        if overlay_changed {
            self.overlay_lights.remove(index);
        }
        self.record_terrain(world, tile, rules, floor_changed, overlay_changed);
        if !block_changed {
            return;
        }
        let (x, y) = (i32::from(tile.x), i32::from(tile.y));
        self.blocks.remove(index);
        self.block_lights.remove(index);
        if let Some(layer) = self.cached_layers.remove(&index) {
            self.cached.remove(index);
            self.recache(x, y, layer);
        }
        self.record_block(world, tile);
        if let Some(&layer) = self.cached_layers.get(&index) {
            self.recache(x, y, layer);
        }
    }

    pub fn recache(&mut self, x: i32, y: i32, layer: BuildingCacheLayer) {
        if let Some(cache) = self.cache.get_mut(&chunk(x, y)) {
            cache.commands[layer as usize] = None;
        }
    }

    fn invalidate(&mut self, tile: &Tile) {
        if self.camera.is_some_and(|camera| {
            (camera.x - i32::from(tile.x)).abs() <= camera.range_x + 3
                && (camera.y - i32::from(tile.y)).abs() <= camera.range_y + 3
        }) {
            self.camera = None;
        }
    }

    pub fn process(&mut self, world: &World, view: Viewport, team: TeamId) {
        let camera = Camera {
            x: (view.x / TILE_SIZE) as i32,
            y: (view.y / TILE_SIZE) as i32,
            range_x: (view.width / TILE_SIZE / 2.0) as i32,
            range_y: (view.height / TILE_SIZE / 2.0) as i32,
            team,
        };
        if self.camera == Some(camera) {
            return;
        }
        self.camera = Some(camera);
        self.tiles.clear();
        self.lights.clear();
        self.extra.clear();
        self.chunks.clear();
        self.consumers.clear();
        let mut links = BTreeSet::new();
        let mut chunks = BTreeSet::new();
        let mut bounds = view.bounds();
        bounds.grow(TILE_SIZE * 2.0);
        // Terrain trees append independently. The position set only applies
        // to the block light query, not to floor/overlay hits on the same tile.
        self.floor_lights.intersect(bounds, |i| self.lights.push(i));
        self.overlay_lights
            .intersect(bounds, |i| self.lights.push(i));
        let mut light_positions = BTreeSet::new();
        self.block_lights.intersect(bounds, |i| {
            let tile = world.tiles.geti(i);
            if world.resolve_block(&tile.block).emit_light
                && tile
                    .build_id()
                    .is_none_or(|id| light_positions.insert(world.buildings[&id].pos()))
            {
                self.lights.push(i);
            }
        });
        self.blocks.intersect(bounds, |index| {
            let tile = world.tiles.geti(index);
            let block = world.resolve_block(&tile.block);
            if block.draw_cached {
                let key = chunk(i32::from(tile.x), i32::from(tile.y));
                if chunks.insert(key) {
                    self.chunks.push(key);
                }
            }
            let Some(id) = tile.build_id() else {
                if block.draw_dynamic {
                    self.tiles.push(index);
                }
                return;
            };
            let build = &world.buildings[&id];
            if block.has_consumers && build.team == team {
                self.consumers.push(build.object_ref());
            }
            if !block.draw_dynamic {
                self.extra.push(build.object_ref());
                return;
            }
            if links.insert(id) {
                self.tiles.push(index);
            }
            // A visible consumer can be linked to an off-screen node. Only
            // that node owns the laser draw, regardless of its sprite bounds.
            if build.power.as_ref().is_some_and(|p| !p.links.is_empty()) {
                for connection in power_connections_of(world, build, None) {
                    let other = world_power_building(world, &connection);
                    if PowerNode::definition_ref(world, &other.block).is_some()
                        && links.insert(other.id)
                    {
                        self.tiles
                            .push(world.resolve_tile(other.tile_ref()).array(world.width()));
                    }
                }
            }
        });
    }

    /// Each layer reserves the same number of sprites per chunk, including
    /// empty layers. SpriteCache draw order groups the visible chunks by the
    /// first appearance of their backing cache, not by world coordinates.
    pub fn draw_chunks(
        &mut self,
        world: &World,
        team: TeamId,
        mut draw_tile: impl FnMut(&Tile, &mut DrawList),
    ) -> DrawList {
        const SIZE: i32 = BlockRenderer::CHUNK_SIZE;
        const REQUIRED: i32 = SIZE * SIZE * BlockRenderer::MAX_SPRITES_PER_CACHE_TILE;
        const CHUNKS_PER_BATCH: usize = (16382 / REQUIRED) as usize;
        const UNITS: f32 = SIZE as f32 * TILE_SIZE;

        let mut batches: Vec<Vec<Chunk>> = Vec::new();
        let mut slots = BTreeMap::new();
        for &key @ (cx, cy) in &self.chunks {
            let batch = self.cache.len() / CHUNKS_PER_BATCH;
            let entry = self.cache.entry(key).or_insert_with(|| CacheChunk {
                batch,
                team,
                commands: Default::default(),
            });
            if entry.team != team {
                entry.team = team;
                entry.commands = Default::default();
            }
            for layer in BuildingCacheLayer::ALL {
                entry.commands[layer as usize].get_or_insert_with(|| {
                    let mut draw = DrawList::new();
                    let bounds = Rect::new(cx as f32 * UNITS, cy as f32 * UNITS, UNITS, UNITS);
                    self.cached.intersect(bounds, |i| {
                        let tile = world.tiles.geti(i);
                        if chunk(i32::from(tile.x), i32::from(tile.y)) == key
                            && self.cached_layers[&i] == layer
                        {
                            draw.z = Layer::BLOCK;
                            draw_tile(tile, &mut draw);
                            draw.reset();
                        }
                    });
                    // CacheBatch ignores individual Draw.z calls. The entire
                    // cached mesh is submitted at BuildingCacheLayer's depth.
                    for command in &mut draw.commands {
                        command.z = layer.layer();
                    }
                    draw.commands
                });
            }
            let slot = slots.entry(entry.batch).or_insert_with(|| {
                batches.push(Vec::new());
                batches.len() - 1
            });
            batches[*slot].push(key);
        }
        let mut draw = DrawList::new();
        for layer in BuildingCacheLayer::ALL {
            for key in batches.iter().flatten() {
                let commands = self.cache[key].commands[layer as usize].as_ref().unwrap();
                draw.commands.extend_from_slice(commands);
            }
        }
        draw
    }
}
