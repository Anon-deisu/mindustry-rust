// Source: core/src/mindustry/graphics/FloorRenderer.java
// Source: core/src/mindustry/world/blocks/environment/Floor.java
//! Floor cache, visibility and liquid-layer draw scheduling. The desktop floor
//! request executes these layer batches with the original surface shader passes.
use super::{
    Layer,
    cache_layer::{CacheLayer, CacheLayers},
    draw::{DrawList, Primitive, RegionSource},
};
use crate::{
    ctype::ContentRef,
    arc::math::Mathf,
    core::World,
    world::{
        Block, BlockKind, Tile,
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

pub struct FloorRenderer {
    cache: BTreeMap<(i32, i32), BTreeMap<i32, DrawList>>,
    dirty: BTreeSet<(i32, i32)>,
    chunks_x: i32,
    chunks_y: i32,
    cache_loaded: bool,
    editor: bool,
    pub cache_layers: CacheLayers,
}

impl Default for FloorRenderer {
    fn default() -> Self {
        Self {
            cache: BTreeMap::new(), dirty: BTreeSet::new(),
            chunks_x: 0, chunks_y: 0, cache_loaded: false, editor: false,
            cache_layers: CacheLayers::init(),
        }
    }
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
    pub(crate) fn for_editor() -> Self {
        Self { editor: true, ..Self::default() }
    }
    pub fn is_loaded(&self) -> bool {
        self.cache_loaded
    }
    /// Retained geometry for the editor GPU cache; reading never recaches a chunk.
    pub(crate) fn cached_chunk(&self, x: i32, y: i32) -> &BTreeMap<i32, DrawList> {
        &self.cache[&(x, y)]
    }
    pub fn reload(&mut self, world: &World, regions: &impl RegionSource, ignore_walls: bool) {
        self.cache_loaded = true;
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
    /// Renderer.draw registers this at Layer.floor before Groups.draw runs.
    /// Bodies submitted by later entities are therefore present at execution.
    pub fn draw_floor(
        &mut self,
        _world: &World,
        _regions: &impl RegionSource,
        view: Viewport,
        draw: &mut DrawList,
        process_changes: bool,
        ignore_walls: bool,
    ) {
        let z = draw.z;
        draw.z = Layer::FLOOR;
        draw.defer_world(super::draw::WorldDrawKind::Floor {
            view: [view.x, view.y, view.width, view.height],
            process_changes,
            ignore_walls,
        });
        draw.z = z;
    }
    /// FloorRenderer.drawFloor's preliminary layer check, at the deferred floor
    /// request rather than during entity submission.
    pub fn prepare_layers(
        &mut self,
        world: &World,
        regions: &impl RegionSource,
        view: Viewport,
        process_changes: bool,
        ignore_walls: bool,
    ) -> Vec<CacheLayer> {
        let visible = self.visible_chunks(view);
        let mut layers = BTreeSet::new();
        for &(x, y) in &visible {
            if process_changes && self.dirty.remove(&(x, y)) {
                self.cache_chunk(x, y, world, regions, ignore_walls);
            }
            if Self::chunk_overlaps(x, y, view) {
                for &layer in self.cache[&(x, y)].keys() {
                    if layer != CacheLayer::WALLS {
                        layers.insert(layer);
                    }
                }
            }
        }
        layers.into_iter().map(|layer| self.cache_layers.all[layer as usize].clone()).collect()
    }
    /// FloorRenderer.drawLayer's cache geometry only; the native caller brackets
    /// this with layer.begin/end and replays the underwater queue between them.
    pub fn draw_layer(&self, layer: i32, view: Viewport, draw: &mut DrawList) {
        for key in self.visible_chunks(view) {
            if Self::chunk_overlaps(key.0, key.1, view) {
                if let Some(batch) = self.cache[&key].get(&layer) {
                    // The game submits float colors, unlike the editor's packed
                    // mesh. Reproduce Arc's even alpha byte and FloorRenderer's
                    // 255/254 vertex correction only on game cache replay.
                    draw.commands.extend(batch.commands.iter().cloned().map(|mut command| {
                        let alpha = (command.color.a * 255.0) as u8 & 0xfe;
                        command.color.a = alpha as f32 / 254.0;
                        command
                    }));
                }
            }
        }
    }
    pub fn draw_walls(&self, view: Viewport, draw: &mut DrawList) {
        let z = draw.z;
        draw.z = Layer::BLOCK - 0.09;
        draw.defer_world(super::draw::WorldDrawKind::FloorWalls {
            view: [view.x, view.y, view.width, view.height],
        });
        draw.z = z;
    }
    fn chunk_overlaps(x: i32, y: i32, view: Viewport) -> bool {
        let min_x = x as f32 * Self::CHUNK_UNITS - 4.0;
        let min_y = y as f32 * Self::CHUNK_UNITS - 4.0;
        let max_x = (x + 1) as f32 * Self::CHUNK_UNITS + 4.0;
        let max_y = (y + 1) as f32 * Self::CHUNK_UNITS + 4.0;
        min_x < view.x + view.width / 2.0 && max_x > view.x - view.width / 2.0
            && min_y < view.y + view.height / 2.0 && max_y > view.y - view.height / 2.0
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
                let block = world.resolve_block(&tile.block);
                let wall = !ignore_walls && block.cache_layer != CacheLayer::NORMAL;
                if wall {
                    used.insert(block.cache_layer);
                }
                if !wall || world.is_accessible(x, y) {
                    used.insert(world.resolve_block(&tile.floor).cache_layer);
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
                    let block = world.resolve_block(&tile.block);
                    let floor = world.floor(&tile.floor).unwrap();
                    let floor_block = world.resolve_block(&tile.floor);
                    // EditorTile.isDarkened is false on the canvas. During in-game
                    // editing the same tiles use the normal world renderer.
                    let darkened = !(self.editor && tile.is_editor_tile())
                        && world.environment.is_darkened(tile).unwrap_or_else(|| block.is_darkened());
                    if block.cache_layer == layer
                        && layer == CacheLayer::WALLS
                        && !(darkened && tile.data >= 5)
                    {
                        super::block_renderer::BlockRenderer::draw_default_tile(
                            world, tile, regions, &mut draw,
                        );
                    } else if floor_block.cache_layer == layer
                        && (ignore_walls
                            || world.is_accessible(x, y)
                            || block.cache_layer != CacheLayer::WALLS
                            || !block.fills_tile)
                    {
                        Self::draw_base(world, floor_block, &floor, tile, regions, &mut draw);
                    } else if floor_block.cache_layer != layer && layer != CacheLayer::WALLS {
                        Self::draw_non_layer(world, floor_block, &floor, tile, layer, regions, &mut draw);
                    }
                }
            }
            // FloorRenderBatch expands each wall sprite by 0.04 on every
            // side before packing. Keep the rotation pivot in world space.
            if layer == CacheLayer::WALLS {
                for command in &mut draw.commands {
                    match &mut command.primitive {
                        Primitive::Sprite { size, origin, .. } => {
                            for axis in 0..2 {
                                size[axis] += 0.08;
                                origin[axis] += 0.04;
                            }
                        }
                        Primitive::SpriteSlice { size, .. } => {
                            size[0] += 0.08;
                            size[1] += 0.08;
                        }
                        _ => {}
                    }
                }
            }
            layers.insert(layer, draw);
        }
        self.cache.insert((cx, cy), layers);
    }
    pub fn draw_base(
        world: &World,
        block: &Block,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if world
            .environment
            .draw(world, tile, &block.reference(), regions, draw)
        {
            return;
        }
        Self::draw_base_inherited(world, block, floor, tile, regions, draw);
    }
    /// Floor.drawBase body without virtual redispatch, for original subclass
    /// super.drawBase calls such as ColoredFloor.
    pub fn draw_base_inherited(
        world: &World,
        block: &Block,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if block.id() == 0 {
            return;
        }
        if world.blocks.class(&block.reference()) == crate::world::BlockClass::EmptyFloor {
            Self::draw_edges(world, block, floor, tile, regions, draw);
            if !world.resolve_block(&tile.overlay).is_air() && tile.overlay.object_id() != block.object_id() {
                Self::draw_base(world, world.resolve_block(&tile.overlay), &world.floor(&tile.overlay).unwrap(), tile, regions, draw);
            }
            return;
        }
        Self::draw_main(world, block, floor, tile, regions, draw);
        if floor.draw_edge_in {
            Self::draw_edges(world, block, floor, tile, regions, draw);
        }
        // ColoredFloor.drawOverlay resets tint before the inherited overlay pass.
        if matches!(
            world.environment.definitions.get(&block.object_id()).map(|definition| definition.borrow()).as_deref(),
            Some(crate::world::blocks::environment::EnvironmentBlock::ColoredFloor(_))
        ) {
            draw.color = crate::arc::graphics::Color::WHITE;
        }
        if !world.resolve_block(&tile.overlay).is_air() && tile.overlay.object_id() != block.object_id() {
            Self::draw_base(world, world.resolve_block(&tile.overlay), &world.floor(&tile.overlay).unwrap(), tile, regions, draw);
        }
        if !world.resolve_block(&tile.overlay).is_air() && tile.floor.object_id() == block.object_id() && floor.is_liquid {
            draw.color.a = (1.0 - floor.overlay_alpha).clamp(0.0, 1.0);
            Self::draw_main(world, block, floor, tile, regions, draw);
            draw.color = crate::arc::graphics::Color::WHITE;
        }
    }
    pub fn draw_main(
        world: &World,
        block: &Block,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if world
            .environment
            .draw_floor_main(world, block, tile, regions, draw)
        {
            return;
        }
        let x = tile.x as i32;
        let y = tile.y as i32;
        let name = &block.name;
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
                        .check_floor_autotile_same(world, block, tile, other)
                        .unwrap_or_else(|| {
                            other.is_some_and(|other| {
                                let id = if block.object_id() == tile.floor.object_id() {
                                    &other.floor
                                } else {
                                    &other.overlay
                                };
                                world.floor(id).unwrap().blend_group == floor.blend_group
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
            } else if block.variants > 0 {
                format!("{name}{}", floor.variant(x, y, block.variants) + 1)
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
        format!("{}-edge", world.resolve_block(&floor.blend_group).name)
    }
    fn real_blend(world: &World, floor: &Floor, tile: &Tile) -> i32 {
        let tile_floor = world.floor(&tile.floor).unwrap();
        if tile_floor.is_liquid
            && !world.resolve_block(&tile.overlay).is_air()
            && world.resolve_block(&tile.overlay).kind != BlockKind::OreBlock
        {
            -(world.floor(&tile.overlay).unwrap().blend_id | (tile_floor.blend_id << 15))
        } else {
            floor.blend_id
        }
    }
    fn neighbor_floor<'a>(world: &'a World, block: &Block, tile: &Tile, other: &Tile) -> (&'a Block, std::cell::Ref<'a, Floor>) {
        let reference = if block.object_id() == tile.floor.object_id() || world.resolve_block(&other.overlay).is_air() {
            &other.floor
        } else {
            &other.overlay
        };
        (world.resolve_block(reference), world.floor(reference).unwrap())
    }
    fn draw_edges(
        world: &World,
        block: &Block,
        floor: &Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut blenders = BTreeMap::new();
        let mut dirs = [None; 8];
        let real_cache = world.resolve_block(&tile.floor).cache_layer;
        for (i, [dx, dy]) in D8.into_iter().enumerate() {
            let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else { continue; };
            let (other_block, ob) = Self::neighbor_floor(world, block, tile, other);
            let do_edge = Self::real_blend(world, &ob, other) > Self::real_blend(world, floor, tile)
                || !regions.has_region(&Self::edge_name(world, floor));
            if ob.draw_edge_out && do_edge
                && world.resolve_block(&other.floor).cache_layer == real_cache
                && regions.has_region(&Self::edge_name(world, &ob))
            {
                blenders.insert(other_block.object_id(), other_block.reference());
                dirs[i] = Some(other_block.object_id());
            }
        }
        Self::draw_blended(world, block, tile, regions, draw, blenders, dirs, true);
    }
    fn draw_non_layer(
        world: &World,
        block: &Block,
        _floor: &Floor,
        tile: &Tile,
        layer: i32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let mut blenders = BTreeMap::new();
        let mut dirs = [None; 8];
        for (i, [dx, dy]) in D8.into_iter().enumerate() {
            let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else { continue; };
            let other_block = world.resolve_block(&other.floor);
            let ob = world.floor(&other.floor).unwrap();
            if ob.draw_edge_out && other_block.cache_layer == layer
                && regions.has_region(&Self::edge_name(world, &ob))
                && !blenders.contains_key(&other_block.object_id())
            {
                blenders.insert(other_block.object_id(), other.floor.clone());
                dirs[i] = Some(other_block.object_id());
            }
        }
        Self::draw_blended(world, block, tile, regions, draw, blenders, dirs, false);
    }
    fn draw_blended(
        world: &World,
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        blenders: BTreeMap<u64, ContentRef>,
        dirs: [Option<u64>; 8],
        check_id: bool,
    ) {
        let mut blenders: Vec<_> = blenders.into_values().collect();
        blenders.sort_by_key(|reference| {
            world.resolve_block(reference).id() as i32
                + if block.object_id() != tile.floor.object_id() && reference == &tile.floor { 99999 } else { 0 }
        });
        for reference in blenders {
            for (i, [dx, dy]) in D8.into_iter().enumerate() {
                let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else { continue; };
                let (other_block, ob) = Self::neighbor_floor(world, block, tile, other);
                if other_block.object_id() == reference.object_id()
                    && (!check_id || dirs[i] == Some(reference.object_id()))
                {
                    let name = Self::edge_name(world, &ob);
                    let region = regions.region(&name);
                    // Floor.load splits the stencil into 32px cells. Arc's
                    // TextureRegion.split discards incomplete rows/columns
                    // and creates fresh regions with the default pixel scale.
                    if region.width as i32 / 32 == 3 && region.height as i32 / 32 == 3 {
                        draw.sprite_slice(name,
                            [(1-dx) as f32 * 32.0, (1+dy) as f32 * 32.0, 32.0, 32.0],
                            [tile.worldx(), tile.worldy()], [8.0, 8.0], 0.0);
                    } else {
                        let error = regions.region("error");
                        crate::world::draw::sprite(draw, &error, tile.worldx(), tile.worldy(), 0.0);
                    }
                }
            }
        }
    }
}
