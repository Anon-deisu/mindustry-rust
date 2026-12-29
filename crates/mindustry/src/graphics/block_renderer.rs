// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/world/Tile.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/environment/StaticWall.java
// Source: core/src/mindustry/world/blocks/power/LightBlock.java
//! World terrain, building visibility and block draw dispatch.
mod index;
mod passes;

use super::{
    Drawf, Layer, Lod, Pal,
    cache_layer::CacheLayer,
    draw::{DrawList, RegionSource},
    floor_renderer::{FloorRenderer, Viewport},
    light_renderer::{LightRenderer, Lighting},
    minimap_renderer::{MinimapRenderer, MinimapWorld},
};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand, geom::Rect},
    },
    core::{World, WorldEvent},
    entities::CombatWorld,
    game::{GameState, Rules, Team, fog_control::FogControl},
    world::{Block, Building, TILE_SIZE, Tile},
};
use std::collections::BTreeSet;

/// Initial contents of BlockRenderer.dark. A limited map starts black, with
/// just Fill.crect(limitX, limitY, limitWidth, limitHeight) cleared to white.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DarknessBase {
    White,
    Limited([i32; 4]),
}

/// Work for the persistent, tile-resolution darkness framebuffer. A frame
/// without a clear only overwrites changed texels, including newly white ones.
pub struct DarknessFrame {
    pub size: [i32; 2],
    pub clear: Option<DarknessBase>,
    /// Tile-center x/y and Draw.colorl brightness.
    pub points: Vec<[f32; 3]>,
    /// Arc Draw.fbo texture region in (u, v2, u2, v) order.
    pub uv: [f32; 4],
}

impl DarknessFrame {
    /// Both masks use Draw.fbo's half-tile offset and inverted frame-buffer V.
    fn new(
        world: &World,
        view: Viewport,
        clear: Option<DarknessBase>,
        points: Vec<[f32; 3]>,
    ) -> Self {
        let x = view.x + TILE_SIZE / 2.0;
        let y = view.y + TILE_SIZE / 2.0;
        Self {
            size: [world.width(), world.height()],
            clear,
            points,
            uv: [
                (x - view.width / 2.0) / world.unit_width(),
                (y + view.height / 2.0) / world.unit_height(),
                (x + view.width / 2.0) / world.unit_width(),
                (y - view.height / 2.0) / world.unit_height(),
            ],
        }
    }
}

struct UpdateRenderState {
    tile: crate::TilePosition,
    floor: crate::ctype::ContentRef,
    data: f32,
}
pub struct BlockRenderer {
    update_floors: Vec<UpdateRenderState>,
    broken_fade: f32,
    static_tiles: Vec<bool>,
    darkness_base: Option<(DarknessBase, bool)>,
    reload_shadows: bool,
    shadow_events: Vec<(i32, i32)>,
    discovered_tiles: Vec<crate::TilePosition>,
    dark_events: BTreeSet<(i32, i32)>,
    index: Option<index::BlockIndex>,
    restore_visibility: bool,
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
            update_floors: Vec::new(),
            broken_fade: 0.0,
            static_tiles: Vec::new(),
            darkness_base: None,
            reload_shadows: true,
            shadow_events: Vec::new(),
            discovered_tiles: Vec::new(),
            dark_events: BTreeSet::new(),
            index: None,
            restore_visibility: false,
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
    pub fn reload(&mut self, world: &mut World, rules: &Rules, regions: &impl RegionSource) {
        self.floor.reload(world, regions, false);
        self.update_darkness();
        self.reload_shadows = true;
        self.shadow_events.clear();
        self.discovered_tiles.clear();
        // The fresh tile indices already represent all changes during loading.
        world.events.clear();
        self.restore_visibility = true;
        self.index = Some(index::BlockIndex::new(world, rules));
        self.static_tiles.clear();
        self.update_floors.clear();
        for tile in &world.tiles {
            self.static_tiles
                .push(world.resolve_block(&tile.block).is_static());
            for floor in [&tile.floor, &tile.overlay] {
                if world.environment.update_render(world, tile, floor) {
                    self.update_floors.push(UpdateRenderState {
                        tile: tile.pos(),
                        floor: floor.clone(),
                        data: 0.0,
                    });
                }
            }
        }
    }
    /// Renderer.updateAllDarkness and WorldLoadEvent invalidate the entire
    /// mask. Build it on the next draw, once checkChanges has updated tile.data.
    pub fn update_darkness(&mut self) {
        self.dark_events.clear();
        self.darkness_base = None;
    }

    pub fn draw_darkness(
        &mut self,
        context: &MinimapWorld<'_>,
        view: Viewport,
        minimap: &mut MinimapRenderer,
    ) -> DarknessFrame {
        let world = context.world;
        let rules = context.rules;
        for position in self.discovered_tiles.drain(..) {
            minimap.update_tile(world, world.tile_at(position).unwrap(), true);
        }
        let base = if rules.limit_map_area {
            DarknessBase::Limited([
                rules.limit_x,
                rules.limit_y,
                rules.limit_width,
                rules.limit_height,
            ])
        } else {
            DarknessBase::White
        };
        let next = (base, rules.border_darkness);
        let mut points = Vec::new();
        let mut paint = |x: i32, y: i32, darkness: f32| {
            let brightness = if darkness <= 0.0 {
                1.0
            } else {
                1.0 - ((darkness + 0.5) / 4.0).min(1.0)
            };
            points.push([x as f32 + 0.5, y as f32 + 0.5, brightness]);
        };
        let clear = (self.darkness_base != Some(next)).then_some(base);
        if clear.is_some() {
            // Trigger.newGame can remove an existing map limit without calling
            // SetMapArea. Its normal updateAllDarkness path already refreshed
            // the minimap and invalidated darkness_base.
            if self.darkness_base.is_some() {
                minimap.update_all(context);
            }
            for tile in &world.tiles {
                let (x, y) = (i32::from(tile.x), i32::from(tile.y));
                if let DarknessBase::Limited([lx, ly, w, h]) = base {
                    // Rect.contains uses inclusive edges with width/height - 1.
                    if x < lx || y < ly || x >= lx + w || y >= ly + h {
                        continue;
                    }
                }
                let darkness = (context.darkness)(x, y);
                if darkness > 0.0 {
                    paint(x, y, darkness);
                }
            }
            self.darkness_base = Some(next);
        }
        for &(x, y) in &self.dark_events {
            minimap.update_pixel(world.raw_tile(x, y));
            if clear.is_none() {
                paint(x, y, (context.darkness)(x, y));
            }
        }
        self.dark_events.clear();

        DarknessFrame::new(world, view, clear, points)
    }

    /// Context loss invalidates only the GPU masks. Do not rebuild the
    /// visibility index, clear world events or restart floor animations.
    pub fn invalidate_masks(&mut self) {
        self.darkness_base = None;
        self.reload_shadows = true;
    }

    pub fn update_shadow(&mut self, building: &Building, block: &Block) {
        let x = building.tile_x() + block.size_offset;
        let y = building.tile_y() + block.size_offset;
        for dx in 0..block.size {
            for dy in 0..block.size {
                self.shadow_events.push((x + dx, y + dy));
            }
        }
    }

    /// A building hidden by fog keeps its previous shadow until discovery.
    /// Terrain and newly visible tiles repaint the same persistent mask.
    pub fn draw_shadows(&mut self, world: &World, rules: &Rules, view: Viewport) -> DarknessFrame {
        let mut points = Vec::new();
        let clear = std::mem::take(&mut self.reload_shadows).then_some(DarknessBase::White);
        let mut paint = |tile: &Tile| {
            let shadow = world.resolve_block(&tile.block).has_shadow
                && tile.build_id().is_none_or(|id| {
                    (clear.is_none() && !rules.fog) || world.buildings[&id].was_visible
                });
            if shadow || clear.is_none() {
                points.push([
                    tile.x as f32 + 0.5,
                    tile.y as f32 + 0.5,
                    if shadow { Self::BLEND_SHADOW_COLOR.r } else { 1.0 },
                ]);
            }
        };
        if clear.is_some() {
            for tile in &world.tiles {
                paint(tile);
            }
        } else {
            for &(x, y) in &self.shadow_events {
                if let Some(tile) = world.tile(x, y) {
                    paint(tile);
                }
            }
        }
        self.shadow_events.clear();
        DarknessFrame::new(world, view, clear, points)
    }

    /// Tile.recache and BlockRenderer.checkChanges run before the floor draw.
    /// TileChanged contains the position, not the block that was just removed.
    fn check_changes(
        &mut self,
        world: &mut World,
        viewer: crate::TeamId,
        rules: &Rules,
        visible: &impl Fn(&World, &Building) -> bool,
    ) {
        if self.restore_visibility {
            let mask = 1i64.wrapping_shl(u32::from(viewer));
            for building in world.buildings.values_mut() {
                if building.team == viewer || !rules.fog || building.visible_flags & mask != 0 {
                    building.was_visible = true;
                }
            }
            self.restore_visibility = false;
        }

        for event in &world.events {
            let pos = match event {
                WorldEvent::FloorChanged { tile, .. }
                | WorldEvent::OverlayChanged { tile, .. }
                | WorldEvent::TileChanged(tile) => *tile,
                _ => continue,
            };
            let tile = world.tile_at(pos).unwrap();
            let (x, y) = (i32::from(tile.x), i32::from(tile.y));
            if let Some(index) = &mut self.index {
                index.change(world, tile, rules, event);
            }
            let radius = match event {
                WorldEvent::TileChanged(_) => {
                    let index = tile.array(world.width());
                    let was_static = self.static_tiles[index];
                    let is_static = world.resolve_block(&tile.block).is_static();
                    self.static_tiles[index] = is_static;
                    let visible = if let Some(id) = tile.build_id() {
                        let now_visible = visible(world, &world.buildings[&id]);
                        world.buildings.get_mut(&id).unwrap().was_visible = now_visible;
                        now_visible
                    } else {
                        true
                    };
                    if visible {
                        self.shadow_events.push((x, y));
                    }
                    if !was_static && !is_static {
                        continue;
                    }
                    world.environment.block_changed_render(world, x, y, false);
                    4
                }
                WorldEvent::FloorChanged { .. } => {
                    world.environment.floor_changed_render(world, x, y, false);
                    1
                }
                _ => 1,
            };
            for cx in (x - radius).max(0)..=(x + radius).min(world.width() - 1) {
                for cy in (y - radius).max(0)..=(y + radius).min(world.height() - 1) {
                    self.floor.recache_tile(cx, cy);
                    if matches!(event, WorldEvent::TileChanged(_)) {
                        self.dark_events.insert((cx, cy));
                    }
                }
            }
        }
        world.events.clear();
        for &(x, y) in &self.dark_events {
            let tile = world.raw_tile(x, y);
            if world.resolve_block(&tile.block).fills_tile {
                let darkness = world.wall_darkness_with_rules(tile, rules);
                world.tiles.getn_mut(x, y).data = darkness;
            }
        }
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
                let tile = world.tile_at(state.tile).unwrap();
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
    /// BlockRenderer.drawDestroyed reads the actual team plan queue, not the
    /// builder's current construction queue. The pulse continues while paused.
    pub fn draw_destroyed(
        &mut self,
        world: &World,
        game: &GameState,
        player_team: crate::TeamId,
        view: Viewport,
        time: &crate::arc::util::Time,
        active: bool,
        draw: &mut DrawList,
    ) {
        self.broken_fade = Mathf::lerp_delta(
            self.broken_fade,
            if active { 1.0 } else { 0.0 },
            0.1,
            time.delta,
        );
        if self.broken_fade <= 0.001 {
            return;
        }
        let Some(team) = game.teams.get(player_team) else {
            return;
        };
        let mut bounds = view.bounds();
        bounds.grow(TILE_SIZE * 2.0);
        let mut area = Rect::default();
        // Renderer.draw leaves the batch at Layer.space before drawBlocks.
        draw.z = Layer::SPACE;
        draw.color = Color::WHITE;
        draw.color.a = 0.33 * self.broken_fade;
        draw.mix = Color::WHITE;
        draw.mix.a = 0.2 + Mathf::absin(time.global_time, 6.0, 0.2);
        for reference in team.plans.borrow().iter() {
            let plan = reference.borrow();
            let block = world.resolve_block(&plan.block);
            let x = f32::from(plan.x) * TILE_SIZE + block.offset;
            let y = f32::from(plan.y) * TILE_SIZE + block.offset;
            area.set_centered_square(x, y, block.size as f32 * TILE_SIZE);
            if !bounds.overlaps(area) {
                continue;
            }
            let rotation = if block.rotate {
                f32::from(plan.rotation) * 90.0 + block.visual_rotation_offset
            } else {
                0.0
            };
            crate::world::draw::sprite(draw, block.full_icon.as_ref().unwrap(), x, y, rotation);
        }
        draw.reset();
    }

    pub fn draw_world<R: RegionSource>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        draw: &mut DrawList,
        delta: f32,
        paused: bool,
        rules: &Rules,
        editor: bool,
        animate_shields: bool,
        bundle: &crate::ui::Bundle,
        ui_scale: f32,
        emit: &mut impl FnMut(
            &World,
            &crate::entities::UnitWorld,
            crate::world::blocks::environment::runtime::EnvironmentEffect,
        ),
        payload_draw: &mut impl FnMut(
            &mut World,
            &mut crate::entities::UnitWorld,
            &mut R,
            &mut Rand,
            &mut DrawList,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        self.check_changes(world, rules.default_team, rules, &|_, _| true);
        self.update_render(world, delta, paused, &mut |world, event| {
            emit(world, units, event)
        });
        self.floor
            .draw_floor(world, regions, view, draw, true, false);
        self.floor.draw_walls(view, draw);
        self.draw_blocks_visible(
            world,
            units,
            regions,
            view,
            draw,
            delta,
            paused,
            rules,
            editor,
            animate_shields,
            bundle,
            ui_scale,
            payload_draw,
            rules.default_team,
            None,
            |_, _| true,
        )
    }
    pub fn draw_world_fog<R: RegionSource>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        draw: &mut DrawList,
        fog: &FogControl,
        game: &GameState,
        combat: &CombatWorld,
        player_team: crate::TeamId,
        delta: f32,
        draw_status: bool,
        animate_shields: bool,
        bundle: &crate::ui::Bundle,
        ui_scale: f32,
        emit: &mut impl FnMut(
            &World,
            &crate::entities::UnitWorld,
            crate::world::blocks::environment::runtime::EnvironmentEffect,
        ),
        payload_draw: &mut impl FnMut(
            &mut World,
            &mut crate::entities::UnitWorld,
            &mut R,
            &mut Rand,
            &mut DrawList,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        let rules = &game.rules;
        let campaign = game.is_campaign();
        let paused = game.is_paused();
        let visible = |world: &World, build: &Building| {
            !fog.building_in_fog(build, player_team, world, rules, campaign)
        };
        self.check_changes(world, player_team, rules, &visible);
        self.update_render(world, delta, paused, &mut |world, event| {
            emit(world, units, event)
        });
        self.floor
            .draw_floor(world, regions, view, draw, true, false);
        self.floor.draw_walls(view, draw);
        self.draw_blocks_visible(
            world,
            units,
            regions,
            view,
            draw,
            delta,
            paused,
            rules,
            game.is_editor(),
            animate_shields,
            bundle,
            ui_scale,
            payload_draw,
            player_team,
            draw_status.then_some((game, combat)),
            visible,
        )
    }
    pub fn draw_blocks<R: RegionSource>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        draw: &mut DrawList,
        delta: f32,
        paused: bool,
        rules: &Rules,
        editor: bool,
        animate_shields: bool,
        bundle: &crate::ui::Bundle,
        ui_scale: f32,
        payload_draw: &mut impl FnMut(
            &mut World,
            &mut crate::entities::UnitWorld,
            &mut R,
            &mut Rand,
            &mut DrawList,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        self.draw_blocks_visible(
            world,
            units,
            regions,
            view,
            draw,
            delta,
            paused,
            rules,
            editor,
            animate_shields,
            bundle,
            ui_scale,
            payload_draw,
            rules.default_team,
            None,
            |_, _| true,
        )
    }
    fn draw_blocks_visible<R: RegionSource>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        draw: &mut DrawList,
        delta: f32,
        paused: bool,
        rules: &Rules,
        editor: bool,
        animate_shields: bool,
        bundle: &crate::ui::Bundle,
        ui_scale: f32,
        payload_draw: &mut impl FnMut(
            &mut World,
            &mut crate::entities::UnitWorld,
            &mut R,
            &mut Rand,
            &mut DrawList,
        ) -> Result<(), String>,
        player_team: crate::TeamId,
        status: Option<(&GameState, &CombatWorld)>,
        visible: impl Fn(&World, &Building) -> bool,
    ) -> Result<(), String> {
        use crate::world::blocks::{
            defense::runtime::DefenseState,
            distribution::{payload_render::PayloadDrawPhase, runtime::LogisticsRuntime},
        };
        self.logic_draw_requests.clear();
        self.process_blocks(world, rules, view, player_team);
        let status = status.filter(|_| self.lod.l2);
        let cached_at = draw.commands.len();
        for i in 0..self.index.as_ref().unwrap().tiles.len() {
            let tile_index = self.index.as_ref().unwrap().tiles[i];
            // Retain only addresses/coordinates across a mutable subclass draw;
            // the Building and runtime state remain their canonical objects.
            let (block_id, build_id, x, y, now_visible) = {
                let tile = world.tiles.geti(tile_index);
                let block = world.resolve_block(&tile.block);
                if block.is_air() {
                    continue;
                }
                let (x, y) = (tile.drawx(block), tile.drawy(block));
                if let Some(id) = tile.build_id() {
                    let building = &world.buildings[&id];
                    let now_visible = visible(world, building);
                    if !now_visible && !building.was_visible {
                        continue;
                    }
                    (building.block.clone(), Some(id), x, y, now_visible)
                } else {
                    (tile.block.clone(), None, x, y, true)
                }
            };
            draw.z = Layer::BLOCK;
            let mut payload_result = Ok(());
            let handled =
                build_id.is_some_and(|id| {
                    // These classes draw their base exclusively in drawCached;
                    // draw_visible_overlay below owns the dynamic animation.
                    if matches!(
                        world.defense.states.get(&id),
                        Some(
                            DefenseState::Wall { .. }
                                | DefenseState::ShieldWall { .. }
                                | DefenseState::Mend { .. }
                        )
                    ) {
                        return true;
                    }
                    if let Some(state) = world.construction.states.get(&id) {
                        let icons = Self::generated_icons(world, &state.current, regions);
                        return world.construction.draw(
                            world,
                            &world.buildings[&id],
                            regions,
                            &icons,
                            draw,
                        );
                    }
                    if world.cargo.definitions.contains_key(&block_id.object_id()) {
                        let building = &world.buildings[&id];
                        let state = world.cargo.state_ref(&building.object_ref());
                        crate::world::blocks::units::cargo_render::draw(
                            world, building, &state, units, regions, draw,
                        );
                        return true;
                    }
                    if world
                        .payloads
                        .definitions
                        .contains_key(&block_id.object_id())
                    {
                        draw.defer_payload_holder(&world.buildings[&id].object_ref());
                        payload_result =
                            payload_draw(world, units, regions, &mut self.random, draw);
                        return true;
                    }
                    let gpu_base = world.processors.handles_building_draw(&block_id);
                    let display = matches!(
                        world
                            .processors
                            .definitions
                            .get(&block_id.object_id())
                            .map(|definition| definition.borrow())
                            .as_deref(),
                        Some(crate::world::blocks::logic::runtime::LogicDefinition::Display(_))
                    );
                    if gpu_base || display {
                        self.logic_draw_requests.push(id);
                        if gpu_base {
                            return true;
                        }
                    }
                    crate::world::blocks::defense::runtime::DefenseRuntime::draw_repair_turret(
                        world, units, id, regions, draw, &self.lod,
                    ) || LogisticsRuntime::draw_reactor(
                    world,
                    id,
                    delta,
                    paused,
                    regions,
                    draw,
                    &mut self.random,
                    &self.lod,
                ) || crate::world::blocks::defense::turrets::runtime::TurretRuntime::draw_building(
                    world,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &mut self.random,
                    self.lod,
                ) || crate::world::blocks::defense::runtime::DefenseRuntime::draw_building(
                    world, units, &world.buildings[&id], regions, draw, &mut self.random, self.lod,
                    rules, editor, animate_shields,
                ) || world.production.draw(
                    world,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &mut self.random,
                    &self.lod,
                ) || Self::draw_logistics(
                    world,
                    units,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &mut self.random,
                    &self.lod,
                    self.laser_opacity,
                    self.bridge_opacity,
                    PayloadDrawPhase::Dynamic,
                )
                });
            payload_result?;
            if !handled {
                Self::draw_default_tile(world, world.tiles.geti(tile_index), regions, draw);
            }
            if let Some(id) = build_id {
                crate::world::blocks::defense::runtime::DefenseRuntime::draw_visible_overlay(
                    world,
                    units,
                    id,
                    regions,
                    draw,
                    self.lod,
                    delta,
                    paused,
                    animate_shields,
                    bundle,
                    ui_scale,
                );
            }
            draw.reset();
            let tile = world.tiles.geti(tile_index);
            let block = world.blocks.resolve(&block_id);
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
            if let Some(id) = build_id {
                let reference = world.buildings[&id].object_ref();
                self.draw_building_overlays(
                    world, units, &reference, regions, draw, player_team, now_visible, true,
                );
            }
            draw.reset();
            draw.z = Layer::BLOCK;
        }
        for i in 0..self.index.as_ref().unwrap().extra.len() {
            let reference = self.index.as_ref().unwrap().extra[i].clone();
            let building = world.resolve_building_ref(units, &reference, None);
            let now_visible = visible(world, building);
            if now_visible || building.was_visible {
                self.draw_building_overlays(
                    world, units, &reference, regions, draw, player_team, now_visible, false,
                );
            }
        }
        let cached = self.draw_cached(
            world, units, regions, rules, editor, animate_shields, player_team, &visible,
        );
        draw.insert_submission(cached_at, cached);
        if let Some((game, combat)) = status {
            for reference in &self.index.as_ref().unwrap().consumers {
                let building = world.resolve_building_ref(units, reference, None);
                let block = world.resolve_block(&building.block);
                if building.was_visible && block.enable_draw_status && !block.consumers.is_empty() {
                    let status = crate::world::meta::block_status::building_status(
                        world, units, combat, building, game,
                    );
                    self.draw_status(building, block, status, draw);
                }
            }
            draw.z = Layer::BLOCK;
        }
        Ok(())
    }
    fn process_blocks(
        &mut self,
        world: &World,
        rules: &Rules,
        view: Viewport,
        team: crate::TeamId,
    ) {
        self.index
            .get_or_insert_with(|| index::BlockIndex::new(world, rules))
            .process(world, view, team);
    }
    /// BuildingComp.drawStatus: Fill.square uses a rotated white atlas region.
    fn draw_status(
        &self,
        building: &Building,
        block: &Block,
        status: crate::world::meta::BlockStatus,
        draw: &mut DrawList,
    ) {
        let scale = if block.size > 1 { 1.0 } else { 0.64 };
        let half = block.size as f32 * TILE_SIZE / 2.0;
        let inset = TILE_SIZE * scale / 2.0;
        let x = building.x + half - inset;
        let y = building.y - half + inset;
        draw.z = Layer::POWER + 1.0;
        for (radius, color) in [(2.5, Pal::GRAY), (1.5, status.color())] {
            let size = radius * scale * 2.0;
            draw.color = Color {
                a: self.lod.alpha2,
                ..color
            };
            draw.sprite("white", x, y, size, size, 45.0);
        }
        draw.color = Color::WHITE;
    }
    /// Lightview is built together with the camera's tileview. A floor or an
    /// overlay hit still runs the building light callback on that tile.
    pub fn draw_lights(
        &self,
        world: &mut World,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        delta: f32,
    ) {
        if !lighting.enabled() {
            return;
        }
        for &index in &self.index.as_ref().unwrap().lights {
            let build = world.tiles.geti(index).build_id();
            if let Some(id) = build {
                self.draw_building_light(world, id, regions, draw, lights, lighting, delta);
            }
            let tile = world.tiles.geti(index);
            let block = world.resolve_block(&tile.block);
            let mut emit = |source: &Block| {
                Drawf::light_circle(
                    draw,
                    tile.worldx(),
                    tile.worldy(),
                    source.light_radius,
                    source.light_color,
                    source.light_color.a,
                );
            };
            if build.is_none() && block.emit_light {
                emit(block);
            }
            if !block.obstructs_light {
                let floor = world.resolve_block(&tile.floor);
                let overlay = world.resolve_block(&tile.overlay);
                if !floor.obstructs_light && overlay.emit_light {
                    emit(overlay);
                }
                if world.floor(&tile.floor).unwrap().force_draw_light
                    || (!overlay.obstructs_light && floor.emit_light)
                {
                    emit(floor);
                }
            }
        }
    }

    fn draw_building_light(
        &self,
        world: &mut World,
        id: crate::EntityId,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        delta: f32,
    ) {
        use crate::world::blocks::{
            defense::runtime::DefenseState,
            distribution::runtime::LogisticsRuntime,
            logic::runtime::{LogicDefinition, LogicState},
        };
        if let Some(LogicState::Light(state)) = world.processors.states.get(&id) {
            let building = &world.buildings[&id];
            let config = world.processors.definitions[&building.block.object_id()].borrow();
            let LogicDefinition::Light(definition) = &*config else {
                unreachable!("LightBlock owns LightBuild");
            };
            state.draw_light(
                definition,
                building,
                world.resolve_block(&building.block),
                draw,
            );
            return;
        }
        if LogisticsRuntime::draw_reactor_light(
            world, id, delta, regions, draw, lights, lighting, &self.lod,
        ) || LogisticsRuntime::draw_campaign_light(world, &world.buildings[&id], draw)
        {
            return;
        }
        // Built-in projectors are anonymous classes. Their actual state
        // determines whether drawLight calls the base liquid pass.
        if !matches!(
            world.defense.states.get(&id),
            Some(DefenseState::Mend { .. } | DefenseState::Overdrive { .. })
        ) {
            let building = world.buildings.get_mut(&id).unwrap();
            let block = world.blocks.resolve(&building.block);
            building.draw_liquid_light(block, &world.liquids, delta, lights, lighting);
        }
        let building = &world.buildings[&id];
        if !world
            .defense
            .draw_light(world, building, regions, lights, lighting, self.lod)
        {
            world
                .production
                .draw_light(world, building, regions, lights, lighting, &self.lod);
        }
    }

    /// Source Block.getGeneratedIcons dispatch, preserving subclass layer order.
    pub fn generated_icons(
        world: &World,
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Vec<super::draw::TextureRegion> {
        world
            .resolve_block(reference)
            .declared_icons(regions)
            .unwrap_or_else(|| Self::icons(world, reference, regions))
    }

    /// Block.createIcons uses icons() directly, not the generatedIcons cache.
    pub fn icons(
        world: &World,
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Vec<super::draw::TextureRegion> {
        let block = world.resolve_block(reference);
        if let Some(icons) = world.defense.generated_icons(block, regions) {
            return icons;
        }
        if let Some(config) = world
            .defense
            .turrets
            .point_blocks
            .get(&reference.object_id())
        {
            return config.borrow().icons(block, regions);
        }
        if let Some(config) = world
            .defense
            .turrets
            .tractor_blocks
            .get(&reference.object_id())
        {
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
        if block.minfo.origin.is_none() && regions.has_region(&team) {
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
        use crate::world::blocks::{distribution::runtime::LogisticsBlock, payloads::PayloadDefinition};
        let block = world.resolve_block(reference);
        let mut outlines = world.production.outline_regions(block, regions);
        if let Some(LogisticsBlock::Battery(config)) = world.logistics.definition(reference).as_deref() {
            outlines.extend(config.drawer.as_ref().unwrap().outline_regions(block, regions));
        }
        if let Some(config) = world.payloads.definitions.get(&reference.object_id())
            && let PayloadDefinition::Extra(extra) = &*config.borrow()
        {
            outlines.extend(extra.regions_to_outline(block, regions));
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
                sprite(regions, draw, &name, building.x, building.y, 0.0);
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
                    .unwrap_or_else(|| {
                        other.is_some_and(|other| other.block.object_id() == block.object_id())
                    });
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
            let equal = wall.large_region_matches(
                &block.reference(),
                rx,
                ry,
                world.width(),
                world.height(),
                |x, y| world.raw_tile(x, y).block.clone(),
            );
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
        if !world.resolve_block(&tile.overlay).is_air()
            && world.floor(&tile.overlay).unwrap().wall_ore
        {
            FloorRenderer::draw_base(
                world,
                world.resolve_block(&tile.overlay),
                &world.floor(&tile.overlay).unwrap(),
                tile,
                regions,
                draw,
            );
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
        if block.switch.is_some() && building.enabled {
            sprite(
                regions,
                draw,
                &format!("{}-on", block.name),
                building.x,
                building.y,
                0.0,
            );
        }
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

#[cfg(test)]
mod status_tests {
    use super::*;
    use crate::{
        core::Logic,
        graphics::draw::{Primitive, TextureRegion},
        world::{
            BlockClass, BlockStore,
            consumers::{ConsumePower, Consumer},
            meta::BlockStatus,
        },
    };

    struct Regions;
    impl RegionSource for Regions {
        fn region(&self, name: &str) -> TextureRegion {
            TextureRegion::new(name, 32.0, 32.0)
        }
        fn has_region(&self, name: &str) -> bool {
            matches!(name, "white" | "consumer")
        }
        fn is_found(&self, region: &TextureRegion) -> bool {
            self.has_region(&region.name)
        }
    }

    const LIGHT_VIEW: Viewport = Viewport {
        x: 0.0,
        y: 0.0,
        width: 32.0,
        height: 32.0,
    };
    const LIGHTING: Lighting = Lighting {
        lighting: true,
        draw_light: true,
        enable_light: true,
        ambient_light: Color::WHITE,
        screen_width: 800,
        screen_height: 600,
    };

    fn light_logic() -> Logic {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut world = World::new(blocks, 0, 1);
        let mut liquid = crate::type_::Liquid::new(0, "glow", Color::WHITE);
        liquid.light_color = Color::new(0.1, 0.2, 0.8, 0.5);
        world.liquids.push(liquid);
        let mut logic = Logic::new(world, vec![], 0);
        logic.world.resize(16, 3);
        logic
    }

    fn place_emitter(
        world: &mut World,
        block: &crate::ctype::ContentRef,
        id: crate::EntityId,
        x: i32,
    ) {
        let base = world.blocks.resolve_mut(block);
        base.has_liquids = true;
        base.init_geometry(|_| 0.0);
        let base = world.resolve_block(block);
        let mut building = Building::new(base, 1, (0, 1), 0);
        building.set_id(id);
        building.set_tile(world.raw_tile(x, 1), base, 0);
        building.liquids.as_mut().unwrap().add(0, 1.0);
        let tile = world.tiles.getn_mut(x, 1);
        tile.block = block.clone();
        tile.build = Some(building.object_ref());
        world.buildings.insert(id, building);
    }

    fn building_lights(
        world: &mut World,
        lighting: &Lighting,
    ) -> Vec<crate::graphics::DrawCommand> {
        let mut draw = DrawList::new();
        let mut lights = LightRenderer::new();
        let mut renderer = BlockRenderer::new();
        renderer.process_blocks(world, &Rules::default(), LIGHT_VIEW, 1);
        renderer.draw_lights(
            world,
            &Regions,
            &mut draw,
            &mut lights,
            lighting,
            1.0,
        );
        if !lighting.enabled() {
            assert!(draw.lights.is_empty());
        }
        for request in &draw.lights {
            lights.enqueue(lighting, request);
        }
        lights.take_frame(lighting).unwrap().commands
    }

    fn circle(command: &crate::graphics::DrawCommand) -> ([f32; 2], f32, Color) {
        let Primitive::Sprite {
            center,
            size,
            region,
            ..
        } = &command.primitive
        else {
            unreachable!();
        };
        assert_eq!(region, "circle-shadow");
        assert_eq!(size[0], size[1]);
        (*center, size[0] / 2.0, command.color)
    }

    #[test]
    fn building_lights_clip_illuminators_and_read_live_color_and_power() {
        use crate::world::blocks::{
            logic::runtime::{LogicDefinition, LogicState},
            power::{LightBlock, LightBuild},
        };
        let mut world = light_logic().world;
        let mut block = Block::new(1, "lamp");
        let lamp = LightBlock {
            radius: 20.0,
            brightness: 0.75,
        };
        lamp.apply(&mut block);
        lamp.init(&mut block);
        let lamp_ref = world.blocks.declare(block, BlockClass::Anonymous("lamp"));
        world
            .processors
            .register(&lamp_ref, LogicDefinition::Light(lamp));
        // Both sprites are outside the camera. Only the nearer light's
        // 150-unit clip square overlaps its padded bounds.
        for (id, x) in [(1, 10), (2, 13)] {
            place_emitter(&mut world, &lamp_ref, id, x);
            world.buildings.get_mut(&id).unwrap().efficiency = 0.5;
            world.processors.states.insert(
                id,
                LogicState::Light(LightBuild {
                    smooth_time: 3.0,
                    color: 0x123456ff,
                    ..Default::default()
                }),
            );
        }
        let disabled = Lighting {
            draw_light: false,
            ..LIGHTING
        };
        assert!(building_lights(&mut world, &disabled).is_empty());
        let frame = building_lights(&mut world, &LIGHTING);
        assert_eq!(frame.len(), 1);
        assert_eq!(
            circle(&frame[0]),
            (
                [80.0, 8.0],
                100.0,
                Color {
                    a: 0.375,
                    ..Color::rgba8888(0x123456ff)
                }
            )
        );
        assert_eq!(world.buildings[&1].visual_liquid, 0.0);
        let Some(LogicState::Light(state)) = world.processors.states.get_mut(&1) else {
            unreachable!()
        };
        state.color = 0x654321ff;
        state.smooth_time = 0.5;
        world.buildings.get_mut(&1).unwrap().efficiency = 1.0;
        let frame = building_lights(&mut world, &LIGHTING);
        assert_eq!(frame.len(), 1);
        assert_eq!(
            circle(&frame[0]),
            (
                [80.0, 8.0],
                25.0,
                Color {
                    a: 0.75,
                    ..Color::rgba8888(0x654321ff)
                }
            )
        );
        world.blocks.resolve_mut(&lamp_ref).emit_light = false;
        assert!(building_lights(&mut world, &LIGHTING).is_empty());
    }

    #[test]
    fn building_lights_dispatch_generators_once_and_battery_after_liquid() {
        use crate::world::{
            blocks::{
                distribution::runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState},
                power::{Battery, ConsumeGenerator, HeaterGenerator, ThermalGenerator},
            },
            draw::DrawPlasma,
        };
        let mut logic = light_logic();
        let world = &mut logic.world;
        let mut thermal = ThermalGenerator::default();
        thermal.generator.drawer = DrawPlasma::default().into();
        let mut consume = ConsumeGenerator::default();
        consume.generator.drawer = DrawPlasma::default().into();
        let mut heater = HeaterGenerator::default();
        heater.consumer.generator.drawer = DrawPlasma::default().into();
        let battery = Battery {
            drawer: Some(DrawPlasma::default().into()),
            ..Default::default()
        };
        let mut draw = DrawList::new();
        let mut random = Rand::new(0);
        for (id, x, name, config) in [
            (1, 1, "thermal", LogisticsBlock::ThermalGenerator(thermal)),
            (2, 4, "consume", LogisticsBlock::ConsumeGenerator(consume)),
            (3, 7, "heater", LogisticsBlock::HeaterGenerator(heater)),
            (4, 9, "battery", LogisticsBlock::Battery(battery)),
        ] {
            let mut block = Block::new(id, name);
            block.size = 2;
            let reference = world.blocks.declare(block, BlockClass::Anonymous(name));
            world.register_logistics_block(&reference, config);
            let id = id as crate::EntityId;
            place_emitter(world, &reference, id, x);
            world.initialize_new_logistics_state_for(id);
            let building = world.buildings.get_mut(&id).unwrap();
            let state = world
                .logistics
                .states
                .get_ref_mut(&building.reference)
                .unwrap();
            match state {
                LogisticsState::ThermalGenerator(state) => {
                    state.generator.production_efficiency = 3.0
                }
                LogisticsState::ConsumeGenerator(state) => state.warmup = 0.5,
                LogisticsState::HeaterGenerator(state) => state.consumer.warmup = 0.25,
                LogisticsState::Battery => building.power.as_mut().unwrap().status = 0.75,
                _ => unreachable!(),
            }
            assert!(LogisticsRuntime::draw(
                world,
                &logic.units,
                &world.buildings[&id],
                &Regions,
                &mut draw,
                &mut random,
                &Lod::default(),
                1.0,
            ));
            // BuildingComp.payloadDraw calls drawCached/draw, never drawLight.
            let mut payload = world.buildings[&id].clone();
            let mut state = world
                .logistics
                .states
                .get_ref(&payload.reference)
                .unwrap()
                .clone();
            assert!(LogisticsRuntime::draw_payload(
                world,
                &logic.units,
                &mut payload,
                &mut state,
                &Regions,
                &mut draw,
                &mut random,
                &Lod::default(),
                1.0,
                1.0,
                1.0,
                false,
            ));
        }
        assert!(!draw.commands.is_empty());
        assert!(draw.lights.is_empty());
        let frame = building_lights(world, &LIGHTING);
        assert_eq!(frame.len(), 7);
        // Immediate drawer lights, followed by DrawList requests as on desktop.
        let circles: Vec<_> = frame.iter().map(circle).collect();
        for ((center, radius, color), (x, expected_radius, alpha)) in circles.iter().zip([
            (36.0, 56.25, 0.4),
            (60.0, 28.125, 0.2),
            (76.0, 60.0, 0.03),
            (76.0, 84.375, 0.6),
            (12.0, 170.0, 0.4),
            (36.0, 125.0, 0.25),
            (60.0, 125.0, 0.125),
        ]) {
            assert_eq!(*center, [x, 12.0]);
            assert_eq!(*radius, expected_radius);
            assert!((color.a - alpha).abs() < 0.00001);
        }
        assert_eq!(
            circles[4].2,
            Color {
                a: 0.4,
                ..Color::SCARLET
            }
        );
        assert_eq!(
            circles[5].2,
            Color {
                a: 0.25,
                ..Color::ORANGE
            }
        );
        assert_eq!(
            circles[6].2,
            Color {
                a: 0.125,
                ..Color::ORANGE
            }
        );
        for id in 1..=3 {
            assert_eq!(world.buildings[&id].visual_liquid, 0.0);
        }
        assert!((world.buildings[&4].visual_liquid - 0.06).abs() < 0.00001);
    }

    #[test]
    fn building_lights_only_regen_inherits_liquid_among_anonymous_projectors() {
        use crate::world::{
            blocks::defense::{
                MendProjector, OverdriveProjector,
                regen_projector::RegenProjector,
                runtime::{DefenseBlock, DefenseState},
            },
            draw::DrawPlasma,
        };
        let mut logic = light_logic();
        let world = &mut logic.world;
        let mut mend = Block::new(1, "mend");
        let config = MendProjector::new(&mut mend);
        let mend = world.blocks.declare(mend, BlockClass::Anonymous("mend"));
        world.defense.register(&mend, DefenseBlock::Mend(config));
        let mut overdrive = Block::new(2, "overdrive");
        let config = OverdriveProjector::new(&mut overdrive);
        let overdrive = world
            .blocks
            .declare(overdrive, BlockClass::Anonymous("overdrive"));
        world
            .defense
            .register(&overdrive, DefenseBlock::Overdrive(config));
        let mut regen = Block::new(3, "regen");
        let mut config = RegenProjector::new(&mut regen);
        config.drawer = DrawPlasma::default().into();
        let regen = world.blocks.declare(regen, BlockClass::Anonymous("regen"));
        world.defense.register(&regen, DefenseBlock::Regen(config));
        for (id, reference) in [(1, mend), (2, overdrive), (3, regen)] {
            place_emitter(world, &reference, id, id);
            world.defense.initialize_new_state(
                world.buildings.get_mut(&id).unwrap(),
                world.blocks.resolve(&reference),
                0.0,
                &mut world.rng,
                &mut logic.units,
            );
            match world.defense.states.get_mut(&id).unwrap() {
                DefenseState::Mend {
                    smooth_efficiency, ..
                }
                | DefenseState::Overdrive {
                    smooth_efficiency, ..
                } => *smooth_efficiency = 0.5,
                DefenseState::Regen(state) => state.warmup = 0.5,
                _ => unreachable!(),
            }
        }
        let frame = building_lights(world, &LIGHTING);
        assert_eq!(frame.len(), 4);
        assert_eq!(world.buildings[&1].visual_liquid, 0.0);
        assert_eq!(world.buildings[&2].visual_liquid, 0.0);
        assert!((world.buildings[&3].visual_liquid - 0.06).abs() < 0.00001);
        assert_eq!(
            frame.iter().map(|c| circle(c).1).collect::<Vec<_>>(),
            [25.0, 25.0, 30.0, 56.25]
        );
    }

    #[test]
    fn liquid_lights_follow_the_light_clip_and_the_selected_liquid() {
        use crate::type_::Liquid;
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "liquid-router");
        block.has_liquids = true;
        block.emit_light = true;
        block.light_clip_size = 120.0;
        block.size = 2;
        let current = blocks.declare(block, BlockClass::LiquidRouter);
        let mut fixed = Block::new(2, "fixed-liquid-router");
        fixed.has_liquids = true;
        fixed.emit_light = true;
        fixed.light_clip_size = 120.0;
        fixed.light_liquid = Some(1);
        let fixed = blocks.declare(fixed, BlockClass::LiquidRouter);
        let mut world = World::new(blocks, 0, 2);
        let mut glow = Liquid::new(1, "glow", Color::WHITE);
        glow.light_color = Color::new(0.8, 0.5, 0.1, 0.75);
        world.liquids = vec![Liquid::new(0, "clear", Color::WHITE), glow];
        world.resize(26, 2);
        for (id, x, y, reference) in [(1, 7, 0, &current), (2, 0, 1, &fixed), (3, 25, 0, &current)] {
            let block = world.blocks.resolve(reference);
            let mut building = Building::new(block, 1, (0, 2), 0);
            building.set_id(id);
            let tile = world.tiles.getn_mut(x, y);
            building.set_tile(tile, block, 0);
            tile.block = reference.clone();
            tile.build = Some(building.object_ref());
            let liquids = building.liquids.as_mut().unwrap();
            liquids.add(1, 0.01);
            if id == 2 {
                liquids.add(0, 1.0);
            }
            world.buildings.insert(id, building);
        }
        let mut lighting = LIGHTING;
        let lights = building_lights(&mut world, &lighting);
        assert_eq!(lights.len(), 2);
        let Primitive::Sprite { center, size, .. } = &lights[0].primitive else {
            unreachable!()
        };
        assert_eq!(*center, [56.0, 0.0]);
        assert_eq!(*size, [120.0, 120.0]);
        assert!((lights[0].color.a - 0.75 * 0.06).abs() < 0.00001);
        assert_eq!(world.buildings[&3].visual_liquid, 0.0);
        let level = world.buildings[&2].visual_liquid;
        assert!((level - 0.06).abs() < 0.00001);
        lighting.draw_light = false;
        assert!(building_lights(&mut world, &lighting).is_empty());
        assert_eq!(world.buildings[&2].visual_liquid, level);
        lighting.draw_light = true;
        world
            .buildings
            .get_mut(&1)
            .unwrap()
            .liquids
            .as_mut()
            .unwrap()
            .add(0, 1.0);
        world
            .buildings
            .get_mut(&2)
            .unwrap()
            .liquids
            .as_mut()
            .unwrap()
            .set(1, 0.009);
        assert_eq!(building_lights(&mut world, &lighting).len(), 1);
        assert!((world.buildings[&2].visual_liquid - level * 0.94).abs() < 0.00001);
    }

    #[test]
    fn wall_hit_only_decays_in_the_visible_unpaused_block_pass() {
        use crate::world::blocks::defense::{
            Wall,
            runtime::{DefenseBlock, DefenseState},
        };
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "flash-wall");
        block.clip_size = TILE_SIZE;
        let mut wall = Wall::new(&mut block);
        wall.flash_hit = true;
        wall.init(&mut block);
        let reference = blocks.declare(block, BlockClass::Wall);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 0);
        let world = &mut logic.world;
        world.defense.register(&reference, DefenseBlock::Wall(wall));
        world.resize(11, 1);
        for (id, x) in [(1, 0), (2, 1), (3, 10)] {
            let block = world.blocks.resolve(&reference);
            let mut building = Building::new(block, 1, (0, 0), 0);
            building.set_id(id);
            building.set_tile(world.raw_tile(x, 0), block, 0);
            let tile = world.tiles.getn_mut(x, 0);
            tile.block = reference.clone();
            tile.build = Some(building.object_ref());
            world.buildings.insert(id, building);
            world
                .defense
                .states
                .insert(id, DefenseState::Wall { bits: 0, hit: 1.0 });
        }
        let mut renderer = BlockRenderer::new();
        for paused in [true, false] {
            let mut draw = DrawList::new();
            renderer
                .draw_blocks_visible(
                    world,
                    &mut logic.units,
                    &mut Regions,
                    Viewport {
                        x: 0.0,
                        y: 0.0,
                        width: 16.0,
                        height: 16.0,
                    },
                    &mut draw,
                    1.0,
                    paused,
                    &logic.state.rules,
                    false,
                    true,
                    &crate::ui::Bundle::default(),
                    1.0,
                    &mut |_, _, _, _, _| Ok(()),
                    1,
                    None,
                    |_, building| building.id != 2,
                )
                .unwrap();
            let flashes = draw
                .commands
                .iter()
                .filter(|command| command.blend == crate::graphics::draw::BlendMode::Additive)
                .map(|command| command.color.a)
                .collect::<Vec<_>>();
            assert_eq!(flashes, [0.5]);
            let hits = [1, 2, 3].map(|id| {
                let DefenseState::Wall { hit, .. } = &world.defense.states[&id] else {
                    unreachable!()
                };
                *hit
            });
            assert_eq!(hits, [if paused { 1.0 } else { 0.9 }, 1.0, 1.0]);
        }
    }

    #[test]
    fn status_pass_filters_by_team_visibility_and_lod_and_uses_live_efficiency() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "consumer");
        block.clip_size = 16.0;
        block.add_consumer(Consumer::Power(ConsumePower::new(1.0, 0.0, false)));
        block.init_consumers(&[], &[]);
        let reference = blocks.declare(block, BlockClass::Block);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 0);
        let world = &mut logic.world;
        world.resize(3, 1);
        for (x, team) in [(0, 1), (1, 2), (2, 1)] {
            let block = world.blocks.resolve(&reference);
            let mut building = Building::new(block, team, (0, 0), 0);
            building.set_id(x + 1);
            building.efficiency = 0.5;
            building.set_tile(world.raw_tile(x, 0), block, 0);
            let tile = world.tiles.getn_mut(x, 0);
            tile.block = reference.clone();
            tile.build = Some(building.object_ref());
            world.buildings.insert(building.id, building);
        }
        let mut renderer = BlockRenderer::new();
        let mut render = |world: &mut World, enabled: bool, scale: f32, tick: f64| {
            renderer.lod.update(scale * 100.0, 100.0);
            logic.state.tick = tick;
            let mut draw = DrawList::new();
            renderer
                .draw_blocks_visible(
                    world,
                    &mut logic.units,
                    &mut Regions,
                    Viewport {
                        x: 8.0,
                        y: 0.0,
                        width: 32.0,
                        height: 16.0,
                    },
                    &mut draw,
                    1.0,
                    false,
                    &logic.state.rules,
                    false,
                    true,
                    &crate::ui::Bundle::default(),
                    1.0,
                    &mut |_, _, _, _, _| Ok(()),
                    1,
                    enabled.then_some((&logic.state, &logic.combat)),
                    |_, building| building.id != 3,
                )
                .unwrap();
            draw.commands
                .into_iter()
                .filter(|command| command.z == Layer::POWER + 1.0)
                .collect::<Vec<_>>()
        };
        assert!(render(world, false, 1.0, 0.0).is_empty());
        assert!(render(world, true, 0.7, 0.0).is_empty());
        let visible = render(world, true, 0.9, 0.0);
        assert_eq!(visible.len(), 2);
        let alpha = (0.9 - Lod::THRESHOLD2) / Lod::FADE;
        for (command, size, color) in [
            (&visible[0], 5.0 * 0.64, Pal::GRAY),
            (&visible[1], 3.0 * 0.64, BlockStatus::Active.color()),
        ] {
            let Primitive::Sprite {
                center,
                size: actual,
                rotation,
                ..
            } = &command.primitive
            else {
                unreachable!()
            };
            assert_eq!(*center, [4.0 - 4.0 * 0.64, -4.0 + 4.0 * 0.64]);
            assert_eq!(*actual, [size; 2]);
            assert_eq!(*rotation, 45.0);
            assert_eq!(command.color, Color { a: alpha, ..color });
        }
        assert_eq!(
            render(world, true, 1.1, 15.0)[1].color,
            BlockStatus::NoInput.color()
        );
        world.blocks.resolve_mut(&reference).enable_draw_status = false;
        assert!(render(world, true, 1.0, 0.0).is_empty());
    }
}

#[cfg(test)]
mod darkness_tests {
    use super::*;
    use crate::world::{
        BlockClass, BlockStore, Definition,
        blocks::environment::{AirBlock, EnvironmentBlock, StaticWall},
    };

    fn world(width: i32, height: i32) -> World {
        let mut blocks = BlockStore::new();
        let mut air = Block::new(0, "air");
        let floor = AirBlock::new(&mut air);
        let air = blocks.declare(air, BlockClass::AirBlock);
        let mut world = World::new(blocks, 0, 0);
        world.environment.definitions.insert(
            air.object_id(),
            Definition::new(air, EnvironmentBlock::Air(floor)),
        );
        world.resize(width, height);
        world
    }

    fn frame(
        blocks: &mut BlockRenderer,
        minimap: &mut MinimapRenderer,
        world: &World,
        rules: &Rules,
        darkness: &dyn Fn(i32, i32) -> f32,
    ) -> DarknessFrame {
        blocks.draw_darkness(
            &MinimapWorld {
                world,
                rules,
                darkness,
            },
            Viewport {
                x: (world.unit_width() - TILE_SIZE) / 2.0,
                y: (world.unit_height() - TILE_SIZE) / 2.0,
                width: world.unit_width(),
                height: world.unit_height(),
            },
            minimap,
        )
    }

    #[test]
    fn limited_mask_skips_exterior_and_resets_when_limit_is_removed() {
        let world = world(9, 7);
        let mut blocks = BlockRenderer::new();
        let mut minimap = MinimapRenderer::new();
        minimap.reset(&world);
        let mut rules = Rules {
            limit_map_area: true,
            limit_x: 2,
            limit_y: 1,
            limit_width: 5,
            limit_height: 1,
            border_darkness: false,
            ..Rules::default()
        };
        let first = frame(&mut blocks, &mut minimap, &world, &rules, &|x, y| {
            assert_eq!(y, 1);
            assert!((2..7).contains(&x));
            (x - 2) as f32
        });
        assert_eq!(first.size, [9, 7]);
        assert_eq!(first.clear, Some(DarknessBase::Limited([2, 1, 5, 1])));
        assert_eq!(first.uv, [0., 1., 1., 0.]);
        assert_eq!(
            first.points,
            [
                [3.5, 1.5, 0.625],
                [4.5, 1.5, 0.375],
                [5.5, 1.5, 0.125],
                [6.5, 1.5, 0.],
            ]
        );
        let steady = frame(&mut blocks, &mut minimap, &world, &rules, &|_, _| {
            panic!("An unchanged mask must not rescan the world")
        });
        assert_eq!(steady.clear, None);
        assert!(steady.points.is_empty());

        minimap.take_texture_updates();
        rules.limit_map_area = false;
        let reset = frame(&mut blocks, &mut minimap, &world, &rules, &|x, y| {
            world.get_darkness(x, y, &rules)
        });
        assert_eq!(reset.clear, Some(DarknessBase::White));
        assert!(reset.points.is_empty());
        assert!(minimap.take_texture_updates().full);
    }

    #[test]
    fn removing_a_static_wall_rewrites_only_the_dark_radius_and_restores_white() {
        let mut world = world(13, 13);
        let mut wall = Block::new(1, "stone-wall");
        let config = StaticWall::new(&mut wall);
        let wall = world.blocks.declare(wall, BlockClass::StaticWall);
        world.environment.definitions.insert(
            wall.object_id(),
            Definition::new(wall.clone(), EnvironmentBlock::StaticWall(config)),
        );
        for tile in world.tiles.iter_mut() {
            tile.update_block_reference(wall.clone());
        }
        let rules = Rules {
            border_darkness: false,
            ..Rules::default()
        };
        world.add_darkness_with_rules(&rules);
        let mut blocks = BlockRenderer::new();
        blocks.static_tiles = vec![true; world.tiles.array.len()];
        let mut minimap = MinimapRenderer::new();
        minimap.reset(&world);
        minimap.take_texture_updates();
        let first = frame(&mut blocks, &mut minimap, &world, &rules, &|x, y| {
            world.get_darkness(x, y, &rules)
        });
        assert_eq!(first.points.len(), 13 * 13);
        assert!(first.points.iter().all(|point| point[2] == 0.));

        let air = world.block_ref(0);
        let center = world.tiles.getn_mut(6, 6);
        center.update_block_reference(air);
        world.events.push(WorldEvent::TileChanged(center.pos()));
        blocks.check_changes(&mut world, 1, &rules, &|_, _| true);
        let change = frame(&mut blocks, &mut minimap, &world, &rules, &|x, y| {
            world.get_darkness(x, y, &rules)
        });
        assert_eq!(change.clear, None);
        assert_eq!(change.points.len(), 9 * 9);
        assert!(change.points.contains(&[6.5, 6.5, 1.]));
        assert!(change.points.contains(&[7.5, 6.5, 1.]));
        assert!(change.points.contains(&[8.5, 6.5, 0.625]));
        assert!(change.points.contains(&[10.5, 6.5, 0.125]));
        assert_eq!(world.raw_tile(11, 6).data, 5);
        minimap.update(
            &MinimapWorld {
                world: &world,
                rules: &rules,
                darkness: &|x, y| world.get_darkness(x, y, &rules),
            },
            2.0,
            true,
        );
        assert_eq!(minimap.take_texture_updates().pixels.len(), 9 * 9);
    }
}
