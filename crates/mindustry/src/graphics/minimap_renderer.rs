// Source: core/src/mindustry/graphics/MinimapRenderer.java
// Source: core/src/mindustry/io/MapIO.java (colorFor)
// Source: core/src/mindustry/world/Block.java (minimapColor/getColor)
// Source: core/src/mindustry/entities/comp/UnitComp.java (icon/inFogTo)
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java (poly/rect/circle)
//! Tile-resolution minimap ownership. Save previews borrow this very pixmap;
//! entity icons, fog, labels and markers never become part of its pixels.
use super::{
    DrawList, Pal,
    draw::{FontKind, Primitive, TextureRegion, align},
    unit_icons::{RgbaImage, blend},
};
use crate::{
    TeamId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mat, Mathf, geom::Rect},
    },
    core::{Logic, World},
    entities::{comp::unit_comp::Unit, unit_ref::UnitRef},
    game::{Rules, Team, attack_indicators::Indicator},
    world::{
        Block, BlockKind, TILE_SIZE, Tile,
        blocks::{
            distribution::runtime::LogisticsState, environment::EnvironmentBlock,
            logic::runtime::LogicState,
        },
    },
};
use std::collections::BTreeSet;

pub const BASE_SIZE: f32 = 16.0;
pub const UPDATE_INTERVAL: f32 = 2.0;
pub const TEXTURE_NAME: &str = "minimap-world";

/// World.getDarkness includes the active campaign polygon. The application
/// binds that existing method here rather than keeping a second sector model.
pub struct MinimapWorld<'a> {
    pub world: &'a World,
    pub rules: &'a Rules,
    pub darkness: &'a dyn Fn(i32, i32) -> f32,
}

#[derive(Clone, Copy, Debug)]
pub struct PixelUpdate {
    pub x: u32,
    pub y: u32,
    pub rgba: [u8; 4],
}

/// Full uploads follow reset/updateAll; incremental uploads remain one GL
/// texSubImage2D call per tile, exactly as Pixmaps.drawPixel in the source.
#[derive(Default)]
pub struct MinimapTextureUpdates {
    pub replace: bool,
    pub full: bool,
    pub pixels: Vec<PixelUpdate>,
}

#[derive(Clone, Copy, Debug)]
pub struct MinimapRegion {
    pub uv: [f32; 4],
}

pub struct MinimapRenderer {
    units: Vec<UnitRef>,
    pixmap: Option<RgbaImage>,
    region: Option<MinimapRegion>,
    zoom: f32,
    updates: BTreeSet<TilePosition>,
    deferred: Vec<TilePosition>,
    update_counter: f32,
    texture_updates: MinimapTextureUpdates,
}
impl Default for MinimapRenderer {
    fn default() -> Self {
        Self {
            units: Vec::new(),
            pixmap: None,
            region: None,
            zoom: 4.0,
            updates: BTreeSet::new(),
            deferred: Vec::new(),
            update_counter: 0.0,
            texture_updates: MinimapTextureUpdates::default(),
        }
    }
}
impl MinimapRenderer {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get_pixmap(&self) -> Option<&RgbaImage> {
        self.pixmap.as_ref()
    }
    pub fn get_zoom(&self) -> f32 {
        self.zoom
    }
    pub fn set_zoom(&mut self, amount: f32, world: &World) {
        self.zoom = clamp(
            amount,
            1.0,
            world.width().min(world.height()) as f32 / BASE_SIZE / 2.0,
        );
    }
    pub fn zoom_by(&mut self, amount: f32, world: &World) {
        self.set_zoom(self.zoom + amount, world);
    }
    pub fn reset(&mut self, world: &World) {
        self.updates.clear();
        self.set_zoom(4.0, world);
        self.pixmap = Some(RgbaImage::new(world.width() as u32, world.height() as u32));
        self.region = Some(MinimapRegion {
            uv: [0.0, 0.0, 1.0, 1.0],
        });
        self.texture_updates = MinimapTextureUpdates {
            replace: true,
            full: true,
            pixels: Vec::new(),
        };
    }
    pub fn world_loaded(&mut self, context: &MinimapWorld<'_>) {
        self.reset(context.world);
        self.update_all(context);
    }
    pub fn update_all(&mut self, context: &MinimapWorld<'_>) {
        let pixmap = self.pixmap.as_mut().unwrap();
        for tile in &context.world.tiles {
            let rgba = color_for(context, tile).to_be_bytes();
            pixmap.set_raw(tile.x as u32, pixmap.height - 1 - tile.y as u32, rgba);
        }
        self.texture_updates.full = true;
        self.texture_updates.pixels.clear();
    }
    pub fn update(&mut self, context: &MinimapWorld<'_>, delta: f32, is_game: bool) {
        // Time.run(0) executes the pre-change request after tile mutation.
        for position in std::mem::take(&mut self.deferred) {
            if let Some(tile) = context.world.tile_at(position) {
                self.update_tile(context.world, tile, is_game);
            }
        }
        self.update_counter += delta;
        if self.update_counter >= UPDATE_INTERVAL {
            self.update_counter %= UPDATE_INTERVAL;
            for position in std::mem::take(&mut self.updates) {
                let Some(tile) = context.world.tile_at(position) else {
                    continue;
                };
                let rgba = color_for(context, tile).to_be_bytes();
                let pixmap = self.pixmap.as_mut().unwrap();
                let pixel = PixelUpdate {
                    x: tile.x as u32,
                    y: pixmap.height - 1 - tile.y as u32,
                    rgba,
                };
                pixmap.set_raw(pixel.x, pixel.y, pixel.rgba);
                self.texture_updates.pixels.push(pixel);
            }
        }
    }
    pub fn take_texture_updates(&mut self) -> MinimapTextureUpdates {
        std::mem::take(&mut self.texture_updates)
    }
    pub fn update_pixel(&mut self, tile: &Tile) {
        self.updates.insert(tile.pos());
    }
    pub fn update_tile(&mut self, world: &World, tile: &Tile, is_game: bool) {
        if world.is_generating() || !is_game {
            return;
        }
        if tile.build.is_some() && is_center(world, tile) {
            linked_tiles(world, tile, |other| {
                if !is_center(world, other) {
                    self.update_pixel(other);
                }
                if world.resolve_block(&tile.block).solid && other.y > 0 {
                    let low = world.tiles.getn(other.x as i32, other.y as i32 - 1);
                    if !world.solid(low.x as i32, low.y as i32) {
                        self.update_pixel(low);
                    }
                }
            });
        }
        self.update_pixel(tile);
    }
    pub fn tile_changed(&mut self, world: &World, tile: &Tile, editor_shown: bool, is_game: bool) {
        if editor_shown {
            return;
        }
        self.update_tile(world, tile, is_game);
        if world.resolve_block(&tile.block).solid && tile.y > 0 && is_center(world, tile) {
            linked_tiles(world, tile, |other| {
                if let Some(low) = world.tile(other.x as i32, other.y as i32 - 1) {
                    if world.resolve_block(&low.block).is_air() {
                        self.update_tile(world, low, is_game);
                    }
                }
            });
        }
    }
    pub fn tile_pre_change(&mut self, world: &World, tile: &Tile) {
        if world.resolve_block(&tile.block).solid && tile.y > 0 {
            let low = world.tiles.getn(tile.x as i32, tile.y as i32 - 1);
            if world.resolve_block(&low.block).is_air() {
                self.deferred.push(low.pos());
            }
        }
    }
    pub fn build_team_changed(&mut self, world: &World, building: crate::EntityId, is_game: bool) {
        self.update_tile(
            world,
            world.tile_at(world.buildings[&building].tile).unwrap(),
            is_game,
        );
    }
    pub fn get_region(&mut self, world: &World, camera: [f32; 2]) -> Option<MinimapRegion> {
        let pixmap = self.pixmap.as_ref()?;
        let size = clamp(
            BASE_SIZE * self.zoom,
            BASE_SIZE,
            world.width().min(world.height()) as f32,
        );
        let dx = clamp(camera[0] / TILE_SIZE, size, world.width() as f32 - size);
        let dy = clamp(camera[1] / TILE_SIZE, size, world.height() as f32 - size);
        let x = dx - size;
        let y = world.height() as f32 - dy - size;
        let region = MinimapRegion {
            uv: [
                x / pixmap.width as f32,
                y / pixmap.height as f32,
                (x + size * 2.0) / pixmap.width as f32,
                (y + size * 2.0) / pixmap.height as f32,
            ],
        };
        self.region = Some(region);
        Some(region)
    }
    fn camera_rect(&self, world: &World, camera: [f32; 2]) -> Rect {
        let size = BASE_SIZE * self.zoom;
        let dx = clamp(camera[0] / TILE_SIZE, size, world.width() as f32 - size);
        let dy = clamp(camera[1] / TILE_SIZE, size, world.height() as f32 - size);
        Rect::new(
            (dx - size) * TILE_SIZE,
            (dy - size) * TILE_SIZE,
            size * 2.0 * TILE_SIZE,
            size * 2.0 * TILE_SIZE,
        )
    }
    pub fn update_unit_array(&mut self, logic: &Logic, camera: [f32; 2]) {
        let rectangle = self.camera_rect(&logic.world, camera);
        self.units = logic.units.units_in_rect(&logic.world, None, rectangle);
    }
}

fn is_center(world: &World, tile: &Tile) -> bool {
    tile.build_id()
        .is_none_or(|id| world.buildings[&id].tile == tile.pos())
}
fn linked_tiles(world: &World, tile: &Tile, mut each: impl FnMut(&Tile)) {
    let center = tile
        .build_id()
        .map_or(tile, |id| world.tile_at(world.buildings[&id].tile).unwrap());
    let block = world.resolve_block(&center.block);
    for dx in 0..block.size {
        for dy in 0..block.size {
            if let Some(other) = world.tile(
                center.x as i32 + dx + block.size_offset,
                center.y as i32 + dy + block.size_offset,
            ) {
                each(other);
            }
        }
    }
}
// Mathf.clamp permits a reversed interval (small worlds); f32::clamp does not.
fn clamp(value: f32, min: f32, max: f32) -> f32 {
    Mathf::clamp_range(value, min, max)
}

fn real_block<'a>(context: &'a MinimapWorld<'_>, tile: &Tile) -> &'a Block {
    if context.rules.fog
        && tile
            .build_id()
            .is_some_and(|id| !context.world.buildings[&id].was_visible)
    {
        context.world.block(0)
    } else {
        context.world.resolve_block(&tile.block)
    }
}

/// Every vanilla Block.minimapColor override; zero is the source method's
/// explicit "use MapIO.colorFor" sentinel, never an invented image color.
pub fn block_minimap_color(world: &World, tile: &Tile, block: &crate::ctype::ContentRef) -> u32 {
    if let Some(color) = world.environment.minimap_color(tile, block) {
        return color as u32;
    }
    if let Some(definition) = world.environment.definitions.get(&block.object_id()) {
        if let EnvironmentBlock::Cliff(cliff) = &*definition.borrow() {
            return cliff.minimap_color(world.resolve_block(&tile.floor).map_color);
        }
    }
    if block != &tile.block {
        return 0;
    }
    let Some(id) = tile.build_id() else {
        return 0;
    };
    let building = &world.buildings[&id];
    if let Some(LogicState::Light(light)) = world.processors.states.get(&id) {
        return light.color as u32 | 255;
    }
    let item = match world.logistics.states.get(&building.tile) {
        Some(LogisticsState::Sorter(sorter)) => sorter.sort_item,
        Some(LogisticsState::DuctRouter(router)) => router.sort_item,
        Some(LogisticsState::StackRouter(router)) => router.router.sort_item,
        _ => None,
    };
    item.map_or(0, |id| world.items[id as usize].color.rgba())
}

/// Block.getColor: custom tile color when defined, otherwise its loaded palette.
pub fn block_color(world: &World, tile: &Tile, block: &crate::ctype::ContentRef) -> Color {
    let color = block_minimap_color(world, tile, block);
    if color == 0 {
        world.resolve_block(block).map_color
    } else {
        Color::rgba8888(color)
    }
}

/// MapIO.colorFor's wall-ore/solid/overlay priority and exact Pixmap blend.
pub fn map_color_for(
    world: &World,
    wall: &crate::ctype::ContentRef,
    floor: &crate::ctype::ContentRef,
    overlay: &crate::ctype::ContentRef,
    team: TeamId,
) -> u32 {
    let wall = world.resolve_block(wall);
    let floor = world.resolve_block(floor);
    let overlay_block = world.resolve_block(overlay);
    if wall.synthetic() {
        return Team::get(team as i32).color.rgba();
    }
    if world.floor(overlay).unwrap().wall_ore {
        return overlay_block.map_color.rgba();
    }
    if wall.solid {
        return wall.map_color.rgba();
    }
    if !overlay_block.use_color {
        return floor.map_color.rgba();
    }
    if matches!(
        overlay_block.kind,
        BlockKind::OverlayFloor | BlockKind::OreBlock
    ) {
        overlay_block.map_color.rgba()
    } else {
        u32::from_be_bytes(blend(
            ((overlay_block.map_color.rgba() & !255) | 128).to_be_bytes(),
            floor.map_color.rgba().to_be_bytes(),
        ))
    }
}

pub fn color_for(context: &MinimapWorld<'_>, tile: &Tile) -> u32 {
    let world = context.world;
    let real = real_block(context, tile);
    let mut bc = block_minimap_color(world, tile, &real.reference());
    if bc == 0
        && world.resolve_block(&tile.block).is_air()
        && world.resolve_block(&tile.overlay).is_air()
    {
        bc = block_minimap_color(world, tile, &tile.floor);
    }
    if bc == 0 {
        let team = tile.build_id().map_or(0, |id| world.buildings[&id].team);
        bc = map_color_for(world, &real.reference(), &tile.floor, &tile.overlay, team);
    }
    let mut color = Color::rgba8888(bc);
    color.mul(1.0 - Mathf::clamp((context.darkness)(tile.x as i32, tile.y as i32) / 4.0));
    let above = world.tile(tile.x as i32, tile.y as i32 + 1);
    if real.is_air() && above.is_some_and(|above| real_block(context, above).solid) {
        color.mul(0.7);
    } else if world.floor(&tile.floor).unwrap().is_liquid
        && above.is_none_or(|above| !world.floor(&above.floor).unwrap().is_liquid)
    {
        color.mul_color(Color {
            r: 0.84,
            g: 0.84,
            b: 0.9,
            a: 1.0,
        });
    }
    color.rgba()
}

/// Fog textures are the existing FogRenderer static/dynamic FBOs, sampled with
/// nearest filtering. World-space geometry receives this same entity transform.
pub struct MinimapFog {
    pub transform: Mat,
    pub world_size: [f32; 2],
    pub uv: [f32; 4],
    pub dynamic_color: Color,
    pub static_fog: bool,
}
pub struct MinimapFrame {
    pub entities: DrawList,
    pub fog: Option<MinimapFog>,
    pub overlays: DrawList,
}
pub struct MinimapDrawContext<'a> {
    pub logic: &'a Logic,
    pub player_team: TeamId,
    pub camera: [f32; 2],
    pub camera_bounds: Rect,
    pub bounds: Rect,
    pub full_view: bool,
    pub ui_scale: f32,
    pub network_active: bool,
    pub show_pings: bool,
    pub mobile: bool,
    pub time: f32,
    pub global_time: f32,
    pub indicators: &'a [Indicator],
    pub spawn_icon: &'a TextureRegion,
    /// Obtained from the canonical MapObjectives.running(), which updates its
    /// dependency-finished cache before the immutable Logic draw borrow.
    pub running_objectives: &'a [usize],
}
impl MinimapRenderer {
    /// `measure` is Fonts.outline GlyphLayout at the supplied font scale;
    /// `draw_marker` is the existing ObjectiveMarker.draw backend, not an icon
    /// substitute. The source determines selection, order and draw channel here.
    pub fn draw_entities(
        &mut self,
        context: &MinimapDrawContext<'_>,
        mut measure: impl FnMut(&str, f32, f32) -> [f32; 2],
        mut draw_marker: impl FnMut(
            &crate::game::objective_markers::ObjectiveMarker,
            i32,
            &mut DrawList,
        ),
    ) -> MinimapFrame {
        let logic = context.logic;
        let world = &logic.world;
        let rules = &logic.state.rules;
        if context.full_view {
            self.units = logic.units.unit_group.copy();
        } else {
            self.update_unit_array(logic, context.camera);
        }
        let rect = self.camera_rect(world, context.camera);
        let mut transform = Mat::new();
        transform.translate(context.bounds.x, context.bounds.y);
        let scale_factor;
        if context.full_view {
            scale_factor = context.bounds.width / world.unit_width();
            transform.scale(scale_factor, context.bounds.height / world.unit_height());
        } else {
            scale_factor = context.bounds.width / rect.width;
            transform.scale(scale_factor, context.bounds.height / rect.height);
            transform.translate(-rect.x, -rect.y);
        }
        transform.translate(TILE_SIZE / 2.0, TILE_SIZE / 2.0);
        let inverse_scale = 1.0 / scale_factor;
        let mut entities = DrawList::new();
        entities.transform = transform;
        for reference in &self.units {
            let unit = logic.units.resolve_ref(world, reference, None);
            let def = &logic.units.unit_types[&unit.type_id];
            if !def.draw_minimap || unit_in_fog(logic, unit, context.player_team) {
                continue;
            }
            let icon = def.ui_icon.as_ref().unwrap();
            let scale = context.ui_scale * TILE_SIZE * 3.0;
            entities.mix = Team::get(unit.team as i32).color;
            entities.mix.a = 1.0;
            entities.sprite(
                &icon.name,
                unit.x,
                unit.y,
                scale,
                scale * icon.height / icon.width,
                unit.rotation - 90.0,
            );
            entities.reset();
        }
        if context.full_view {
            for id in logic.players.player_group.copy() {
                let player = logic.players.player(id);
                let name = player.name.as_deref().unwrap();
                if !player.dead(world, &logic.units) && context.network_active {
                    draw_label(
                        &mut entities,
                        player.x,
                        player.y,
                        name,
                        player.color,
                        inverse_scale,
                        context.ui_scale,
                        true,
                        &mut measure,
                    );
                }
                if player.ping_time > 0.0 && context.show_pings {
                    for (dark, stroke, triangle_radius) in [(true, 9.0, 16.0), (false, 3.0, 10.0)] {
                        entities.color = player.color;
                        if dark {
                            entities.color.mul_color(Color::DARK_GRAY);
                        }
                        entities.stroke = context.ui_scale * inverse_scale * stroke;
                        polygon(
                            &mut entities,
                            player.ping_x,
                            player.ping_y,
                            4,
                            inverse_scale * 12.0,
                            0.0,
                            false,
                        );
                        polygon(
                            &mut entities,
                            player.ping_x,
                            player.ping_y + inverse_scale * 30.0,
                            3,
                            inverse_scale * triangle_radius,
                            -90.0,
                            true,
                        );
                    }
                    if let Some(text) = &player.ping_text {
                        draw_label(
                            &mut entities,
                            player.ping_x,
                            player.ping_y + inverse_scale * 65.0,
                            name,
                            player.color,
                            inverse_scale * 0.7,
                            context.ui_scale,
                            false,
                            &mut measure,
                        );
                        draw_label(
                            &mut entities,
                            player.ping_x,
                            player.ping_y + inverse_scale * 50.0,
                            text,
                            Color::WHITE,
                            inverse_scale,
                            context.ui_scale,
                            false,
                            &mut measure,
                        );
                    } else {
                        draw_label(
                            &mut entities,
                            player.ping_x,
                            player.ping_y + inverse_scale * 50.0,
                            name,
                            player.color,
                            inverse_scale,
                            context.ui_scale,
                            false,
                            &mut measure,
                        );
                    }
                    entities.color = Color::WHITE;
                }
            }
        }
        entities.reset();
        let fog = rules.fog.then(|| {
            if context.full_view {
                let zoom = self.zoom;
                self.set_zoom(99999.0, world);
                self.get_region(world, context.camera);
                self.zoom = zoom;
            }
            MinimapFog {
                transform,
                world_size: [world.unit_width(), world.unit_height()],
                uv: [0.0, 1.0, 1.0, 0.0],
                dynamic_color: Color {
                    a: if rules.dynamic_color.a.is_nan() {
                        0.5
                    } else {
                        rules.dynamic_color.a.max(0.5)
                    },
                    ..rules.dynamic_color
                },
                static_fog: rules.static_fog,
            }
        });
        let mut overlays = DrawList::new();
        overlays.transform = transform;
        if context.full_view {
            self.draw_spawns(context, &mut overlays);
            if !context.mobile {
                overlays.stroke = context.ui_scale * 3.0 * inverse_scale;
                overlays.color = Pal::ACCENT;
                rectangle(&mut overlays, context.camera_bounds);
                overlays.reset();
            }
        }
        let fin = (context.global_time / 30.0) % 1.0;
        let radius = fin * 5.0 + TILE_SIZE - 2.0;
        overlays.stroke = context.ui_scale * ((1.0 - fin) * 4.0 + 0.5);
        for indicator in context.indicators {
            let position = indicator.position();
            let x = (position >> 16) as i16 as f32;
            let y = position as i16 as f32;
            let offset = world.build_at(position).map_or(0.0, |build| {
                world.resolve_block(&build.block).offset / TILE_SIZE
            });
            overlays.color = Color::ORANGE;
            overlays
                .color
                .lerp(Color::SCARLET, (indicator.time() / 70.0).clamp(0.0, 1.0));
            rectangle(
                &mut overlays,
                Rect::new(
                    (x + 0.5 + offset) * TILE_SIZE - radius,
                    (y + 0.5 + offset) * TILE_SIZE - radius,
                    radius * 2.0,
                    radius * 2.0,
                ),
            );
        }
        overlays.reset();
        for index in context.running_objectives {
            let reference = rules.objectives.get_ref(*index as i32).unwrap();
            let objective = reference.borrow();
            for marker in &objective.markers {
                if marker.common.minimap != -1 {
                    draw_marker(marker, 1, &mut overlays);
                }
            }
        }
        for id in &logic.state.markers.map_markers {
            draw_marker(logic.state.markers.get(*id).unwrap(), 1, &mut overlays);
        }
        overlays.reset();
        MinimapFrame {
            entities,
            fog,
            overlays,
        }
    }
    pub fn draw_spawns(&self, context: &MinimapDrawContext<'_>, draw: &mut DrawList) {
        let logic = context.logic;
        let rules = &logic.state.rules;
        if rules.hide_spawns || !logic.state.has_spawns() || !rules.waves {
            return;
        }
        draw.stroke = context.ui_scale * 3.0;
        let color = Team::get(rules.wave_team as i32).color;
        let mut bright = color;
        bright.set_value(1.2);
        draw.color = color;
        draw.color
            .lerp(bright, Mathf::absin(context.time, 16.0, 1.0));
        let radius = rules.drop_zone_radius;
        let curve = Mathf::curve(context.time % 240.0, 120.0, 240.0);
        for position in logic.spawner.get_spawns() {
            let tile = logic.world.tile_at(*position).unwrap();
            let (x, y) = (tile.worldx(), tile.worldy());
            let icon = context.spawn_icon;
            draw.sprite(&icon.name, x, y, icon.width, icon.height, 0.0);
            circle(draw, x, y, radius);
            if curve > 0.0 {
                circle(draw, x, y, radius * (1.0 - (1.0 - curve).powi(3)));
            }
        }
        draw.reset();
    }
}
fn unit_in_fog(logic: &Logic, unit: &Unit, viewer: TeamId) -> bool {
    if unit.team == viewer || !logic.state.rules.fog {
        return false;
    }
    let visible = |x, y| {
        logic.fog.is_visible(
            Some(viewer),
            x,
            y,
            &logic.state.rules,
            logic.state.is_campaign(),
        )
    };
    if unit.hit_size <= 16.0 {
        return !visible(unit.x, unit.y);
    }
    let trns = unit.hit_size / 2.0;
    ![
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ]
    .into_iter()
    .any(|(x, y)| visible(unit.x + x as f32 * trns, unit.y + y as f32 * trns))
}
pub fn draw_label(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    text: &str,
    color: Color,
    scale_factor: f32,
    ui_scale: f32,
    background: bool,
    measure: &mut impl FnMut(&str, f32, f32) -> [f32; 2],
) {
    let scale = 1.0 / 1.25 / ui_scale * scale_factor;
    let [width, height] = measure(text, scale, 90.0 * scale_factor);
    if background {
        let margin = 3.0 * scale_factor;
        draw.color = Color {
            a: 0.2,
            ..Color::BLACK
        };
        draw.rect(
            x - (width + margin) / 2.0,
            y - (height + margin) / 2.0,
            width + margin,
            height + margin,
        );
    }
    draw.color = color;
    let integer_positions = draw.text_integer_positions;
    draw.text_integer_positions = false;
    draw.text(
        text,
        [x - width / 2.0, y + height / 2.0],
        scale,
        0.0,
        align::LEFT,
        FontKind::Outline,
    );
    draw.text_integer_positions = integer_positions;
}
fn polygon(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    sides: usize,
    radius: f32,
    rotation: f32,
    fill: bool,
) {
    if !fill {
        let space = 360.0 / sides as f32;
        let half_step = draw.stroke / 2.0 / Mathf::cos_deg(space / 2.0);
        let inner = radius - half_step;
        let outer = radius + half_step;
        for i in 0..sides {
            let a = space * i as f32 + rotation;
            let (cos, sin) = (Mathf::cos_deg(a), Mathf::sin_deg(a));
            let (cos2, sin2) = (Mathf::cos_deg(a + space), Mathf::sin_deg(a + space));
            draw.quad([
                [x + inner * cos, y + inner * sin],
                [x + inner * cos2, y + inner * sin2],
                [x + outer * cos2, y + outer * sin2],
                [x + outer * cos, y + outer * sin],
            ]);
        }
        return;
    }
    let points: Vec<_> = (0..sides)
        .map(|i| {
            let angle = i as f32 * 360.0 / sides as f32 + rotation;
            [
                x + Mathf::cos_deg(angle) * radius,
                y + Mathf::sin_deg(angle) * radius,
            ]
        })
        .collect();
    draw.push(Primitive::Polygon(points));
}
fn circle(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    // Lines.circleVertices follows the source circlePrecision default (0.4).
    let vertices = 11 + (radius * 0.4) as usize;
    polygon(draw, x, y, vertices, radius, 0.0, false);
}
fn rectangle(draw: &mut DrawList, rect: Rect) {
    let stroke = draw.stroke;
    draw.rect(rect.x, rect.y, rect.width, stroke);
    draw.rect(rect.x, rect.y + rect.height, rect.width, -stroke);
    draw.rect(rect.x + rect.width, rect.y, -stroke, rect.height);
    draw.rect(rect.x, rect.y, stroke, rect.height);
}
