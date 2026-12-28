// Source: core/src/mindustry/graphics/FloorRenderer.java
// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/SpawnBlock.java
// Source: core/src/mindustry/world/blocks/environment/EmptyFloor.java
//! Floor draw and chunk invalidation port. Cached CPU commands currently feed
//! the desktop batch; packed GPU mesh upload and surface shader passes remain.
use super::{
    Layer,
    cache_layer::CacheLayer,
    draw::{DrawList, Primitive, RegionSource},
};
use crate::{
    arc::math::{Mathf, geom::Rect},
    core::World,
    ctype::ContentRef,
    world::{
        Block, BlockKind, TILE_SIZE, Tile,
        blocks::{
            environment::{EnvironmentBlock, Floor},
            tile_bitmask::TileBitmask,
        },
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
impl Viewport {
    pub(super) fn bounds(self) -> Rect {
        Rect::new(
            self.x - self.width / 2.0,
            self.y - self.height / 2.0,
            self.width,
            self.height,
        )
    }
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
    pub const CHUNK_UNITS: f32 = Self::CHUNK_SIZE as f32 * TILE_SIZE;
    pub fn new() -> Self {
        Self::default()
    }
    pub fn reload(&mut self, world: &World, regions: &impl RegionSource, ignore_walls: bool) {
        self.cache.clear();
        self.dirty.clear();
        self.chunks_x = (world.width() as f32 / Self::CHUNK_SIZE as f32).ceil() as i32;
        self.chunks_y = (world.height() as f32 / Self::CHUNK_SIZE as f32).ceil() as i32;
        for x in 0..self.chunks_x {
            for y in 0..self.chunks_y {
                self.cache_chunk(x, y, world, regions, ignore_walls);
            }
        }
    }
    pub fn recache_tile(&mut self, x: i32, y: i32) {
        let cx = x / Self::CHUNK_SIZE;
        let cy = y / Self::CHUNK_SIZE;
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
        let mut visible = self.chunk_range(view);
        let mut layers = BTreeSet::new();
        let bounds = view.bounds();
        visible.retain(|&(x, y)| {
            if process_changes && self.dirty.remove(&(x, y)) {
                self.cache_chunk(x, y, world, regions, ignore_walls);
            }
            Self::chunk_bounds(x, y).overlaps(bounds)
        });
        for &(x, y) in &visible {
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
        let bounds = view.bounds();
        for (x, y) in self.chunk_range(view) {
            if !Self::chunk_bounds(x, y).overlaps(bounds) {
                continue;
            }
            if let Some(batch) = self.cache[&(x, y)].get(&CacheLayer::WALLS) {
                draw.commands.extend(batch.commands.iter().cloned());
            }
        }
    }
    fn chunk_bounds(x: i32, y: i32) -> Rect {
        Rect::new(
            x as f32 * Self::CHUNK_UNITS - TILE_SIZE / 2.0,
            y as f32 * Self::CHUNK_UNITS - TILE_SIZE / 2.0,
            Self::CHUNK_UNITS + TILE_SIZE,
            Self::CHUNK_UNITS + TILE_SIZE,
        )
    }
    fn chunk_range(&self, view: Viewport) -> Vec<(i32, i32)> {
        let pad = TILE_SIZE / 2.0;
        let minx = ((view.x - view.width / 2.0 - pad) / Self::CHUNK_UNITS) as i32;
        let miny = ((view.y - view.height / 2.0 - pad) / Self::CHUNK_UNITS) as i32;
        let maxx = ((view.x + view.width / 2.0 + pad) / Self::CHUNK_UNITS).ceil() as i32;
        let maxy = ((view.y + view.height / 2.0 + pad) / Self::CHUNK_UNITS).ceil() as i32;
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
        let (x0, y0) = (cx * Self::CHUNK_SIZE, cy * Self::CHUNK_SIZE);
        let (x1, y1) = (x0 + Self::CHUNK_SIZE, y0 + Self::CHUNK_SIZE);
        for x in (x0 - 1).max(0)..(x1 + 1).min(world.width()) {
            for y in (y0 - 1).max(0)..(y1 + 1).min(world.height()) {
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
                Layer::BLOCK - 0.09
            } else {
                Layer::FLOOR
            };
            // Keep the source CacheLayer attached to every cached command.
            // Desktop consumes this metadata to execute ShaderLayer.begin/end
            // around the exact floor batch rather than inferring boundaries
            // from equal Z values.
            draw.cache_layer = Some(layer);
            for x in x0..x1.min(world.width()) {
                for y in y0..y1.min(world.height()) {
                    let tile = world.raw_tile(x, y);
                    let block = world.resolve_block(&tile.block);
                    let floor = world.floor(&tile.floor).unwrap();
                    let floor_block = world.resolve_block(&tile.floor);
                    let darkened = world
                        .environment
                        .is_darkened(tile)
                        .unwrap_or_else(|| block.is_darkened());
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
                        Self::draw_non_layer(
                            world,
                            floor_block,
                            &floor,
                            tile,
                            layer,
                            regions,
                            &mut draw,
                        );
                    }
                }
            }
            if layer == CacheLayer::WALLS {
                Self::grow_wall_sprites(&mut draw);
            }
            layers.insert(layer, draw);
        }
        self.cache.insert((cx, cy), layers);
    }

    /// Replays commands queued by Drawf.underwater once per visible liquid
    /// cache layer.  Java's FloorRenderer executes the deferred runnable from
    /// drawLayer(layer), after that layer's mesh and before ShaderLayer.end;
    /// command expansion preserves that ordering in the retained DrawList.
    pub fn expand_underwater(&self, draw: &mut DrawList) {
        let liquid_layers: BTreeSet<i32> = draw
            .commands
            .iter()
            .filter_map(|command| command.cache_layer)
            .filter(|&layer| {
                CacheLayer::is_liquid_id(layer)
            })
            .collect();
        let mut lights = Vec::with_capacity(draw.lights.len());
        for request in draw.lights.drain(..) {
            let underwater = match &request {
                super::light_renderer::LightRequest::Circle { underwater, .. }
                | super::light_renderer::LightRequest::Line { underwater, .. }
                | super::light_renderer::LightRequest::Sprite { underwater, .. } => *underwater,
            };
            if !underwater {
                lights.push(request);
            } else {
                for _ in &liquid_layers {
                    let mut copy = request.clone();
                    super::light_renderer::LightRenderer::set_underwater(&mut copy, false);
                    lights.push(copy);
                }
            }
        }
        draw.lights = lights;
        if liquid_layers.is_empty() {
            draw.commands.retain(|command| !command.underwater);
            return;
        }
        let queued: Vec<_> = draw
            .commands
            .iter()
            .filter(|command| command.underwater)
            .cloned()
            .collect();
        let mut expanded = Vec::with_capacity(draw.commands.len() + queued.len() * liquid_layers.len());
        let mut active_layer = None;
        for command in draw.commands.drain(..).filter(|command| !command.underwater) {
            if active_layer.is_some_and(|layer| command.cache_layer != Some(layer)) {
                let layer = active_layer.take().unwrap();
                if liquid_layers.contains(&layer) {
                    for queued_command in &queued {
                        let mut copy = queued_command.clone();
                        copy.cache_layer = Some(layer);
                        copy.blend = super::draw::BlendMode::Underwater;
                        copy.underwater = false;
                        expanded.push(copy);
                    }
                }
            }
            if command.cache_layer.is_some() {
                active_layer = command.cache_layer;
            } else if active_layer.is_some() {
                let layer = active_layer.take().unwrap();
                if liquid_layers.contains(&layer) {
                    for queued_command in &queued {
                        let mut copy = queued_command.clone();
                        copy.cache_layer = Some(layer);
                        copy.blend = super::draw::BlendMode::Underwater;
                        copy.underwater = false;
                        expanded.push(copy);
                    }
                }
            }
            expanded.push(command);
        }
        if let Some(layer) = active_layer {
            if liquid_layers.contains(&layer) {
                for queued_command in &queued {
                    let mut copy = queued_command.clone();
                    copy.cache_layer = Some(layer);
                    copy.blend = super::draw::BlendMode::Underwater;
                    copy.underwater = false;
                    expanded.push(copy);
                }
            }
        }
        draw.commands = expanded;
    }
    /// FloorRenderBatch expands wall rectangles around the rotation pivot.
    /// Raw vertex submissions, including colored quads, are not expanded.
    fn grow_wall_sprites(draw: &mut DrawList) {
        const GROW: f32 = 0.04;
        for command in &mut draw.commands {
            let size = match &mut command.primitive {
                Primitive::Sprite { size, origin, .. } => {
                    origin[0] += GROW;
                    origin[1] += GROW;
                    size
                }
                Primitive::SpriteSlice { size, .. } => size,
                _ => continue,
            };
            size[0] += GROW * 2.0;
            size[1] += GROW * 2.0;
        }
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
        let definition = world.environment.definitions[&block.object_id()].borrow();
        match &*definition {
            EnvironmentBlock::Air(_) => return,
            EnvironmentBlock::SpawnBlock(spawn) if !spawn.draw_in_context(tile.is_editor_tile()) => {
                return;
            }
            _ => {}
        }
        let empty = matches!(&*definition, EnvironmentBlock::EmptyFloor(_));
        if !empty {
            Self::draw_main(world, block, floor, tile, regions, draw);
        }
        if floor.draw_edge_in || empty {
            Self::draw_edges(world, block, floor, tile, regions, draw);
        }
        // ColoredFloor.drawOverlay resets tint before the inherited overlay pass.
        if matches!(&*definition, EnvironmentBlock::ColoredFloor(_)) {
            draw.color = crate::arc::graphics::Color::WHITE;
        }
        if !world.resolve_block(&tile.overlay).is_air()
            && tile.overlay.object_id() != block.object_id()
        {
            Self::draw_base(
                world,
                world.resolve_block(&tile.overlay),
                &world.floor(&tile.overlay).unwrap(),
                tile,
                regions,
                draw,
            );
        }
        if !world.resolve_block(&tile.overlay).is_air()
            && tile.floor.object_id() == block.object_id()
            && floor.is_liquid
            && !empty
        {
            draw.color.a = 1.0 - floor.overlay_alpha;
            Self::draw_main(world, block, floor, tile, regions, draw);
            draw.reset();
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
            let tile_size = floor.tiling_size;
            let cell = floor.tile_size_pixels as f32;
            let packed =
                (((x / tile_size) as i16 as i32) << 16) | ((y / tile_size) as i16 as u16 as i32);
            let index = Mathf::random_seed_int(packed as i64, 0, floor.tiling_variants - 1);
            draw.sprite_slice(
                format!("{name}-tile{}", index + 1),
                [
                    (x % tile_size) as f32 * cell,
                    (tile_size - 1 - y % tile_size) as f32 * cell,
                    cell,
                    cell,
                ],
                [tile.worldx(), tile.worldy()],
                [TILE_SIZE; 2],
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
    fn neighbor_floor<'a>(
        world: &'a World,
        block: &Block,
        tile: &Tile,
        other: &Tile,
    ) -> (&'a Block, std::cell::Ref<'a, Floor>) {
        let reference = if block.object_id() == tile.floor.object_id()
            || world.resolve_block(&other.overlay).is_air()
        {
            &other.floor
        } else {
            &other.overlay
        };
        (
            world.resolve_block(reference),
            world.floor(reference).unwrap(),
        )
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
            let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else {
                continue;
            };
            let (other_block, ob) = Self::neighbor_floor(world, block, tile, other);
            let do_edge = Self::real_blend(world, &ob, other)
                > Self::real_blend(world, floor, tile)
                || !regions.has_region(&Self::edge_name(world, floor));
            if ob.draw_edge_out
                && do_edge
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
            let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else {
                continue;
            };
            let other_block = world.resolve_block(&other.floor);
            let ob = world.floor(&other.floor).unwrap();
            if ob.draw_edge_out
                && other_block.cache_layer == layer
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
            world.resolve_block(reference).id as i32
                + if block.object_id() != tile.floor.object_id() && reference == &tile.floor {
                    99999
                } else {
                    0
                }
        });
        for reference in blenders {
            for (i, [dx, dy]) in D8.into_iter().enumerate() {
                let Some(other) = world.tile(tile.x as i32 + dx, tile.y as i32 + dy) else {
                    continue;
                };
                let (other_block, ob) = Self::neighbor_floor(world, block, tile, other);
                if other_block.object_id() == reference.object_id()
                    && (!check_id || dirs[i] == Some(reference.object_id()))
                {
                    let name = Self::edge_name(world, &ob);
                    let region = regions.region(&name);
                    // Floor.load splits fixed-size tiles, not equal thirds.
                    // Malformed edge grids use the atlas error sprite in all cells.
                    let cell = ob.tile_size_pixels;
                    if region.width as i32 / cell != 3 || region.height as i32 / cell != 3 {
                        crate::world::draw::sprite(
                            draw,
                            &regions.region("error"),
                            tile.worldx(),
                            tile.worldy(),
                            0.0,
                        );
                        continue;
                    }
                    let cell = cell as f32;
                    draw.sprite_slice(
                        name,
                        [(1 - dx) as f32 * cell, (1 + dy) as f32 * cell, cell, cell],
                        [tile.worldx(), tile.worldy()],
                        [TILE_SIZE; 2],
                        0.0,
                    );
                }
            }
        }
    }
}
