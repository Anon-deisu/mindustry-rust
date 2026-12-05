// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/environment/StaticWall.java
//! Shared default block drawing and world wiring. Subclass draw dispatch, fog,
//! shadow framebuffer, destroyed plans and cached building meshes remain.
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
    tile: crate::TilePosition,
    floor: crate::ctype::ContentRef,
    data: f32,
}
pub struct BlockRenderer {
    shadows: std::rc::Rc<std::cell::RefCell<super::block_shadow::BlockShadows>>,
    update_floors: Vec<UpdateRenderState>,
    floor_tree: QuadTree<TileRef>,
    overlay_tree: QuadTree<TileRef>,
    terrain_light_view: Vec<TileRef>,
    terrain_view_key: Option<(i32, i32, i32, i32, crate::TeamId)>,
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
            shadows: std::rc::Rc::new(std::cell::RefCell::new(super::block_shadow::BlockShadows::default())),
            update_floors: Vec::new(),
            floor_tree: QuadTree::new(Rect::new(0.0, 0.0, 1.0, 1.0)),
            overlay_tree: QuadTree::new(Rect::new(0.0, 0.0, 1.0, 1.0)),
            terrain_light_view: Vec::new(),
            terrain_view_key: None,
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
    /// The native renderer installs the same GPU allocation used by sorted draws.
    pub fn attach_block_mask_backend(&mut self, backend: std::rc::Rc<dyn super::block_shadow::BlockMaskBackend>) {
        self.shadows.borrow_mut().attach_backend(backend);
    }

    pub fn update_darkness(
        &mut self, world: &World, rules: &Rules,
        darkness: impl Fn(&World, i32, i32) -> f32,
    ) -> std::io::Result<()> {
        self.shadows.borrow_mut().update_darkness(world, rules, darkness)
    }

    /// This is the original WorldLoad event slot, not the first rendered frame.
    pub fn register_darkness_listener(&self, events: &crate::core::simulation_events::SimulationEventBus) {
        use crate::{
            arc::events::EventListener,
            core::simulation_events::SimulationEvents,
            game::event_type::WorldLoadEvent,
        };
        let shadows = self.shadows.clone();
        events.on(&EventListener::<SimulationEvents, WorldLoadEvent>::new(move |_, context, _| {
            let rules = &context.state.rules;
            let planets = &*context.planets;
            shadows.borrow_mut().reload_darkness(context.world, rules, |world, x, y| {
                match rules.sector {
                    Some(key) => {
                        let planet = &planets[key.planet as usize];
                        world.get_darkness_sector(x, y, rules, &planet.sectors[key.id as usize], planet)
                    }
                    None => world.get_darkness(x, y, rules),
                }
            })
        }));
    }

    fn draw_darkness(&self, view: Viewport, draw: &mut DrawList) {
        let z = draw.z;
        draw.z = Layer::DARKNESS;
        draw.push(super::draw::Primitive::BlockMask {
            kind: super::block_shadow::BlockMaskKind::Darkness,
            view: [view.x, view.y, view.width, view.height],
        });
        draw.z = z;
    }

    pub fn reload(
        &mut self,
        world: &World,
        regions: &impl RegionSource,
        darkness: impl Fn(i32, i32) -> f32,
    ) {
        self.floor.reload(world, regions, false);
        self.update_floors.clear();
        let bounds = Rect::new(0.0, 0.0, world.unit_width(), world.unit_height());
        self.floor_tree = QuadTree::new(bounds);
        self.overlay_tree = QuadTree::new(bounds);
        self.terrain_light_view.clear();
        self.terrain_view_key = None;
        for tile in &world.tiles {
            let reference = tile.object_ref();
            if !world.resolve_block(&tile.block).obstructs_light {
                if world.resolve_block(&tile.overlay).emit_light {
                    self.add_overlay_index(world, &reference, darkness(tile.x as i32, tile.y as i32));
                }
                if world.resolve_block(&tile.floor).emit_light {
                    self.add_floor_index(world, &reference, darkness(tile.x as i32, tile.y as i32));
                }
            }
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
    fn index_floor(world: &World, tile: &TileRef, darkness: f32) -> bool {
        let tile = world.resolve_tile(tile);
        !world.resolve_block(&tile.block).obstructs_light
            && world.resolve_block(&tile.floor).emit_light
            && darkness < 3.0
    }

    fn index_overlay(world: &World, tile: &TileRef, darkness: f32) -> bool {
        let tile = world.resolve_tile(tile);
        !world.resolve_block(&tile.block).obstructs_light
            && world.resolve_block(&tile.overlay).emit_light
            && darkness < 3.0
    }

    fn floor_hitbox(world: &World, reference: TileRef) -> Rect {
        let tile = world.resolve_tile(&reference);
        let size = world.resolve_block(&tile.floor).light_clip_size;
        Rect::new(tile.worldx() - size / 2.0, tile.worldy() - size / 2.0, size, size)
    }

    fn overlay_hitbox(world: &World, reference: TileRef) -> Rect {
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
            self.terrain_view_key = None;
        }
    }

    /// Terrain entries retain the source's floor-tree then overlay-tree order,
    /// including repeated references when both indexes contain the same Tile.
    /// Building lights continue through their existing native subclass dispatch.
    pub fn draw_terrain_lights(
        &mut self,
        world: &World,
        view: Viewport,
        player_team: crate::TeamId,
        enabled: bool,
        draw: &mut DrawList,
    ) {
        let key = (
            (view.x / TILE_SIZE) as i32,
            (view.y / TILE_SIZE) as i32,
            (view.width / TILE_SIZE / 2.0) as i32,
            (view.height / TILE_SIZE / 2.0) as i32,
            player_team,
        );
        if self.terrain_view_key != Some(key) {
            self.terrain_light_view.clear();
            let mut bounds = Rect::new(
                view.x - view.width / 2.0,
                view.y - view.height / 2.0,
                view.width,
                view.height,
            );
            bounds.grow(TILE_SIZE * 2.0);
            self.floor_tree.intersect_into(
                bounds, &mut |tile| Self::floor_hitbox(world, tile), &mut self.terrain_light_view,
            );
            self.overlay_tree.intersect_into(
                bounds, &mut |tile| Self::overlay_hitbox(world, tile), &mut self.terrain_light_view,
            );
            self.terrain_view_key = Some(key);
        }
        if enabled {
            for reference in &self.terrain_light_view {
                let tile = world.resolve_tile(reference);
                if !world.resolve_block(&tile.block).obstructs_light {
                    let floor = world.resolve_block(&tile.floor);
                    let overlay = world.resolve_block(&tile.overlay);
                    if !floor.obstructs_light && overlay.emit_light {
                        super::drawf::Drawf::light_circle(
                            draw, tile.worldx(), tile.worldy(), overlay.light_radius,
                            overlay.light_color, overlay.light_color.a,
                        );
                    }
                    if world.floor(&tile.floor).unwrap().force_draw_light
                        || (!overlay.obstructs_light && floor.emit_light)
                    {
                        super::drawf::Drawf::light_circle(
                            draw, tile.worldx(), tile.worldy(), floor.light_radius,
                            floor.light_color, floor.light_color.a,
                        );
                    }
                }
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
        emit: &mut impl FnMut(&World, &crate::entities::UnitWorld, crate::world::blocks::environment::runtime::EnvironmentEffect),
        payload_draw: &mut impl FnMut(&mut World, &mut crate::entities::UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
    ) -> Result<(), String> {
        self.update_render(world, delta, paused, &mut |world, event| emit(world, units, event));
        self.floor
            .draw_floor(world, regions, view, draw, true, false);
        self.floor.draw_walls(view, draw);
        self.draw_darkness(view, draw);
        self.draw_blocks_visible(world, units, regions, view, draw, delta, paused, rules, editor, animate_shields, payload_draw, |_, _| true)
    }
    pub fn draw_world_fog<R: RegionSource>(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        regions: &mut R,
        view: Viewport,
        draw: &mut DrawList,
        fog: &FogControl,
        rules: &Rules,
        player_team: crate::TeamId,
        campaign: bool,
        delta: f32,
        paused: bool,
        editor: bool,
        animate_shields: bool,
        emit: &mut impl FnMut(&World, &crate::entities::UnitWorld, crate::world::blocks::environment::runtime::EnvironmentEffect),
        payload_draw: &mut impl FnMut(&mut World, &mut crate::entities::UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
    ) -> Result<(), String> {
        self.update_render(world, delta, paused, &mut |world, event| emit(world, units, event));
        self.floor
            .draw_floor(world, regions, view, draw, true, false);
        self.floor.draw_walls(view, draw);
        self.draw_darkness(view, draw);
        self.draw_blocks_visible(world, units, regions, view, draw, delta, paused, rules, editor, animate_shields, payload_draw, |world, build| {
            !world
                .defense
                .in_fog_to(build, player_team)
                .unwrap_or_else(|| fog.building_in_fog(build, player_team, world, rules, campaign))
                || build.was_visible
        })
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
        payload_draw: &mut impl FnMut(&mut World, &mut crate::entities::UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
    ) -> Result<(), String> {
        self.draw_blocks_visible(world, units, regions, view, draw, delta, paused, rules, editor, animate_shields, payload_draw, |_, _| true)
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
        payload_draw: &mut impl FnMut(&mut World, &mut crate::entities::UnitWorld, &mut R, &mut Rand, &mut DrawList) -> Result<(), String>,
        visible: impl Fn(&World, &Building) -> bool,
    ) -> Result<(), String> {
        use crate::world::blocks::distribution::runtime::LogisticsRuntime;
        self.logic_draw_requests.clear();
        for tile_index in 0..world.tiles.array.len() {
            // Retain only addresses/coordinates across a mutable subclass draw;
            // the Building and runtime state remain their canonical objects.
            let (block_id, build_id, x, y, clip) = {
                let tile = world.tiles.geti(tile_index);
                if world.resolve_block(&tile.block).is_air() {
                    continue;
                }
                let content = tile.build_id().map_or_else(
                    || tile.block.clone(),
                    |id| world.buildings[&id].block.clone(),
                );
                let block = world.resolve_block(&content);
                if block.cache_layer == CacheLayer::WALLS {
                    continue;
                }
                if let Some(id) = tile.build_id() {
                    if world.buildings[&id].tile != tile.pos()
                        || !visible(world, &world.buildings[&id])
                    {
                        continue;
                    }
                }
                (
                    content,
                    tile.build_id(),
                    tile.drawx(block),
                    tile.drawy(block),
                    block.clip_size / 2.0,
                )
            };
            if x + clip < view.x - view.width / 2.0
                || x - clip > view.x + view.width / 2.0
                || y + clip < view.y - view.height / 2.0
                || y - clip > view.y + view.height / 2.0
            {
                continue;
            }
            draw.z = Layer::BLOCK;
            let mut payload_result = Ok(());
            let handled =
                build_id.is_some_and(|id| {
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
                    if world.payloads.definitions.contains_key(&block_id.object_id()) {
                        draw.defer_payload_holder(&world.buildings[&id].object_ref());
                        payload_result = payload_draw(world, units, regions, &mut self.random, draw);
                        return true;
                    }
                    let gpu_base = world.processors.handles_building_draw(&block_id);
                    let display = matches!(
                        world.processors.definitions.get(&block_id.object_id()).map(|definition| definition.borrow()).as_deref(),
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
                ) || LogisticsRuntime::draw_item_bridge(
                    world,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &self.lod,
                    self.bridge_opacity,
                ) || LogisticsRuntime::draw(
                    world,
                    units,
                    &world.buildings[&id],
                    regions,
                    draw,
                    &mut self.random,
                    &self.lod,
                    self.laser_opacity,
                )
                });
            payload_result?;
            let tile = world.tiles.geti(tile_index);
            let block = world.resolve_block(&block_id);
            if !handled {
                Self::draw_default_tile(world, tile, regions, draw);
            }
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
                let building = &world.buildings[&id];
                if building.health < building.max_health
                    && world
                        .defense
                        .draws_cracks(building)
                        .unwrap_or(block.draw_cracks)
                    && !world.production.draws_own_cracks(&building.block)
                {
                    draw.z = Layer::BLOCK_CRACKS;
                    Self::draw_cracks(building, block, regions, draw);
                }
            }
            draw.reset();
            draw.z = Layer::BLOCK;
        }
        Ok(())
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
