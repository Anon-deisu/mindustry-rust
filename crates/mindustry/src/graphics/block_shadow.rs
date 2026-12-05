// Source: core/src/mindustry/graphics/BlockRenderer.java
//! Original tile-resolution shadow and darkness framebuffer work. Event entries
//! retain TileRef identity and are read when their sorted draw callback executes.
use crate::{
    TeamId,
    arc::{graphics::Color, math::geom::Rect, structs::IntMap},
    core::World,
    entities::UnitWorld,
    game::Rules,
    graphics::Viewport,
    world::{Building, TileRef, TILE_SIZE},
};
use std::{io, rc::Rc};

/// The actual client framebuffer allocation; the headless branch never calls it.
pub trait BlockMaskBackend {
    fn update(&self, update: &BlockMaskUpdate) -> io::Result<()>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockMaskKind {
    Shadows,
    Darkness,
}

pub struct BlockMaskUpdate {
    pub kind: BlockMaskKind,
    pub size: [u32; 2],
    pub clear: Option<Color>,
    pub rects: Vec<BlockMaskRect>,
}

/// The exact Fill.crect geometry written to a tile-resolution mask.
/// Original Fill.rect(tile.x + 0.5, tile.y + 0.5, 1, 1) has the same bounds.
pub struct BlockMaskRect {
    pub bounds: [f32; 4],
    pub color: Color,
}
impl BlockMaskRect {
    fn new(x: f32, y: f32, width: f32, height: f32, color: Color) -> Self {
        Self { bounds: [x, y, width, height], color }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BlockMaskQuad {
    pub center: [f32; 2],
    pub size: [f32; 2],
    /// Bottom-left to top-right UVs. This is the flipped FrameBuffer region,
    /// not an atlas sprite's top-left pixel convention.
    pub uv: [f32; 4],
}

#[derive(Default)]
pub struct BlockShadows {
    width: i32,
    height: i32,
    had_map_limit: bool,
    shadow_events: Vec<Option<TileRef>>,
    // IntMap<()> retains Arc's integer-table iteration and zero-key semantics.
    dark_events: IntMap<()>,
    initial_shadows: Option<BlockMaskUpdate>,
    backend: Option<Rc<dyn BlockMaskBackend>>,
}

impl BlockShadows {
    pub const BLEND_SHADOW_COLOR: Color = Color::new(1.0 - 0.71, 1.0 - 0.71, 1.0 - 0.71, 1.0);
    pub const DARK_RADIUS: i32 = 4;

    pub fn attach_backend(&mut self, backend: Rc<dyn BlockMaskBackend>) {
        self.backend = Some(backend);
    }

    /// The darkness part of the original WorldLoad reload, used while the
    /// separately ported shadow/cache renderers retain their own load path.
    pub fn reload_darkness(
        &mut self,
        world: &World,
        rules: &Rules,
        darkness: impl Fn(&World, i32, i32) -> f32,
    ) -> io::Result<()> {
        self.had_map_limit = rules.limit_map_area;
        self.width = world.width();
        self.height = world.height();
        self.update_darkness(world, rules, darkness)
    }

    pub fn begin_reload(&mut self, width: i32, height: i32, rules: &Rules) {
        self.width = width;
        self.height = height;
        self.shadow_events.clear();
        self.had_map_limit = rules.limit_map_area;
        self.initial_shadows = Some(self.update(BlockMaskKind::Shadows, Some(Color::WHITE), Vec::new()));
    }

    /// Called after this exact tile's recordIndex and updateRender checks.
    pub fn reload_tile(
        &mut self, world: &mut World, units: &mut UnitWorld,
        rules: &Rules, player_team: TeamId, reference: &TileRef,
    ) {
        let building = world.resolve_tile(reference).build.clone();
        if let Some(building) = building.as_ref() {
            let build = world.resolve_building_ref_mut(units, building, None);
            if build.team == player_team || !rules.fog
                || build.visible_flags & 1i64.wrapping_shl(player_team as u32) != 0
            { build.was_visible = true; }
        }
        let tile = world.resolve_tile(reference);
        if world.resolve_block(&tile.block).has_shadow
            && building.as_ref().is_none_or(|building| world.resolve_building_ref(units, building, None).was_visible)
        {
            self.initial_shadows.as_mut().unwrap().rects.push(BlockMaskRect::new(
                tile.x as f32, tile.y as f32, 1.0, 1.0, batch_color(Self::BLEND_SHADOW_COLOR),
            ));
        }
    }

    pub fn reload(
        &mut self, world: &mut World, units: &mut UnitWorld,
        rules: &Rules, player_team: TeamId,
        darkness: impl Fn(&World, i32, i32) -> f32,
    ) -> io::Result<()> {
        self.begin_reload(world.width(), world.height(), rules);
        let tiles: Vec<_> = world.tiles.iter().map(|tile| tile.object_ref()).collect();
        for tile in tiles { self.reload_tile(world, units, rules, player_team, &tile); }
        self.finish_reload_shadows()?;
        self.update_darkness(world, rules, darkness)
    }

    /// Original reload's Draw.flush, after the last original tile callback.
    pub fn finish_reload_shadows(&mut self) -> io::Result<()> {
        let update = self.initial_shadows.take().unwrap();
        self.backend.as_ref().unwrap().update(&update)
    }

    pub fn update_shadows(
        &mut self,
        world: &World,
        units: &UnitWorld,
        ignore_buildings: bool,
        ignore_terrain: bool,
    ) -> io::Result<()> {
        self.width = world.width();
        self.height = world.height();
        let mut rects = Vec::new();
        for tile in &world.tiles {
            let block = world.resolve_block(&tile.block);
            if block.has_shadow
                && tile.build.as_ref().is_none_or(|building| {
                    world.resolve_building_ref(units, building, None).was_visible
                })
                && !(ignore_buildings && !block.is_static())
                && !(ignore_terrain && block.is_static())
            {
                rects.push(BlockMaskRect::new(
                    tile.x as f32, tile.y as f32, 1.0, 1.0, batch_color(Self::BLEND_SHADOW_COLOR),
                ));
            }
        }
        let update = self.update(BlockMaskKind::Shadows, Some(Color::WHITE), rects);
        self.backend.as_ref().unwrap().update(&update)
    }

    pub fn update_darkness(
        &mut self,
        world: &World,
        rules: &Rules,
        darkness: impl Fn(&World, i32, i32) -> f32,
    ) -> io::Result<()> {
        self.dark_events.clear();
        self.width = world.width();
        self.height = world.height();
        let mut rects = Vec::new();
        if rules.limit_map_area {
            rects.push(BlockMaskRect::new(
                rules.limit_x as f32,
                rules.limit_y as f32,
                rules.limit_width as f32,
                rules.limit_height as f32,
                Color::WHITE,
            ));
        }
        let area = Rect::new(
            rules.limit_x as f32,
            rules.limit_y as f32,
            (rules.limit_width - 1) as f32,
            (rules.limit_height - 1) as f32,
        );
        for tile in &world.tiles {
            if rules.limit_map_area && !area.contains(tile.x as f32, tile.y as f32) {
                continue;
            }
            let value = darkness(world, tile.x as i32, tile.y as i32);
            if value > 0.0 {
                let value = 1.0 - ((value + 0.5) / 4.0).min(1.0);
                rects.push(BlockMaskRect::new(
                    tile.x as f32, tile.y as f32, 1.0, 1.0,
                    batch_color(Color::new(value, value, value, 1.0)),
                ));
            }
        }
        let update = self.update(
            BlockMaskKind::Darkness,
            Some(if rules.limit_map_area { Color::BLACK } else { Color::WHITE }),
            rects,
        );
        // Renderer.updateAllDarkness is synchronous: the real framebuffer is
        // updated before minimap.updateAll and before checkMapArea returns.
        self.backend.as_ref().unwrap().update(&update)
    }

    /// Returns whether the caller must execute the original minimap.updateAll.
    pub fn new_game(
        &mut self,
        world: &World,
        rules: &Rules,
        darkness: impl Fn(&World, i32, i32) -> f32,
    ) -> io::Result<bool> {
        if self.had_map_limit && !rules.limit_map_area {
            self.update_darkness(world, rules, darkness)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn update_shadow_tile(&mut self, tile: Option<TileRef>) {
        self.shadow_events.push(tile);
    }

    pub fn update_shadow(&mut self, world: &World, build: &Building) {
        let Some(tile) = build.tile_ref_opt() else { return; };
        let block = world.resolve_block(&build.block);
        for x in 0..block.size {
            for y in 0..block.size {
                self.shadow_events.push(
                    world.tile(x + tile.x() + block.size_offset, y + tile.y() + block.size_offset)
                        .map(|tile| tile.object_ref()),
                );
            }
        }
    }

    /// The callback performs the original floor.recacheTile then minimap.updatePixel.
    pub fn recache_wall(&mut self, world: &World, tile: &TileRef, mut recache: impl FnMut(TileRef)) {
        for x in tile.x() - Self::DARK_RADIUS..=tile.x() + Self::DARK_RADIUS {
            for y in tile.y() - Self::DARK_RADIUS..=tile.y() + Self::DARK_RADIUS {
                if let Some(other) = world.tile(x, y) {
                    self.dark_events.insert(other.pos(), ());
                    recache(other.object_ref());
                }
            }
        }
    }

    pub fn check_changes(&self, world: &mut World) {
        for position in self.dark_events.keys() {
            let Some(tile) = world.tile_at(*position) else { continue; };
            if world.resolve_block(&tile.block).fills_tile {
                let reference = tile.object_ref();
                let darkness = world.wall_darkness(tile);
                world.resolve_tile_mut(&reference).data = darkness;
            }
        }
    }

    /// Call in the original Layer.block - 1 draw callback. In particular, do
    /// not pre-read event colors while producing the frame's command stream.
    pub fn prepare_shadows(
        &mut self,
        world: &World,
        units: &UnitWorld,
        rules: &Rules,
        ignore_buildings: bool,
        ignore_terrain: bool,
    ) -> Vec<BlockMaskUpdate> {
        let mut updates: Vec<_> = self.initial_shadows.take().into_iter().collect();
        if !self.shadow_events.is_empty() {
            let mut rects = Vec::new();
            for reference in &self.shadow_events {
                let Some(reference) = reference else { continue; };
                let tile = world.resolve_tile(reference);
                let block = world.resolve_block(&tile.block);
                let hidden = rules.fog && tile.build.as_ref().is_some_and(|building| {
                    !world.resolve_building_ref(units, building, None).was_visible
                });
                let color = batch_color(if !block.has_shadow
                    || hidden
                    || (ignore_buildings && !block.is_static())
                    || (ignore_terrain && block.is_static())
                {
                    Color::WHITE
                } else {
                    Self::BLEND_SHADOW_COLOR
                });
                rects.push(BlockMaskRect::new(tile.x as f32, tile.y as f32, 1.0, 1.0, color));
            }
            updates.push(self.update(BlockMaskKind::Shadows, None, rects));
            self.shadow_events.clear();
        }
        updates
    }

    /// Call in the original Layer.darkness draw callback.
    pub fn prepare_darkness(
        &mut self,
        world: &World,
        darkness: impl Fn(&World, i32, i32) -> f32,
    ) -> Vec<BlockMaskUpdate> {
        let mut updates = Vec::new();
        if !self.dark_events.is_empty() {
            let mut rects = Vec::new();
            for position in self.dark_events.keys() {
                let Some(tile) = world.tile_at(*position) else { continue; };
                let value = darkness(world, tile.x as i32, tile.y as i32);
                let value = if value <= 0.0 { 1.0 } else { 1.0 - ((value + 0.5) / 4.0).min(1.0) };
                rects.push(BlockMaskRect::new(
                    tile.x as f32, tile.y as f32, 1.0, 1.0,
                    batch_color(Color::new(value, value, value, 1.0)),
                ));
            }
            updates.push(self.update(BlockMaskKind::Darkness, None, rects));
            self.dark_events.clear();
        }
        updates
    }

    pub fn quad(&self, camera: Viewport) -> BlockMaskQuad {
        let x = camera.x + TILE_SIZE / 2.0;
        let y = camera.y + TILE_SIZE / 2.0;
        BlockMaskQuad {
            center: [camera.x, camera.y],
            size: [camera.width, camera.height],
            uv: [
                (x - camera.width / 2.0) / (self.width as f32 * TILE_SIZE),
                (y - camera.height / 2.0) / (self.height as f32 * TILE_SIZE),
                (x + camera.width / 2.0) / (self.width as f32 * TILE_SIZE),
                (y + camera.height / 2.0) / (self.height as f32 * TILE_SIZE),
            ],
        }
    }

    fn update(&self, kind: BlockMaskKind, clear: Option<Color>, rects: Vec<BlockMaskRect>) -> BlockMaskUpdate {
        BlockMaskUpdate { kind, size: [self.width as u32, self.height as u32], clear, rects }
    }
}

/// SpriteBatch packs RGB to bytes before its shader normalizes them; its default
/// vertex shader restores the packed alpha by 255/254. The native generic batch
/// accepts float colors, so perform that original conversion for these masks.
fn batch_color(color: Color) -> Color {
    let mut packed = Color::CLEAR;
    packed.set_abgr8888(color.to_float_bits());
    packed
}
