// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/environment/StaticWall.java
//! Source block traversal, mutable subclass drawing, cache and shadow lifecycle.
#[path = "block_draw.rs"]
pub mod draw;
use super::{
    Layer, Lod,
    cache_layer::CacheLayer,
    draw::{DrawList, RegionSource},
    floor_renderer::{FloorRenderer, Viewport},
};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand, geom::{QuadTree, Rect}},
    },
    core::World,
    game::{Rules, Team, fog_control::FogControl},
    world::{Block, Building, Tile, TileRef, TILE_SIZE},
};

struct UpdateRenderState {
    tile: TileRef,
    floor: crate::ctype::ContentRef,
    data: f32,
}
pub struct BlockRenderer {
    building_cache: super::building_cache::BuildingCaches,
    shadows: std::rc::Rc<std::cell::RefCell<super::block_shadow::BlockShadows>>,
    update_floors: Vec<UpdateRenderState>,
    floor_tree: QuadTree<TileRef>,
    overlay_tree: QuadTree<TileRef>,
    block_tree: QuadTree<TileRef>,
    block_cached_tree: QuadTree<TileRef>,
    block_light_tree: QuadTree<TileRef>,
    tile_view: Vec<TileRef>,
    extra_cached_view: Vec<crate::world::BuildingRef>,
    consumer_view: Vec<crate::world::BuildingRef>,
    light_view: Vec<TileRef>,
    chunks_to_draw: Vec<(i32, i32)>,
    chunks_to_draw_set: std::collections::HashSet<(i32, i32)>,
    view_key: Option<(i32, i32, i32, i32, crate::TeamId)>,
    pub floor: FloorRenderer,
    pub lod: Lod,
    pub random: Rand,
    pub laser_opacity: f32,
    pub bridge_opacity: f32,
    /// Visible dynamic GPU-backed building draws in this pass's canonical order.
    pub logic_draw_requests: Vec<crate::EntityId>,
}
impl Default for BlockRenderer {
    fn default() -> Self {
        Self {
            building_cache: super::building_cache::BuildingCaches::new(),
            shadows: std::rc::Rc::new(std::cell::RefCell::new(super::block_shadow::BlockShadows::default())),
            update_floors: Vec::new(),
            floor_tree: QuadTree::new(Rect::new(0.0, 0.0, 1.0, 1.0)),
            overlay_tree: QuadTree::new(Rect::new(0.0, 0.0, 1.0, 1.0)),
            block_tree: QuadTree::new(Rect::new(0.0, 0.0, 1.0, 1.0)),
            block_cached_tree: QuadTree::new(Rect::new(0.0, 0.0, 1.0, 1.0)),
            block_light_tree: QuadTree::new(Rect::new(0.0, 0.0, 1.0, 1.0)),
            tile_view: Vec::new(),
            extra_cached_view: Vec::new(),
            consumer_view: Vec::new(),
            light_view: Vec::new(),
            chunks_to_draw: Vec::new(),
            chunks_to_draw_set: std::collections::HashSet::new(),
            view_key: None,
            floor: FloorRenderer::new(),
            lod: Lod::default(),
            random: Rand::new(0),
            laser_opacity: 0.5,
            bridge_opacity: 0.75,
            logic_draw_requests: Vec::new(),
        }
    }
}

impl BlockRenderer {
    pub const CRACK_REGIONS: i32 = 8;
    pub const MAX_CRACK_SIZE: i32 = 7;
    pub const CHUNK_SIZE: i32 = 30;
    pub const MAX_SPRITES_PER_CACHE_TILE: i32 = 6;
    pub const SHADOW_COLOR: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.71,
    };
    pub const BLEND_SHADOW_COLOR: Color = Color {
        r: 0.29,
        g: 0.29,
        b: 0.29,
        a: 1.0,
    };
    pub fn new() -> Self {
        Self::default()
    }

    /// Core updates and sorted draws share the same actual mask allocations.
    pub fn attach_block_mask_backend(&mut self, backend: std::rc::Rc<dyn super::block_shadow::BlockMaskBackend>) {
        self.shadows.borrow_mut().attach_backend(backend);
    }

    pub fn update_darkness(
        &mut self, world: &World, rules: &Rules,
        darkness: impl Fn(&World, i32, i32) -> f32,
    ) -> std::io::Result<()> {
        self.shadows.borrow_mut().update_darkness(world, rules, darkness)
    }

    pub fn reload(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &dyn RegionSource,
        rules: &Rules,
        player_team: crate::TeamId,
        darkness: impl Fn(&World, i32, i32) -> f32,
    ) -> std::io::Result<()> {
        self.floor.reload(world, &SourceRegions(regions), false);
        self.building_cache.reload(world.width(), world.height());
        self.shadows.borrow_mut().begin_reload(world.width(), world.height(), rules);
        self.update_floors.clear();
        let bounds = Rect::new(0.0, 0.0, world.unit_width(), world.unit_height());
        self.floor_tree = QuadTree::new(bounds);
        self.overlay_tree = QuadTree::new(bounds);
        self.block_tree = QuadTree::new(bounds);
        self.block_cached_tree = QuadTree::new(bounds);
        self.block_light_tree = QuadTree::new(bounds);
        self.tile_view.clear();
        self.extra_cached_view.clear();
        self.consumer_view.clear();
        self.light_view.clear();
        self.chunks_to_draw.clear();
        self.chunks_to_draw_set.clear();
        self.view_key = None;
        let reload_tiles: Vec<_> = world.tiles.iter().map(Tile::object_ref).collect();
        for reference in reload_tiles {
            let tile = world.resolve_tile(&reference);
            let center = tile.build.as_ref().is_none_or(|building| {
                world.resolve_building_ref(units, building, None).tile_ref() == &reference
            });
            self.record_index(world, &reference, darkness(world, tile.x as i32, tile.y as i32), center);
            for floor in [&tile.floor, &tile.overlay] {
                if world.environment.update_render(world, tile, floor) {
                    self.update_floors.push(UpdateRenderState {
                        tile: tile.object_ref(),
                        floor: floor.clone(),
                        data: 0.0,
                    });
                }
            }
            self.shadows.borrow_mut().reload_tile(world, units, rules, player_team, &reference);
        }
        self.shadows.borrow_mut().finish_reload_shadows()?;
        self.shadows.borrow_mut().update_darkness(world, rules, darkness)
    }
    pub(crate) fn index_floor(world: &World, tile: &TileRef, darkness: f32) -> bool {
        let tile = world.resolve_tile(tile);
        !world.resolve_block(&tile.block).obstructs_light
            && world.resolve_block(&tile.floor).emit_light
            && darkness < 3.0
    }

    pub(crate) fn index_overlay(world: &World, tile: &TileRef, darkness: f32) -> bool {
        let tile = world.resolve_tile(tile);
        !world.resolve_block(&tile.block).obstructs_light
            && world.resolve_block(&tile.overlay).emit_light
            && darkness < 3.0
    }

    pub(crate) fn floor_hitbox(world: &World, reference: TileRef) -> Rect {
        let tile = world.resolve_tile(&reference);
        let size = world.resolve_block(&tile.floor).light_clip_size;
        Rect::new(tile.worldx() - size / 2.0, tile.worldy() - size / 2.0, size, size)
    }

    pub(crate) fn overlay_hitbox(world: &World, reference: TileRef) -> Rect {
        let tile = world.resolve_tile(&reference);
        let size = world.resolve_block(&tile.overlay).light_clip_size;
        Rect::new(tile.worldx() - size / 2.0, tile.worldy() - size / 2.0, size, size)
    }

    /// The source tests the tile's current floor and hitbox, including when
    /// Tile.setFloor has already assigned a different original Floor object.
    pub fn remove_floor_index(&mut self, world: &World, tile: &TileRef, darkness: f32) {
        if Self::index_floor(world, tile, darkness) {
            self.floor_tree.remove(tile.clone(), &mut |tile| Self::floor_hitbox(world, tile));
        }
    }

    pub fn add_floor_index(&mut self, world: &World, tile: &TileRef, darkness: f32) {
        if Self::index_floor(world, tile, darkness) {
            self.floor_tree.insert(tile.clone(), &mut |tile| Self::floor_hitbox(world, tile));
        }
    }

    pub fn remove_overlay_index(&mut self, world: &World, tile: &TileRef, darkness: f32) {
        if Self::index_overlay(world, tile, darkness) {
            self.overlay_tree.remove(tile.clone(), &mut |tile| Self::overlay_hitbox(world, tile));
        }
    }

    pub fn add_overlay_index(&mut self, world: &World, tile: &TileRef, darkness: f32) {
        if Self::index_overlay(world, tile, darkness) {
            self.overlay_tree.insert(tile.clone(), &mut |tile| Self::overlay_hitbox(world, tile));
        }
    }

    pub fn invalidate_tile(&mut self, tile: &TileRef, camera: Viewport) {
        let avg_x = (camera.x / TILE_SIZE) as i32;
        let avg_y = (camera.y / TILE_SIZE) as i32;
        let range_x = (camera.width / TILE_SIZE / 2.0) as i32 + 3;
        let range_y = (camera.height / TILE_SIZE / 2.0) as i32 + 3;
        if (avg_x - tile.x()).abs() <= range_x && (avg_y - tile.y()).abs() <= range_y {
            self.view_key = None;
        }
    }

    pub(crate) fn index_block(world: &World, reference: &TileRef, center: bool) -> bool {
        let tile = world.resolve_tile(reference);
        let block = world.resolve_block(&tile.block);
        center && !block.is_air() && block.cache_layer == CacheLayer::NORMAL
    }

    pub(crate) fn index_block_cached(world: &World, reference: &TileRef, center: bool) -> bool {
        center && world.resolve_block(&world.resolve_tile(reference).block).draw_cached
    }

    pub(crate) fn block_hitbox(world: &World, reference: TileRef) -> Rect {
        let tile = world.resolve_tile(&reference);
        let block = world.resolve_block(&tile.block);
        Rect::new(tile.drawx(block) - block.clip_size / 2.0,
            tile.drawy(block) - block.clip_size / 2.0, block.clip_size, block.clip_size)
    }

    pub(crate) fn block_light_hitbox(world: &World, reference: TileRef) -> Rect {
        let tile = world.resolve_tile(&reference);
        let block = world.resolve_block(&tile.block);
        Rect::new(tile.drawx(block) - block.light_clip_size / 2.0,
            tile.drawy(block) - block.light_clip_size / 2.0,
            block.light_clip_size, block.light_clip_size)
    }

    pub(crate) fn record_index(
        &mut self, world: &World, tile: &TileRef, darkness: f32, center: bool,
    ) {
        if Self::index_block(world, tile, center) {
            self.block_tree.insert(tile.clone(), &mut |tile| Self::block_hitbox(world, tile));
            self.block_light_tree.insert(tile.clone(), &mut |tile| Self::block_light_hitbox(world, tile));
        }
        if Self::index_block_cached(world, tile, center) {
            self.block_cached_tree.insert(tile.clone(), &mut |tile| Self::block_hitbox(world, tile));
        }
        self.add_overlay_index(world, tile, darkness);
        self.add_floor_index(world, tile, darkness);
    }

    /// Source processBlocks: the retained view changes only when its camera,
    /// range or team key changes, or a synchronous renderer event invalidates it.
    pub fn process_blocks(
        &mut self, world: &World, units: &crate::entities::UnitWorld,
        view: Viewport, player_team: crate::TeamId,
    ) {
        use crate::world::blocks::distribution::runtime::LogisticsBlock;
        let key = ((view.x / TILE_SIZE) as i32, (view.y / TILE_SIZE) as i32,
            (view.width / TILE_SIZE / 2.0) as i32, (view.height / TILE_SIZE / 2.0) as i32, player_team);
        if self.view_key == Some(key) {
            return;
        }
        self.chunks_to_draw.clear();
        self.chunks_to_draw_set.clear();
        self.tile_view.clear();
        self.extra_cached_view.clear();
        self.consumer_view.clear();
        self.light_view.clear();
        let mut proc_links = std::collections::HashSet::new();
        let mut proc_lights = std::collections::HashSet::new();
        let mut bounds = Rect::new(view.x - view.width / 2.0, view.y - view.height / 2.0,
            view.width, view.height);
        bounds.grow(TILE_SIZE * 2.0);
        self.floor_tree.intersect_into(bounds, &mut |tile| Self::floor_hitbox(world, tile), &mut self.light_view);
        self.overlay_tree.intersect_into(bounds, &mut |tile| Self::overlay_hitbox(world, tile), &mut self.light_view);
        self.block_light_tree.intersect_each(bounds, &mut |tile| Self::block_light_hitbox(world, tile), &mut |reference| {
            let tile = world.resolve_tile(&reference);
            if world.resolve_block(&tile.block).emit_light && tile.build.as_ref().is_none_or(|building| {
                proc_lights.insert(world.resolve_building_ref(units, building, None).pos())
            }) {
                self.light_view.push(reference);
            }
        });
        self.block_tree.intersect_each(bounds, &mut |tile| Self::block_hitbox(world, tile), &mut |reference| {
            let tile = world.resolve_tile(&reference);
            let block = world.resolve_block(&tile.block);
            let building = tile.build.as_ref().map(|reference| world.resolve_building_ref(units, reference, None));
            if block.draw_cached {
                let chunk = (tile.x as i32 / Self::CHUNK_SIZE, tile.y as i32 / Self::CHUNK_SIZE);
                if self.chunks_to_draw_set.insert(chunk) {
                    self.chunks_to_draw.push(chunk);
                }
            }
            if let Some(building) = building {
                if block.has_consumers && building.team == player_team {
                    self.consumer_view.push(building.object_ref());
                }
            }
            if !block.draw_dynamic {
                if let Some(building) = building {
                    self.extra_cached_view.push(building.object_ref());
                }
                return;
            }
            if building.is_none_or(|building| proc_links.insert(building.id)) {
                self.tile_view.push(reference);
            }
            if let Some(building) = building {
                if building.power.as_ref().is_some_and(|power| !power.links.is_empty()) {
                    for other in crate::world::blocks::distribution::runtime::power_connections_of(world, building, None) {
                        let other = world.resolve_building_ref(units, &other, None);
                        let is_node = matches!(world.logistics.definition(&other.block).as_deref(),
                            Some(LogisticsBlock::PowerNode(_) | LogisticsBlock::LongPowerNode(_) | LogisticsBlock::PowerSource(_)));
                        if is_node && proc_links.insert(other.id) {
                            self.tile_view.push(other.tile_ref().clone());
                        }
                    }
                }
            }
        });
        self.building_cache.set_visible_chunks(&self.chunks_to_draw, player_team);
        self.view_key = Some(key);
    }

    /// The source concatenates floor, overlay and block-light query results;
    /// repeated tiles in the first two trees are intentionally retained.
    pub fn light_view(&self) -> &[TileRef] {
        &self.light_view
    }

    pub fn consumer_view(&self) -> &[crate::world::BuildingRef] {
        &self.consumer_view
    }

    pub(crate) fn cached_tiles_in_chunk(&self, world: &World, cx: i32, cy: i32) -> Vec<TileRef> {
        let size = Self::CHUNK_SIZE as f32 * TILE_SIZE;
        self.block_cached_tree.intersect(
            Rect::new(cx as f32 * size, cy as f32 * size, size, size),
            &mut |tile| Self::block_hitbox(world, tile),
        )
    }

    /// BlockRenderer's TilePreChangeEvent callback. The caller supplies the
    /// current Tile.isCenter result from the same original Building, including
    /// the event context's detached building/unit owners.
    pub fn before_tile_change(
        &mut self,
        world: &World,
        tile: &TileRef,
        darkness: f32,
        center: bool,
    ) {
        let block = world.resolve_block(&world.resolve_tile(tile).block);
        if block.draw_cached {
            self.recache_building(block.building_cache_layer, tile);
        }
        if Self::index_block(world, tile, center) {
            self.block_tree.remove(tile.clone(), &mut |tile| Self::block_hitbox(world, tile));
            self.block_light_tree.remove(tile.clone(), &mut |tile| Self::block_light_hitbox(world, tile));
        }
        if Self::index_block_cached(world, tile, center) {
            self.block_cached_tree.remove(tile.clone(), &mut |tile| Self::block_hitbox(world, tile));
        }
        self.remove_floor_index(world, tile, darkness);
        self.remove_overlay_index(world, tile, darkness);
    }

    /// The listener has just assigned the original Building.wasVisible from
    /// its actual inFogTo result. All subsequent event work stays in this slot.
    pub fn after_tile_change(
        &mut self,
        world: &World,
        tile: &TileRef,
        camera: Viewport,
        darkness: f32,
        visible: bool,
        center: bool,
    ) {
        let block = world.resolve_block(&world.resolve_tile(tile).block);
        if block.draw_cached {
            self.recache_building(block.building_cache_layer, tile);
        }
        if visible {
            self.update_shadow_tile(tile);
        }
        let avg_x = (camera.x / TILE_SIZE) as i32;
        let avg_y = (camera.y / TILE_SIZE) as i32;
        let range_x = (camera.width / TILE_SIZE / 2.0) as i32 + 2;
        let range_y = (camera.height / TILE_SIZE / 2.0) as i32 + 2;
        if (avg_x - tile.x()).abs() <= range_x && (avg_y - tile.y()).abs() <= range_y {
            self.view_key = None;
        }
        self.invalidate_tile(tile, camera);
        self.record_index(world, tile, darkness, center);
    }

    fn update_render(
        &mut self,
        world: &World,
        delta: f32,
        paused: bool,
        emit: &mut impl FnMut(&World, crate::world::blocks::environment::runtime::EnvironmentEffect),
    ) {
        if !paused {
            for state in &mut self.update_floors {
                let tile = world.resolve_tile(&state.tile);
                if let Some(effect) = world.environment.render_update(
                    world,
                    tile,
                    &state.floor,
                    &mut state.data,
                    delta,
                ) {
                    emit(world, effect);
                }
            }
        }
    }
    pub fn draw_world<R: draw::BlockGraphics>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        player_team: crate::TeamId,
        draw: &mut DrawList,
        delta: f32,
        paused: bool,
        rules: &Rules,
        game: &crate::game::GameState,
        draw_status: bool,
        editor: bool,
        animate_shields: bool,
        emit: &mut impl FnMut(&World, &crate::entities::UnitWorld, crate::world::blocks::environment::runtime::EnvironmentEffect),
        on_visible: &mut impl FnMut(&World, &mut R, &TileRef),
        payload_draw: &mut impl FnMut(&mut World, &mut crate::entities::UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
        draw_context: &draw::BuildingDrawContext<'_>,
    ) -> Result<(), String> {
        self.update_render(world, delta, paused, &mut |world, event| emit(world, units, event));
        self.floor
            .draw_floor(world, regions, view, draw, true, false);
        self.floor.draw_walls(view, draw);
        self.draw_blocks_visible(world, units, regions, view, player_team, draw, delta, paused, rules, game, draw_status, editor, animate_shields, on_visible, payload_draw, draw_context, |_, _| true)
    }
    pub fn draw_world_fog<R: draw::BlockGraphics>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        draw: &mut DrawList,
        fog: &FogControl,
        rules: &Rules,
        game: &crate::game::GameState,
        draw_status: bool,
        player_team: crate::TeamId,
        campaign: bool,
        delta: f32,
        paused: bool,
        editor: bool,
        animate_shields: bool,
        emit: &mut impl FnMut(&World, &crate::entities::UnitWorld, crate::world::blocks::environment::runtime::EnvironmentEffect),
        on_visible: &mut impl FnMut(&World, &mut R, &TileRef),
        payload_draw: &mut impl FnMut(&mut World, &mut crate::entities::UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
        draw_context: &draw::BuildingDrawContext<'_>,
    ) -> Result<(), String> {
        self.update_render(world, delta, paused, &mut |world, event| emit(world, units, event));
        self.floor
            .draw_floor(world, regions, view, draw, true, false);
        self.floor.draw_walls(view, draw);
        self.draw_blocks_visible(world, units, regions, view, player_team, draw, delta, paused, rules, game, draw_status, editor, animate_shields, on_visible, payload_draw, draw_context, |world, build| {
            !world
                .defense
                .in_fog_to(build, player_team)
                .unwrap_or_else(|| fog.building_in_fog(build, player_team, world, rules, campaign))
        })
    }
    pub fn draw_blocks<R: draw::BlockGraphics>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        player_team: crate::TeamId,
        draw: &mut DrawList,
        delta: f32,
        paused: bool,
        rules: &Rules,
        game: &crate::game::GameState,
        draw_status: bool,
        editor: bool,
        animate_shields: bool,
        on_visible: &mut impl FnMut(&World, &mut R, &TileRef),
        payload_draw: &mut impl FnMut(&mut World, &mut crate::entities::UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
        draw_context: &draw::BuildingDrawContext<'_>,
    ) -> Result<(), String> {
        self.draw_blocks_visible(world, units, regions, view, player_team, draw, delta, paused, rules, game, draw_status, editor, animate_shields, on_visible, payload_draw, draw_context, |_, _| true)
    }
    fn draw_blocks_visible<R: draw::BlockGraphics>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        player_team: crate::TeamId,
        draw: &mut DrawList,
        delta: f32,
        paused: bool,
        rules: &Rules,
        game: &crate::game::GameState,
        draw_status: bool,
        editor: bool,
        animate_shields: bool,
        on_visible: &mut impl FnMut(&World, &mut R, &TileRef),
        payload_draw: &mut impl FnMut(&mut World, &mut crate::entities::UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
        draw_context: &draw::BuildingDrawContext<'_>,
        visible: impl Fn(&World, &Building) -> bool,
    ) -> Result<(), String> {
        self.process_blocks(world, units, view, player_team);
        self.prepare_building_cache(
            world, units, regions, draw_context.fog, draw_context.campaign,
            player_team, draw_context, false, payload_draw,
        )?;
        for layer in 0..super::building_cache_layer::BuildingCacheLayer::AMOUNT {
            if !self.building_cache.draw_batches(layer).is_empty() {
                draw.z = super::building_cache_layer::BuildingCacheLayer::LAYERS[layer];
                draw.defer_world(super::draw::WorldDrawKind::BuildingCacheLayer { layer });
            }
        }
        draw.z = Layer::BLOCK - 1.0;
        draw.defer_world(super::draw::WorldDrawKind::BlockMask {
            kind: super::block_shadow::BlockMaskKind::Shadows,
            view: [view.x, view.y, view.width, view.height],
        });
        draw.z = Layer::DARKNESS;
        draw.defer_world(super::draw::WorldDrawKind::BlockMask {
            kind: super::block_shadow::BlockMaskKind::Darkness,
            view: [view.x, view.y, view.width, view.height],
        });
        self.logic_draw_requests.clear();
        for index in 0..self.tile_view.len() {
            let reference = self.tile_view[index].clone();
            // Tile and Building handles survive subtype calls; read the current
            // original Tile at the same point as Java's tileview iteration.
            let (block_id, build_ref, x, y, actually_visible) = {
                let tile = world.resolve_tile(&reference);
                let block = world.resolve_block(&tile.block);
                if block.is_air() {
                    continue;
                }
                let building = tile.build.as_ref().map(|building| world.resolve_building_ref(units, building, None));
                let actually_visible = building.is_none_or(|building| visible(world, building));
                if !actually_visible && !building.unwrap().was_visible {
                    continue;
                }
                (tile.block.clone(), tile.build.clone(), tile.drawx(block), tile.drawy(block), actually_visible)
            };
            draw.z = Layer::BLOCK;
            if let Some(building) = build_ref.as_ref() {
                Self::draw_building_pass(
                    world, units, building, regions, draw, &mut self.random, self.lod,
                    crate::world::blocks::distribution::payload_render::PayloadDrawPhase::Dynamic,
                    draw_context, payload_draw,
                )?;
            } else {
                Self::draw_default_tile(world, world.resolve_tile(&reference), regions, draw);
            }
            let tile = world.resolve_tile(&reference);
            let block = world.resolve_block(&block_id);
            if block.custom_shadow && !world.environment.draws_own_shadow(&block_id) {
                draw.z = Layer::BLOCK - 1.0;
                draw.color = Self::SHADOW_COLOR;
                let name = if block.variants == 0 {
                    format!("{}-shadow", block.name)
                } else {
                    format!("{}-shadow{}", block.name, variant(tile, block) + 1)
                };
                sprite(regions, draw, &name, x, y, 0.0);
                draw.reset();
            }
            if let Some(reference) = &build_ref {
                if actually_visible {
                    self.mark_visible(world, units, regions, reference, player_team, false, on_visible);
                }
                let building = world.resolve_building_ref(units, reference, None);
                let block = world.resolve_block(&building.block);
                if building.health < building.max_health
                    && world.defense.draws_cracks(building).unwrap_or(block.draw_cracks)
                    && !world.production.draws_own_cracks(&building.block)
                {
                    draw.z = Layer::BLOCK_CRACKS;
                    Self::draw_cracks(building, block, regions, draw);
                }
                if building.team != player_team && block.draw_team_overlay {
                    Self::draw_team(building, block, regions, draw);
                    draw.z = Layer::BLOCK;
                }
            }
            draw.reset();
            draw.z = Layer::BLOCK;
        }
        for index in 0..self.extra_cached_view.len() {
            let reference = self.extra_cached_view[index].clone();
            let building = world.resolve_building_ref(units, &reference, None);
            let actually_visible = visible(world, building);
            if actually_visible || building.was_visible {
                if actually_visible {
                    self.mark_visible(world, units, regions, &reference, player_team, true, on_visible);
                }
                let building = world.resolve_building_ref(units, &reference, None);
                let block = world.resolve_block(&building.block);
                if building.health < building.max_health {
                    draw.z = Layer::BLOCK_CRACKS;
                    Self::draw_cracks(building, block, regions, draw);
                }
            }
        }
        if draw_status && self.lod.l2 {
            for reference in &self.consumer_view {
                let building = world.resolve_building_ref(units, reference, None);
                if building.was_visible {
                    Self::draw_status(world, units, building, game, &self.lod, draw);
                }
            }
        }
        Ok(())
    }
    fn mark_visible<R: draw::BlockGraphics>(
        &mut self, world: &mut World, units: &mut crate::entities::UnitWorld,
        regions: &mut R, building: &crate::world::BuildingRef,
        player_team: crate::TeamId,
        recache_always: bool,
        on_visible: &mut impl FnMut(&World, &mut R, &TileRef),
    ) {
        let first_visible = {
            let building = world.resolve_building_ref_mut(units, building, None);
            building.visible_flags |= 1i64.wrapping_shl(player_team as u32);
            let first = !building.was_visible;
            if first {
                building.was_visible = true;
            }
            first
        };
        if first_visible {
            let receiver = world.resolve_building_ref(units, building, None);
            let block = world.resolve_block(&receiver.block);
            let tile = receiver.tile_ref().clone();
            let layer = block.building_cache_layer;
            let cached = block.draw_cached;
            self.update_shadow(world, receiver);
            on_visible(world, regions, &tile);
            if cached || recache_always {
                self.recache_building(layer, &tile);
            }
        }
    }

    fn draw_status(
        world: &World, units: &crate::entities::UnitWorld, building: &Building,
        game: &crate::game::GameState, lod: &Lod, draw: &mut DrawList,
    ) {
        let block = world.resolve_block(&building.block);
        if !block.enable_draw_status || block.consumers.is_empty() {
            return;
        }
        let multiplier = if block.size > 1 { 1.0 } else { 0.64 };
        let x = building.x + block.size as f32 * TILE_SIZE / 2.0 - TILE_SIZE * multiplier / 2.0;
        let y = building.y - block.size as f32 * TILE_SIZE / 2.0 + TILE_SIZE * multiplier / 2.0;
        draw.z = Layer::POWER + 1.0;
        draw.color = super::Pal::GRAY;
        draw.color.a = lod.alpha2;
        Self::status_square(draw, x, y, 2.5 * multiplier);
        let status = if let Some(definition) = world.payloads.definitions.get(&building.block.object_id()) {
            let definition = definition.borrow();
            match (&*definition, crate::world::blocks::payloads::update::payload_state(world, units, &building.reference, None)) {
                (crate::world::blocks::payloads::PayloadDefinition::Units(config), crate::world::blocks::payloads::PayloadState::Units(state)) => {
                    config.status(state, world, building, units, game)
                }
                _ => crate::ai::types::building_status(world, units, building, game),
            }
        } else {
            crate::ai::types::building_status(world, units, building, game)
        };
        draw.color = status.color();
        draw.color.a = lod.alpha2;
        Self::status_square(draw, x, y, 1.5 * multiplier);
        draw.color = Color::WHITE;
    }

    fn status_square(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
        let cos = Mathf::cos_deg(45.0);
        let sin = Mathf::sin_deg(45.0);
        draw.quad([
            [x + (-radius * cos + radius * sin), y + (-radius * sin - radius * cos)],
            [x + (radius * cos + radius * sin), y + (radius * sin - radius * cos)],
            [x + (radius * cos - radius * sin), y + (radius * sin + radius * cos)],
            [x + (-radius * cos - radius * sin), y + (-radius * sin + radius * cos)],
        ]);
    }

    /// Source Block.getGeneratedIcons dispatch, preserving subclass layer order.
    pub fn generated_icons(
        world: &World,
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Vec<super::draw::TextureRegion> {
        let block = world.resolve_block(reference);
        if let Some(icons) = world.defense.generated_icons(block, regions) {
            return icons;
        }
        if let Some(config) = world.defense.turrets.point_blocks.get(&reference.object_id()) {
            return config.borrow().icons(block, regions);
        }
        if let Some(config) = world.defense.turrets.tractor_blocks.get(&reference.object_id()) {
            return config.borrow().icons(block, regions);
        }
        if let Some(config) = world.defense.turrets.blocks.get(&reference.object_id()) {
            return config.borrow().drawer.final_icons(block, regions);
        }
        if let Some(icons) = world.production.generated_icons(block, regions) {
            return icons;
        }
        if let Some(icons) = world.payloads.generated_icons(block, regions) {
            return icons;
        }
        if let Some(icons) =
            crate::world::blocks::distribution::runtime::LogisticsRuntime::generated_icons(
                world, reference, regions,
            )
        {
            return icons;
        }
        if let Some(icons) = crate::world::blocks::environment::EnvironmentRuntime::generated_icons(
            world, reference, regions,
        ) {
            return icons;
        }
        let name = if block.variants > 0 {
            format!("{}1", block.name)
        } else {
            block.name.clone()
        };
        let mut result = vec![regions.region(&name)];
        let team = format!("{}-team", block.name);
        if block.minfo.origin.is_none() && regions.has_region(&team)
        {
            let sharded = format!("{}-team-sharded", block.name);
            result.push(regions.region(if regions.has_region(&sharded) {
                &sharded
            } else {
                &team
            }));
        }
        result
    }
    /// Source getRegionsToOutline uses the same canonical drawer as icons(),
    /// including content whose combat subclass is not registered yet.
    pub fn outline_regions(
        world: &World,
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Vec<super::draw::TextureRegion> {
        let block = world.resolve_block(reference);
        let mut outlines = world.production.outline_regions(block, regions);
        if let Some(regions) = world.defense.outline_regions(block, regions) {
            outlines.extend(regions);
        }
        if let Some(config) = world.defense.turrets.blocks.get(&reference.object_id()) {
            outlines.extend(config.borrow().drawer.outline_regions(block, regions));

        }
        outlines
    }
    pub fn draw_default_tile(
        world: &World,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if world
            .environment
            .draw(world, tile, &tile.block, regions, draw)
        {
            return;
        }
        let block = world.resolve_block(&tile.block);
        if let Some(wall) = world.static_wall(&tile.block) {
            Self::draw_static_wall(world, block, &wall, tile, regions, draw);
            return;
        }
        let name = if block.variants == 0 {
            block.name.clone()
        } else {
            format!("{}{}", block.name, variant(tile, block) + 1)
        };
        if let Some(id) = tile.build_id() {
            let building = &world.buildings[&id];
            let block = world.resolve_block(&building.block);
            if let Some(name) = world.defense.wall_region(world, building) {
                let rotation = if block.rotate && block.rotate_draw {
                    building.rotation as f32 * 90.0
                } else {
                    0.0
                };
                sprite(regions, draw, &name, building.x, building.y, rotation);
                Self::draw_team_top(building, block, regions, draw);
            } else {
                Self::draw_building_default(building, block, regions, draw);
            }
        } else {
            sprite(
                regions,
                draw,
                &name,
                tile.drawx(block),
                tile.drawy(block),
                0.0,
            );
        }
    }
    pub fn draw_static_wall(
        world: &World,
        block: &Block,
        wall: &crate::world::blocks::environment::StaticWall,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if wall.autotile {
            let mut bits = 0;
            for (i, [dx, dy]) in [
                [1, 0],
                [1, 1],
                [0, 1],
                [-1, 1],
                [-1, 0],
                [-1, -1],
                [0, -1],
                [1, -1],
            ]
            .into_iter()
            .enumerate()
            {
                let other = world.tile(tile.x as i32 + dx, tile.y as i32 + dy);
                let same = world
                    .environment
                    .check_wall_autotile_same(&block.reference(), tile, other)
                    .unwrap_or_else(|| other.is_some_and(|other| other.block.object_id() == block.object_id()));
                if same {
                    bits |= 1 << i;
                }
            }
            let bit = crate::world::blocks::tile_bitmask::TileBitmask::VALUES[bits];
            let name = if bit == 13 && wall.autotile_mid_variants > 1 {
                let index = wall.variant(tile.x as i32, tile.y as i32, wall.autotile_mid_variants);
                if index == 0 {
                    format!("{}-13", block.name)
                } else {
                    format!("{}-mid-{}", block.name, index + 1)
                }
            } else {
                format!("{}-{bit}", block.name)
            };
            sprite(regions, draw, &name, tile.worldx(), tile.worldy(), 0.0);
        } else {
            let rx = tile.x as i32 / 2 * 2;
            let ry = tile.y as i32 / 2 * 2;
            let large = format!("{}-large", block.name);
            let equal = wall.large_region_matches(&block.reference(), rx, ry, world.width(), world.height(), |x, y| {
                world.raw_tile(x, y).block.clone()
            });
            if regions.has_region(&large)
                && equal
                && Mathf::random_seed((((rx as i16 as i32) << 16) | (ry as u16 as i32)) as i64)
                    < 0.5
            {
                let region = regions.region(&large);
                let size = (region.width as i32 / 2) as f32;
                if size > 0.0 && region.width / size >= 2.0 && region.height / size >= 2.0 {
                    let base_name = if block.variants > 0 {
                        format!("{}1", block.name)
                    } else {
                        block.name.clone()
                    };
                    let scale = regions.region(&base_name).scale;
                    draw.sprite_slice(
                        large,
                        [
                            (tile.x % 2) as f32 * size,
                            (1 - tile.y % 2) as f32 * size,
                            size,
                            size,
                        ],
                        [tile.worldx(), tile.worldy()],
                        [size * scale, size * scale],
                        0.0,
                    );
                } else {
                    Self::draw_static_variant(block, tile, regions, draw);
                }
            } else {
                Self::draw_static_variant(block, tile, regions, draw);
            }
        }
        if !world.resolve_block(&tile.overlay).is_air() && world.floor(&tile.overlay).unwrap().wall_ore {
            FloorRenderer::draw_base(world, world.resolve_block(&tile.overlay), &world.floor(&tile.overlay).unwrap(), tile, regions, draw);
        }
    }
    fn draw_static_variant(
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let name = if block.variants > 0 {
            format!("{}{}", block.name, variant(tile, block) + 1)
        } else {
            block.name.clone()
        };
        sprite(regions, draw, &name, tile.worldx(), tile.worldy(), 0.0);
    }
    /// BuildingComp.draw, also used by real subclass super.draw calls.
    pub fn draw_building_default(
        building: &Building,
        block: &Block,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        let name = if block.variants == 0 {
            block.name.clone()
        } else {
            format!(
                "{}{}",
                block.name,
                Mathf::random_seed_int(building.tile as i64, 0, (block.variants - 1).max(0)) + 1
            )
        };
        let rotation = if block.rotate && block.rotate_draw {
            building.rotation as f32 * 90.0
        } else {
            0.0
        };
        sprite(regions, draw, &name, building.x, building.y, rotation);
        Self::draw_team_top(building, block, regions, draw);
    }
    pub fn draw_team_top(
        building: &Building,
        block: &Block,
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        let basic = format!("{}-team", block.name);
        if regions.has_region(&basic) {
            let team = Team::get(building.team as i32);
            let tinted = format!("{}-team-{}", block.name, team.name);
            let name = if team.has_palette && regions.has_region(&tinted) {
                tinted
            } else {
                draw.color = team.color;
                basic
            };
            sprite(regions, draw, &name, building.x, building.y, 0.0);
            draw.color = Color::WHITE;
        }
    }
    pub fn draw_team(
        building: &Building,
        block: &Block,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        draw.color = Team::get(building.team as i32).color;
        sprite(
            regions,
            draw,
            "block-border",
            building.x - block.size as f32 * 8.0 / 2.0 + 4.0,
            building.y - block.size as f32 * 8.0 / 2.0 + 4.0,
            0.0,
        );
        draw.reset();
    }
    pub fn draw_cracks(
        building: &Building,
        block: &Block,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        if !block.draw_cracks
            || building.health >= building.max_health
            || block.size > Self::MAX_CRACK_SIZE
        {
            return;
        }
        let health = building.health / building.max_health;
        let crack = ((1.0 - health) * 8.0) as i32;
        let crack = crack.clamp(0, 7);
        draw.color = Color {
            r: 0.2,
            g: 0.2,
            b: 0.2,
            a: 0.1 + (1.0 - health) * 0.6,
        };
        sprite(
            regions,
            draw,
            &format!("cracks-{}-{crack}", block.size),
            building.x,
            building.y,
            (building.tile % 4) as f32 * 90.0,
        );
        draw.reset();
    }
}
fn variant(tile: &Tile, block: &Block) -> i32 {
    Mathf::random_seed_int(tile.pos() as i64, 0, (block.variants - 1).max(0))
}
fn sprite(
    regions: &(impl RegionSource + ?Sized),
    draw: &mut DrawList,
    name: &str,
    x: f32,
    y: f32,
    rotation: f32,
) {
    let r = regions.region(name);
    draw.sprite(name, x, y, r.width * r.scale, r.height * r.scale, rotation);
}

struct SourceRegions<'a>(&'a dyn RegionSource);
impl RegionSource for SourceRegions<'_> {
    fn region(&self, name: &str) -> super::draw::TextureRegion { self.0.region(name) }
    fn has_region(&self, name: &str) -> bool { self.0.has_region(name) }
    fn is_found(&self, region: &super::draw::TextureRegion) -> bool { self.0.is_found(region) }
}
