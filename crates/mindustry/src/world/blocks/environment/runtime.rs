// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/SteamVent.java
use super::{
    AirBlock, CharacterOverlay, Cliff, ColoredFloor, ColoredWall, EmptyFloor, Floor, OreBlock,
    OverlayFloor, Prop, RemoveOre, RemoveWall, RuneOverlay, SeaBush, Seaweed, ShallowLiquid,
    SpawnBlock, StaticProp, StaticTree, StaticWall, SteamVent, TallBlock, TiledFloor, TiledWall,
    TreeBlock, WobbleProp,
};
use crate::{
    arc::graphics::Color,
    core::World,
    ctype::ContentRef,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, Definition, Tile, TileRef},
};
use std::{
    cell::{Ref, RefMut},
    collections::BTreeMap,
};

/// One concrete configuration, including its inherited non-Block fields.
/// The inherited Block body is owned only by World.blocks.
#[derive(Debug)]
pub enum EnvironmentBlock {
    Air(AirBlock),
    Floor(Floor),
    EmptyFloor(EmptyFloor),
    OverlayFloor(OverlayFloor),
    OreBlock(OreBlock),
    SpawnBlock(SpawnBlock),
    Prop(Prop),
    StaticProp(StaticProp),
    StaticWall(StaticWall),
    CharacterOverlay(CharacterOverlay),
    RuneOverlay(RuneOverlay),
    Cliff(Cliff),
    RemoveOre(RemoveOre),
    RemoveWall(RemoveWall),
    SeaBush(SeaBush),
    Seaweed(Seaweed),
    StaticTree(StaticTree),
    TallBlock(TallBlock),
    TreeBlock(TreeBlock),
    WobbleProp(WobbleProp),
    ShallowLiquid(ShallowLiquid),
    ColoredFloor(ColoredFloor),
    ColoredWall(ColoredWall),
    TiledFloor(TiledFloor),
    TiledWall(TiledWall),
    SteamVent(SteamVent),
}
impl EnvironmentBlock {
    pub(crate) fn declared_letter_regions(&mut self) -> Option<&mut Vec<String>> {
        match self {
            Self::CharacterOverlay(v) => Some(&mut v.declared_regions),
            Self::RuneOverlay(v) => Some(&mut v.declared_regions),
            _ => None,
        }
    }
    pub fn floor(&self) -> Option<&Floor> {
        Some(match self {
            Self::Air(v) => &v.floor,
            Self::Floor(v) => v,
            Self::EmptyFloor(v) => &v.floor,
            Self::OverlayFloor(v) => &v.floor,
            Self::OreBlock(v) => &v.overlay.floor,
            Self::SpawnBlock(v) => &v.overlay.floor,
            Self::CharacterOverlay(v) => &v.overlay.floor,
            Self::RuneOverlay(v) => &v.overlay.floor,
            Self::RemoveOre(v) => &v.overlay.floor,
            Self::ShallowLiquid(v) => &v.floor,
            Self::ColoredFloor(v) => &v.floor,
            Self::TiledFloor(v) => &v.floor,
            Self::SteamVent(v) => &v.floor,
            _ => return None,
        })
    }
    pub fn floor_mut(&mut self) -> Option<&mut Floor> {
        Some(match self {
            Self::Air(v) => &mut v.floor,
            Self::Floor(v) => v,
            Self::EmptyFloor(v) => &mut v.floor,
            Self::OverlayFloor(v) => &mut v.floor,
            Self::OreBlock(v) => &mut v.overlay.floor,
            Self::SpawnBlock(v) => &mut v.overlay.floor,
            Self::CharacterOverlay(v) => &mut v.overlay.floor,
            Self::RuneOverlay(v) => &mut v.overlay.floor,
            Self::RemoveOre(v) => &mut v.overlay.floor,
            Self::ShallowLiquid(v) => &mut v.floor,
            Self::ColoredFloor(v) => &mut v.floor,
            Self::TiledFloor(v) => &mut v.floor,
            Self::SteamVent(v) => &mut v.floor,
            _ => return None,
        })
    }
    pub fn static_wall(&self) -> Option<&StaticWall> {
        Some(match self {
            Self::StaticWall(v) => v,
            Self::StaticTree(v) => &v.wall,
            Self::ColoredWall(v) => &v.wall,
            Self::TiledWall(v) => &v.wall,
            _ => return None,
        })
    }
    pub fn static_wall_mut(&mut self) -> Option<&mut StaticWall> {
        Some(match self {
            Self::StaticWall(v) => v,
            Self::StaticTree(v) => &mut v.wall,
            Self::ColoredWall(v) => &mut v.wall,
            Self::TiledWall(v) => &mut v.wall,
            _ => return None,
        })
    }
    pub fn visit_resource_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        if let Some(floor) = self.floor() {
            if let Some(status) = &floor.status { visitor(status); }
            if let Some(liquid) = &floor.liquid_drop { visitor(liquid); }
        }
    }
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        if let Some(floor) = self.floor() {
            visitor(&floor.blend_group);
            if let Some(wall) = &floor.wall { visitor(wall); }
            if let Some(decoration) = &floor.decoration {
                visitor(decoration);
            }
        }
        match self {
            Self::ShallowLiquid(v) => {
                if let Some(reference) = &v.liquid_base {
                    visitor(reference);
                }
                if let Some(reference) = &v.floor_base {
                    visitor(reference);
                }
            }
            Self::SteamVent(v) => { if let Some(parent) = &v.parent { visitor(parent); } },
            _ => {}
        }
    }
}

impl World {
    pub fn floor(&self, reference: &ContentRef) -> Option<Ref<'_, Floor>> {
        self.environment.floor(reference)
    }
    pub fn floor_mut(&self, reference: &ContentRef) -> Option<RefMut<'_, Floor>> {
        self.environment.floor_mut(reference)
    }
    pub fn static_wall(&self, reference: &ContentRef) -> Option<Ref<'_, StaticWall>> {
        self.environment.static_wall(reference)
    }
    pub fn static_wall_mut(&self, reference: &ContentRef) -> Option<RefMut<'_, StaticWall>> {
        self.environment.static_wall_mut(reference)
    }
}

pub struct EnvironmentEffect {
    pub effect: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub color: Color,
}
#[derive(Default)]
pub struct EnvironmentRuntime {
    /// Core.bundle.get("wallore") for deferred OreBlock.init, also used by map content.
    pub(crate) wall_ore_suffix: Option<String>,
    pub definitions: BTreeMap<u64, Definition<EnvironmentBlock>>,
    pub recache_tiles: std::cell::RefCell<Vec<crate::TilePosition>>,
}
impl EnvironmentRuntime {
    pub(crate) fn is_glyph_overlay(&self, reference: &ContentRef) -> bool {
        self.definitions.get(&reference.object_id()).is_some_and(|definition| {
            matches!(&*definition.borrow(), EnvironmentBlock::CharacterOverlay(_) | EnvironmentBlock::RuneOverlay(_))
        })
    }
    pub fn floor(&self, reference: &ContentRef) -> Option<Ref<'_, Floor>> {
        let definition = self.definitions.get(&reference.object_id())?;
        Ref::filter_map(definition.borrow(), EnvironmentBlock::floor).ok()
    }
    pub fn floor_mut(&self, reference: &ContentRef) -> Option<RefMut<'_, Floor>> {
        let definition = self.definitions.get(&reference.object_id())?;
        RefMut::filter_map(definition.borrow_mut(), EnvironmentBlock::floor_mut).ok()
    }
    pub fn static_wall(&self, reference: &ContentRef) -> Option<Ref<'_, StaticWall>> {
        let definition = self.definitions.get(&reference.object_id())?;
        Ref::filter_map(definition.borrow(), EnvironmentBlock::static_wall).ok()
    }
    pub fn static_wall_mut(&self, reference: &ContentRef) -> Option<RefMut<'_, StaticWall>> {
        let definition = self.definitions.get(&reference.object_id())?;
        RefMut::filter_map(definition.borrow_mut(), EnvironmentBlock::static_wall_mut).ok()
    }
    pub fn take_recache_tiles(&self) -> Vec<crate::TilePosition> {
        std::mem::take(&mut *self.recache_tiles.borrow_mut())
    }
    pub fn floor_changed_render(&self, world: &World, x: i32, y: i32, headless: bool) {
        let tile = world.tiles.getn(x, y);
        if let Some(definition) = self.definitions.get(&tile.floor.object_id()) {
            if let EnvironmentBlock::TiledFloor(config) = &*definition.borrow() {
                config.floor_changed(world.resolve_block(&tile.floor), world, tile, headless);
            }
        }
    }
    pub fn block_changed_render(&self, world: &World, x: i32, y: i32, headless: bool) {
        self.tiled_wall_changed(world, world.tiles.getn(x, y), headless);
    }
    pub(crate) fn tiled_wall_changed(&self, world: &World, tile: &Tile, headless: bool) {
        if let Some(definition) = self.definitions.get(&tile.block.object_id()) {
            if let EnvironmentBlock::TiledWall(config) = &*definition.borrow() {
                config.block_changed(world.resolve_block(&tile.block), world, tile, headless);
            }
        }
    }
    pub fn draw_floor_main(
        &self,
        world: &World,
        block: &Block,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(definition) = self.definitions.get(&block.reference().object_id()) else {
            return false;
        };
        match &*definition.borrow() {
            // SteamVent.parent can call Floor.drawMain directly.
            EnvironmentBlock::Air(air) => {
                let region = regions.region(air.variant_region(tile));
                crate::world::draw::sprite(draw, &region, tile.worldx(), tile.worldy(), 0.0);
                draw.color.a = 1.0;
            }
            EnvironmentBlock::TiledFloor(config) => {
                config.draw_main(block, world, tile, regions, draw)
            }
            EnvironmentBlock::SteamVent(config) => {
                config.draw_main(block, world, tile, regions, draw)
            }
            _ => return false,
        }
        true
    }
    pub fn should_index(&self, world: &World, tile: &Tile, floor: &ContentRef) -> bool {
        let Some(definition) = self.definitions.get(&floor.object_id()) else {
            return true;
        };
        match &*definition.borrow() {
            EnvironmentBlock::SteamVent(config) => {
                config.should_index(floor, &world.tiles, tile.x as i32, tile.y as i32)
            }
            _ => true,
        }
    }
    pub fn update_render(&self, world: &World, tile: &Tile, floor: &ContentRef) -> bool {
        let Some(definition) = self.definitions.get(&floor.object_id()) else {
            return false;
        };
        match &*definition.borrow() {
            EnvironmentBlock::SteamVent(config) => {
                config.update_render(floor, &world.tiles, tile.x as i32, tile.y as i32)
            }
            _ => false,
        }
    }
    /// floor is the original UpdateRenderState reference, not the Tile's current floor.
    pub fn render_update(
        &self,
        world: &World,
        tile: &Tile,
        floor: &ContentRef,
        data: &mut f32,
        delta: f32,
    ) -> Option<EnvironmentEffect> {
        let definition = self.definitions.get(&floor.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::SteamVent(config) => config
                .render_update(
                    &world.block_ref(crate::content::Blocks::AIR),
                    &world.tiles,
                    tile.x as i32,
                    tile.y as i32,
                    data,
                    delta,
                )
                .map(|(x, y)| EnvironmentEffect {
                    effect: config.effect.clone(),
                    x,
                    y,
                    rotation: 0.0,
                    color: config.effect_color,
                }),
            _ => None,
        }
    }
    pub fn floor_changed(world: &mut World, x: i32, y: i32, headless: bool) {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::floor_changed_on_tile(world, &tile, headless);
    }
    pub fn floor_changed_on_tile(world: &mut World, tile: &TileRef, headless: bool) {
        let floor = world.resolve_tile(tile).floor.clone();
        Self::floor_changed_content_on_tile(world, &floor, tile, headless);
    }
    /// Floor.floorChanged is invoked on the receiver captured at the source
    /// call site; EditorTile's overlay override invokes its overlay argument.
    pub fn floor_changed_content_on_tile(
        world: &mut World, floor: &ContentRef, tile: &TileRef, headless: bool,
    ) {
        let Some(definition) = world.environment.definitions.get(&floor.object_id()).cloned() else {
            return;
        };
        match &*definition.borrow() {
            EnvironmentBlock::ColoredFloor(config) => config.floor_changed(world.resolve_tile_mut(tile)),
            EnvironmentBlock::TiledFloor(config) => config.floor_changed(
                world.resolve_block(floor), world, world.resolve_tile(tile), headless,
            ),
            _ => {},
        }
    }
    pub fn block_changed(world: &mut World, x: i32, y: i32) {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::block_changed_on_tile(world, &tile);
    }
    pub fn block_changed_on_tile(world: &mut World, tile: &TileRef) {
        let block = world.resolve_tile(tile).block.clone();
        let Some(definition) = world
            .environment
            .definitions
            .get(&block.object_id())
            .cloned()
        else {
            return;
        };
        if let EnvironmentBlock::ColoredWall(config) = &*definition.borrow() {
            config.block_changed(world.resolve_tile_mut(tile));
        }
    }
    pub fn is_darkened(&self, tile: &Tile) -> Option<bool> {
        let definition = self.definitions.get(&tile.block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::ColoredWall(config) => Some(config.is_darkened(tile)),
            _ => None,
        }
    }
    pub fn minimap_color(&self, tile: &Tile, block: &ContentRef) -> Option<i32> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::ColoredFloor(config) => Some(config.minimap_color(tile)),
            EnvironmentBlock::ColoredWall(config) => Some(config.minimap_color(tile)),
            _ => None,
        }
    }
    pub fn check_floor_autotile_same(
        &self,
        world: &World,
        block: &Block,
        tile: &Tile,
        other: Option<&Tile>,
    ) -> Option<bool> {
        let definition = self.definitions.get(&block.reference().object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::ColoredFloor(config) => {
                Some(config.check_autotile_same(block, world, tile, other))
            }
            _ => None,
        }
    }
    pub fn check_wall_autotile_same(
        &self,
        block: &ContentRef,
        tile: &Tile,
        other: Option<&Tile>,
    ) -> Option<bool> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::ColoredWall(config) => {
                Some(config.check_autotile_same(block, tile, other))
            }
            _ => None,
        }
    }
    pub fn editor_picked(world: &mut World, position: crate::TilePosition, block: &ContentRef) {
        let Some(definition) = world
            .environment
            .definitions
            .get(&block.object_id())
            .cloned()
        else {
            return;
        };
        let tile = world.tiles.getp(position).unwrap();
        let base = world.blocks.resolve_mut(block);
        match &mut *definition.borrow_mut() {
            EnvironmentBlock::ColoredFloor(config) => config.editor_picked(base, tile),
            EnvironmentBlock::ColoredWall(config) => config.editor_picked(base, tile),
            EnvironmentBlock::CharacterOverlay(config) => config.editor_picked(base, tile),
            EnvironmentBlock::RuneOverlay(config) => config.editor_picked(base, tile),
            _ => {}
        }
    }
    pub fn draws_own_shadow(&self, block: &ContentRef) -> bool {
        self.definitions
            .get(&block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    EnvironmentBlock::TreeBlock(_) | EnvironmentBlock::TallBlock(_)
                )
            })
    }
    pub fn draw(
        &self,
        world: &World,
        tile: &Tile,
        reference: &ContentRef,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(definition) = self.definitions.get(&reference.object_id()) else {
            return false;
        };
        let block = world.resolve_block(reference);
        match &*definition.borrow() {
            EnvironmentBlock::Air(_) => {}
            EnvironmentBlock::SpawnBlock(spawn) => {
                if spawn.draw_in_context(tile.is_editor_tile()) {
                    spawn.overlay.draw_base(block, tile, regions, draw);
                }
            }
            EnvironmentBlock::RemoveOre(remove) => remove.overlay.draw_base(block, tile, regions, draw),
            EnvironmentBlock::OverlayFloor(overlay) => overlay.draw_base(block, tile, regions, draw),
            EnvironmentBlock::OreBlock(ore) => ore.overlay.draw_base(block, tile, regions, draw),
            EnvironmentBlock::Prop(value) => value.draw_base(block, tile, regions, draw),
            EnvironmentBlock::StaticProp(value) => value.prop.draw_base(block, tile, regions, draw),
            EnvironmentBlock::CharacterOverlay(value) => value.draw_base(tile, regions, draw),
            EnvironmentBlock::RuneOverlay(value) => value.draw_base(block, tile, regions, draw),
            EnvironmentBlock::Cliff(value) => value.draw_base(
                block,
                tile,
                world.resolve_block(&tile.floor).map_color,
                regions,
                draw,
            ),
            EnvironmentBlock::SeaBush(value) => {
                value.draw_base(block, tile, world.time, regions, draw)
            }
            EnvironmentBlock::Seaweed(value) => {
                value.draw_base(block, tile, world.time, regions, draw)
            }
            EnvironmentBlock::StaticTree(value) => {
                value.draw_base(block, world, tile, regions, draw)
            }
            EnvironmentBlock::TallBlock(value) => value.draw_base(block, tile, regions, draw),
            EnvironmentBlock::TreeBlock(value) => {
                value.draw_base(block, tile, world.time, regions, draw)
            }
            EnvironmentBlock::WobbleProp(value) => {
                value.draw_base(block, tile, world.time, regions, draw)
            }
            EnvironmentBlock::TiledWall(value) => {
                value.draw_base(block, world, tile, regions, draw)
            }
            EnvironmentBlock::ColoredWall(value) => {
                draw.color = Color::rgba8888((tile.extra_data | 0xff) as u32);
                crate::graphics::block_renderer::BlockRenderer::draw_static_wall(
                    world,
                    block,
                    &value.wall,
                    tile,
                    regions,
                    draw,
                );
                draw.color = Color::WHITE;
            }
            EnvironmentBlock::ColoredFloor(value) => {
                draw.color = Color::rgba8888((tile.extra_data | 0xff) as u32);
                if !value.draw_smooth(block, world, tile, regions, draw) {
                    crate::graphics::floor_renderer::FloorRenderer::draw_base_inherited(
                        world,
                        block,
                        &value.floor,
                        tile,
                        regions,
                        draw,
                    );
                }
                draw.color = Color::WHITE;
            }
            _ => return false,
        }
        true
    }
    pub fn get_config(&self, tile: &Tile, block: &ContentRef) -> Option<i32> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::CharacterOverlay(v) => Some(v.get_config(tile)),
            EnvironmentBlock::RuneOverlay(v) => Some(v.get_config(tile)),
            EnvironmentBlock::ColoredFloor(v) => Some(v.get_config(tile)),
            EnvironmentBlock::ColoredWall(v) => Some(v.get_config(tile)),
            _ => None,
        }
    }
    pub fn place_ended(
        world: &mut World,
        x: i32,
        y: i32,
        block: &ContentRef,
        rotation: i32,
        config: Option<i32>,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::place_ended_ref(
            world, block, &tile, rotation, config, combat, access, frame, None,
        )?;
        Ok(())
    }
    pub fn place_ended_ref(
        world: &mut World,
        block: &ContentRef,
        tile: &TileRef,
        rotation: i32,
        config: Option<i32>,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<bool> {
        let Some(definition) = world
            .environment
            .definitions
            .get(&block.object_id())
            .cloned()
        else {
            return Ok(false);
        };
        let operation = {
            let definition = definition.borrow();
            match &*definition {
                EnvironmentBlock::CharacterOverlay(v) => {
                    v.place_ended(world.resolve_tile_mut(tile), rotation, config);
                    0
                }
                EnvironmentBlock::RuneOverlay(v) => {
                    v.place_ended(world.resolve_tile_mut(tile), config);
                    0
                }
                EnvironmentBlock::ColoredFloor(v) => {
                    v.place_ended(world.resolve_tile_mut(tile), config);
                    0
                }
                EnvironmentBlock::ColoredWall(v) => {
                    v.place_ended(world.resolve_tile_mut(tile), config);
                    0
                }
                EnvironmentBlock::RemoveOre(_) => 1,
                EnvironmentBlock::RemoveWall(_) => 2,
                _ => 0,
            }
        };
        // Release the actual config borrow before callbacks can reach the same object.
        match operation {
            1 => RemoveOre::place_ended_on_tile(world, tile, access, combat, frame, detached_unit)?,
            2 => {
                RemoveWall::place_ended_on_tile(world, tile, combat, access, frame, detached_unit)?
            }
            _ => {}
        }
        Ok(true)
    }
    pub fn can_place_on(&self, world: &World, tile: &Tile, block: &ContentRef) -> Option<bool> {
        let definition = self.definitions.get(&block.object_id())?;
        match &*definition.borrow() {
            EnvironmentBlock::SpawnBlock(v) => Some(v.overlay.can_place_on(world.resolve_block(&tile.block).solid)),
            EnvironmentBlock::OverlayFloor(v) => Some(v.can_place_on(world.resolve_block(&tile.block).solid)),
            EnvironmentBlock::OreBlock(v) => Some(v.overlay.can_place_on(world.resolve_block(&tile.block).solid)),
            EnvironmentBlock::CharacterOverlay(v) => Some(
                v.overlay
                    .can_place_on(world.resolve_block(&tile.block).solid),
            ),
            EnvironmentBlock::RuneOverlay(v) => Some(
                v.overlay
                    .can_place_on(world.resolve_block(&tile.block).solid),
            ),
            EnvironmentBlock::RemoveOre(v) => {
                Some(v.can_place_on(tile, &world.block_ref(crate::content::Blocks::AIR)))
            }
            EnvironmentBlock::RemoveWall(v) => {
                Some(v.can_place_on(tile, &world.block_ref(crate::content::Blocks::AIR)))
            }
            _ => None,
        }
    }
}
