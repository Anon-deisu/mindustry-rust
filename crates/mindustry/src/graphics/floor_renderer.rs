// Source: core/src/mindustry/graphics/FloorRenderer.java
// Source: core/src/mindustry/world/blocks/environment/Floor.java
//! Floor draw and chunk invalidation port. Cached CPU commands currently feed
//! the desktop batch; packed GPU mesh upload and surface shader passes remain.
use super::{
    Layer,
    cache_layer::CacheLayer,
    draw::{DrawList, RegionSource},
};
use crate::{
    ContentId,
    arc::math::Mathf,
    core::World,
    world::{
        BlockKind, Tile,
        blocks::{environment::Floor, tile_bitmask::TileBitmask},
    },
};
use std::collections::{BTreeMap, BTreeSet};

const D8: [[i32; 2]; 8] = [
    [1, 0],
    [1, 1],
    [0, 1],
    [-1, 1],
    [-1, 0],
    [-1, -1],
    [0, -1],
    [1, -1],
];

/// Camera center and world-unit dimensions, before conversion to pixels.
#[derive(Clone, Copy, Debug)]
pub struct Viewport {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Default)]
pub struct FloorRenderer {
    cache: BTreeMap<(i32, i32), BTreeMap<i32, DrawList>>,
    dirty: BTreeSet<(i32, i32)>,
    chunks_x: i32,
    chunks_y: i32,
}

impl FloorRenderer {
    /// Floor.createIcons: multiply the edge stencil by the repeating base icon.
    /// All pixels are RGBA8 in top-left row order, matching Arc Pixmap.
    pub fn create_edge_pixels(
        base: &[u8],
        base_width: u32,
        base_height: u32,
        stencil: &[u8],
        stencil_width: u32,
        stencil_height: u32,
    ) -> Vec<u8> {
        let mut output = vec![0; (stencil_width * stencil_height * 4) as usize];
        for x in 0..stencil_width {
            for y in 0..stencil_height {
                let source = (((y % base_height) * base_width + x % base_width) * 4) as usize;
                let target = ((y * stencil_width + x) * 4) as usize;
                for channel in 0..4 {
                    output[target + channel] = (base[source + channel] as f32
                        * stencil[target + channel] as f32
                        / 255.0) as u8;
                }
            }
        }
        output
    }
    pub const CHUNK_SIZE: i32 = 30;
    pub const CHUNK_UNITS: f32 = 240.0;
    pub fn new() -> Self {
        Self::default()
    }
    pub fn reload(&mut self, world: &World, regions: &impl RegionSource, ignore_walls: bool) {
        self.cache.clear();
        self.dirty.clear();
        self.chunks_x = (world.width() as f32 / 30.0).ceil() as i32;
        self.chunks_y = (world.height() as f32 / 30.0).ceil() as i32;
        for x in 0..self.chunks_x {
            for y in 0..self.chunks_y {
                self.cache_chunk(x, y, world, regions, ignore_walls);
            }
        }
    }
    pub fn recache_tile(&mut self, x: i32, y: i32) {
        let cx = x / 30;
        let cy = y / 30;
        if cx >= 0 && cy >= 0 && cx < self.chunks_x && cy < self.chunks_y {
            self.dirty.insert((cx, cy));
        }
    }
    pub fn draw_floor(
        &mut self,
        world: &World,
        regions: &impl RegionSource,
        view: Viewport,
        draw: &mut DrawList,
        process_changes: bool,
        ignore_walls: bool,
    ) {
        let visible = self.visible_chunks(view);
        let mut layers = BTreeSet::new();
        for &(x, y) in &visible {
            if process_changes && self.dirty.remove(&(x, y)) {
                self.cache_chunk(x, y, world, regions, ignore_walls);
            }
            for &layer in self.cache[&(x, y)].keys() {
                if layer != CacheLayer::WALLS {
                    layers.insert(layer);
                }
            }
        }
        for layer in layers {
            for key in &visible {
                if let Some(batch) = self.cache[key].get(&layer) {
                    draw.commands.extend(batch.commands.iter().cloned());
                }
            }
        }
    }
    pub fn draw_walls(&self, view: Viewport, draw: &mut DrawList) {
        for key in self.visible_chunks(view) {
            if let Some(batch) = self.cache[&key].get(&CacheLayer::WALLS) {
                draw.commands.extend(batch.commands.iter().cloned());
            }
        }
    }
    fn visible_chunks(&self, view: Viewport) -> Vec<(i32, i32)> {
        let minx = ((view.x - view.width / 2.0 - 4.0) / 240.0) as i32;
        let miny = ((view.y - view.height / 2.0 - 4.0) / 240.0) as i32;
        let maxx = ((view.x + view.width / 2.0 + 4.0) / 240.0).ceil() as i32;
        let maxy = ((view.y + view.height / 2.0 + 4.0) / 240.0).ceil() as i32;
        let mut out = Vec::new();
        for x in minx.max(0)..=maxx.min(self.chunks_x - 1) {
            for y in miny.max(0)..=maxy.min(self.chunks_y - 1) {
                out.push((x, y));
            }
        }
        out
    }
    fn cache_chunk(
        &mut self,
        cx: i32,
        cy: i32,
        world: &World,
        regions: &impl RegionSource,
        ignore_walls: bool,
    ) {
        let mut used = BTreeSet::new();
        for x in (cx * 30 - 1).max(0)..((cx + 1) * 30 + 1).min(world.width()) {
            for y in (cy * 30 - 1).max(0)..((cy + 1) * 30 + 1).min(world.height()) {
                let tile = world.raw_tile(x, y);
                let block = world.block(tile.block);
                let wall = !ignore_walls && block.cache_layer != CacheLayer::NORMAL;
                if wall {
                    used.insert(block.cache_layer);
                }
                if !wall || world.is_accessible(x, y) {
                    used.insert(world.block(tile.floor).cache_layer);
                }
            }
        }
        let mut layers = BTreeMap::new();
        for layer in used {
            let mut draw = DrawList::new();
            draw.z = if layer == CacheLayer::WALLS {
                Layer::BLOCK
            } else {
                Layer::FLOOR
            };
            for x in cx * 30..((cx + 1) * 30).min(world.width()) {
                for y in cy * 30..((cy + 1) * 30).min(world.height()) {
                    let tile = world.raw_tile(x, y);
                    let block = world.block(tile.block);
                    let floor = &world.floors[&tile.floor];
                    let darkened = world.environment.is_darkened(tile).unwrap_or_else(|| {
                        block.solid
                            && ((!block.synthetic() && block.fills_tile) || block.force_dark)
                    });
                    if block.cache_layer == layer
                        && layer == CacheLayer::WALLS
                        && !(darkened && tile.data >= 5)
                    {
                        super::block_renderer::BlockRenderer::draw_default_tile(
                            world, tile, regions, &mut draw,
                        );
                    } else if floor.block.cache_layer == layer
                        && (ignore_walls
                            || world.is_accessible(x, y)
                            || block.cache_layer != CacheLayer::WALLS
                            || !block.fills_tile)
                    {
                        Self::draw_base(world, floor, tile, regions, &mut draw);
                    } else if floor.block.cache_layer != layer && layer != CacheLayer::WALLS {
                        Self::draw_non_layer(world, floor, tile, layer, regions, &mut draw);
                    }
                }
            }
            layers.insert(layer, draw);
        }
        self.cache.insert((cx, cy), layers);
    }
    pub fn draw_base(
        world: &World,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if world
            .environment
            .draw(world, tile, floor.block.id, regions, draw)
        {
            return;
        }
        Self::draw_base_inherited(world, floor, tile, regions, draw);
    }
    /// Floor.drawBase body without virtual redispatch, for original subclass
    /// super.drawBase calls such as ColoredFloor.
    pub fn draw_base_inherited(
        world: &World,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if floor.block.id == 0 {
            return;
        }
        if floor.block.subclass.as_deref() == Some("SpawnBlock") {
            return;
        }
        if floor.block.subclass.as_deref() == Some("EmptyFloor") {
            Self::draw_edges(world, floor, tile, regions, draw);
            if tile.overlay != 0 && tile.overlay != floor.block.id {
                Self::draw_base(world, &world.floors[&tile.overlay], tile, regions, draw);
            }
            return;
        }
        Self::draw_main(world, floor, tile, regions, draw);
        if floor.draw_edge_in {
            Self::draw_edges(world, floor, tile, regions, draw);
        }
        // ColoredFloor.drawOverlay resets tint before the inherited overlay pass.
        if matches!(
            world.environment.definitions.get(&floor.block.id),
            Some(crate::world::blocks::environment::EnvironmentBlock::ColoredFloor(_))
        ) {
            draw.color = crate::arc::graphics::Color::WHITE;
        }
        if tile.overlay != 0 && tile.overlay != floor.block.id {
            Self::draw_base(world, &world.floors[&tile.overlay], tile, regions, draw);
        }
        if tile.overlay != 0 && tile.floor == floor.block.id && floor.is_liquid {
            draw.color.a = 1.0 - floor.overlay_alpha;
            Self::draw_main(world, floor, tile, regions, draw);
            draw.reset();
        }
    }
    pub fn draw_main(
        world: &World,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if world
            .environment
            .draw_floor_main(world, floor, tile, regions, draw)
        {
            return;
        }
        let x = tile.x as i32;
        let y = tile.y as i32;
        let name = &floor.block.name;
        if floor.tiling_variants > 0 {
            let base = regions.region(&format!("{name}-tile1"));
            let tile_size = (base.width / 32.0) as i32;
            let packed =
                (((x / tile_size) as i16 as i32) << 16) | ((y / tile_size) as i16 as u16 as i32);
            let index = Mathf::random_seed_int(packed as i64, 0, floor.tiling_variants - 1);
            draw.sprite_slice(
                format!("{name}-tile{}", index + 1),
                [
                    (x % tile_size * 32) as f32,
                    ((tile_size - 1 - y % tile_size) * 32) as f32,
                    32.0,
                    32.0,
                ],
                [tile.worldx(), tile.worldy()],
                [8.0, 8.0],
                0.0,
            );
        } else {
            let region_name = if floor.autotile {
                let mut bits = 0;
                for (i, [dx, dy]) in D8.into_iter().enumerate() {
                    let other = world.tile(x + dx, y + dy);
                    let same = world
                        .environment
                        .check_floor_autotile_same(world, floor, tile, other)
                        .unwrap_or_else(|| {
                            other.is_some_and(|other| {
                                let id = if floor.block.id == tile.floor {
                                    other.floor
                                } else {
                                    other.overlay
                                };
                                world.floors[&id].blend_group == floor.blend_group
                            })
                        });
                    if same {
                        bits |= 1 << i;
                    }
                }
                let bit = TileBitmask::VALUES[bits];
                if bit == 13 && floor.autotile_mid_variants > 1 {
                    let variant = floor.variant(x, y, floor.autotile_mid_variants);
                    if variant == 0 {
                        format!("{name}-13")
                    } else {
                        format!("{name}-mid-{}", variant + 1)
                    }
                } else if floor.autotile_variants > 1 {
                    format!(
                        "{name}-{}-{bit}",
                        floor.variant(x, y, floor.autotile_variants) + 1
                    )
                } else {
                    format!("{name}-{bit}")
                }
            } else if floor.block.variants > 0 {
                format!("{name}{}", floor.variant(x, y, floor.block.variants) + 1)
            } else {
                name.clone()
            };
            let region = regions.region(&region_name);
            draw.sprite(
                region_name,
                tile.worldx(),
                tile.worldy(),
                region.width * region.scale,
                region.height * region.scale,
                0.0,
            );
        }
        draw.color.a = 1.0;
    }
    fn edge_name(world: &World, floor: &Floor) -> String {
        format!("{}-edge", world.floors[&floor.blend_group].block.name)
    }
    fn real_blend(world: &World, floor: &Floor, tile: &Tile) -> i32 {
        if world.floors[&tile.floor].is_liquid
            && tile.overlay != 0
            && world.block(tile.overlay).kind != BlockKind::OreBlock
        {
            -(world.floors[&tile.overlay].blend_id | (world.floors[&tile.floor].blend_id << 15))
        } else {
            floor.blend_id
        }
    }
    fn neighbor_floor<'a>(world: &'a World, floor: &Floor, tile: &Tile, other: &Tile) -> &'a Floor {
        &world.floors[&if floor.block.id == tile.floor || other.overlay == 0 {
            other.floor
        } else {
            other.overlay
        }]
    }
    fn draw_edges(
        world: &World,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut blenders = BTreeSet::new();
        let mut dirs = [0; 8];
        let real_cache = world.block(tile.floor).cache_layer;
        for (i, [dx, dy]) in D8.into_iter().enumerate() {
            let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else {
                continue;
            };
            let ob = Self::neighbor_floor(world, floor, tile, other);
            let do_edge = Self::real_blend(world, ob, other) > Self::real_blend(world, floor, tile)
                || !regions.has_region(&Self::edge_name(world, floor));
            if ob.draw_edge_out
                && do_edge
                && world.block(other.floor).cache_layer == real_cache
                && regions.has_region(&Self::edge_name(world, ob))
            {
                blenders.insert(ob.block.id);
                dirs[i] = ob.block.id;
            }
        }
        Self::draw_blended(world, floor, tile, regions, draw, blenders, dirs, true);
    }
    fn draw_non_layer(
        world: &World,
        floor: &Floor,
        tile: &Tile,
        layer: i32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut blenders = BTreeSet::new();
        let mut dirs = [0; 8];
        for (i, [dx, dy]) in D8.into_iter().enumerate() {
            let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else {
                continue;
            };
            let ob = &world.floors[&other.floor];
            if ob.draw_edge_out
                && ob.block.cache_layer == layer
                && regions.has_region(&Self::edge_name(world, ob))
                && blenders.insert(ob.block.id)
            {
                dirs[i] = ob.block.id;
            }
        }
        Self::draw_blended(world, floor, tile, regions, draw, blenders, dirs, false);
    }
    fn draw_blended(
        world: &World,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        blenders: BTreeSet<ContentId>,
        dirs: [ContentId; 8],
        check_id: bool,
    ) {
        let mut blenders: Vec<_> = blenders.into_iter().collect();
        blenders.sort_by_key(|&id| {
            id as i32
                + if floor.block.id != tile.floor && id == tile.floor {
                    99999
                } else {
                    0
                }
        });
        for id in blenders {
            for (i, [dx, dy]) in D8.into_iter().enumerate() {
                let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else {
                    continue;
                };
                let ob = Self::neighbor_floor(world, floor, tile, other);
                if ob.block.id == id && (!check_id || dirs[i] == id) {
                    let name = Self::edge_name(world, ob);
                    let region = regions.region(&name);
                    let cell_w = region.width / 3.0;
                    let cell_h = region.height / 3.0;
                    draw.sprite_slice(
                        name,
                        [
                            (1 - dx) as f32 * cell_w,
                            (1 + dy) as f32 * cell_h,
                            cell_w,
                            cell_h,
                        ],
                        [tile.worldx(), tile.worldy()],
                        [cell_w * region.scale, cell_h * region.scale],
                        0.0,
                    );
                }
            }
        }
    }
}
