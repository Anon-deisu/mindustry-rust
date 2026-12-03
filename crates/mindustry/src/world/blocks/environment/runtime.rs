// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/SteamVent.java
use super::{
    CharacterOverlay, Cliff, ColoredFloor, ColoredWall, RemoveOre, RemoveWall, RuneOverlay,
    SeaBush, Seaweed, ShallowLiquid, StaticTree, SteamVent, TallBlock, TiledFloor, TiledWall,
    TreeBlock, WobbleProp,
};
use crate::{
    arc::graphics::Color,
    core::World,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, Tile},
    ContentId,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum EnvironmentBlock {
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
    pub fn block(&self) -> &Block {
        match self {
            Self::CharacterOverlay(value) => &value.overlay.floor.block,
            Self::RuneOverlay(value) => &value.overlay.floor.block,
            Self::Cliff(value) => &value.block,
            Self::RemoveOre(value) => &value.overlay.floor.block,
            Self::RemoveWall(value) => &value.block,
            Self::SeaBush(value) => &value.prop.block,
            Self::Seaweed(value) => &value.prop.block,
            Self::StaticTree(value) => &value.wall.prop.block,
            Self::TallBlock(value) => &value.block,
            Self::TreeBlock(value) => &value.block,
            Self::WobbleProp(value) => &value.prop.block,
            Self::ShallowLiquid(value) => &value.floor.block,
            Self::ColoredFloor(value) => &value.floor.block,
            Self::ColoredWall(value) => &value.wall.prop.block,
            Self::TiledFloor(value) => &value.floor.block,
            Self::TiledWall(value) => &value.wall.prop.block,
            Self::SteamVent(value) => &value.floor.block,
        }
    }
}

/// A Floor.renderUpdate effect.at call, consumed by the canonical client EffectSystem.
pub struct EnvironmentEffect {
    pub effect: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub color: Color,
}
#[derive(Default)]
pub struct EnvironmentRuntime {
    pub definitions: BTreeMap<ContentId, EnvironmentBlock>,
    /// Original Core.app.post floor.recacheTile requests, in enqueue order.
    pub recache_tiles: std::cell::RefCell<Vec<crate::TilePosition>>,
}
impl EnvironmentRuntime {
    pub fn take_recache_tiles(&self) -> Vec<crate::TilePosition> {
        std::mem::take(&mut *self.recache_tiles.borrow_mut())
    }
    pub fn floor_changed_render(&self, world: &World, x: i32, y: i32, headless: bool) {
        let tile = world.tiles.getn(x, y);
        if let Some(EnvironmentBlock::TiledFloor(config)) = self.definitions.get(&tile.floor) {
            config.floor_changed(world, tile, headless);
        }
    }
    pub fn block_changed_render(&self, world: &World, x: i32, y: i32, headless: bool) {
        let tile = world.tiles.getn(x, y);
        if let Some(EnvironmentBlock::TiledWall(config)) = self.definitions.get(&tile.block) {
            config.block_changed(world, tile, headless);
        }
    }
    pub fn draw_floor_main(
        &self,
        world: &World,
        floor: &super::Floor,
        tile: &Tile,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        match self.definitions.get(&floor.block.id) {
            Some(EnvironmentBlock::TiledFloor(config)) => {
                config.draw_main(world, tile, regions, draw);
                true
            }
            Some(EnvironmentBlock::SteamVent(config)) => {
                config.draw_main(world, tile, regions, draw);
                true
            }
            _ => false,
        }
    }

    pub fn should_index(&self, world: &World, tile: &Tile, floor: ContentId) -> bool {
        match self.definitions.get(&floor) {
            Some(EnvironmentBlock::SteamVent(config)) => {
                config.should_index(&world.tiles, tile.x as i32, tile.y as i32)
            }
            _ => true,
        }
    }

    pub fn update_render(&self, world: &World, tile: &Tile, floor: ContentId) -> bool {
        match self.definitions.get(&floor) {
            Some(EnvironmentBlock::SteamVent(config)) => {
                config.update_render(&world.tiles, tile.x as i32, tile.y as i32)
            }
            _ => false,
        }
    }

    /// The floor argument is UpdateRenderState.floor, not the tile's possibly changed current floor.
    pub fn render_update(
        &self,
        world: &World,
        tile: &Tile,
        floor: ContentId,
        data: &mut f32,
        delta: f32,
    ) -> Option<EnvironmentEffect> {
        match self.definitions.get(&floor) {
            Some(EnvironmentBlock::SteamVent(config)) => config
                .render_update(&world.tiles, tile.x as i32, tile.y as i32, data, delta)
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
    pub fn floor_changed(world: &mut World, x: i32, y: i32) {
        let block = world.tiles.getn(x, y).floor;
        if let Some(EnvironmentBlock::ColoredFloor(config)) =
            world.environment.definitions.get(&block)
        {
            config.floor_changed(world.tiles.getn_mut(x, y));
        }
    }
    pub fn block_changed(world: &mut World, x: i32, y: i32) {
        let block = world.tiles.getn(x, y).block;
        if let Some(EnvironmentBlock::ColoredWall(config)) =
            world.environment.definitions.get(&block)
        {
            config.block_changed(world.tiles.getn_mut(x, y));
        }
    }
    pub fn is_darkened(&self, tile: &Tile) -> Option<bool> {
        match self.definitions.get(&tile.block)? {
            EnvironmentBlock::ColoredWall(config) => Some(config.is_darkened(tile)),
            _ => None,
        }
    }
    pub fn minimap_color(&self, tile: &Tile, block: ContentId) -> Option<i32> {
        match self.definitions.get(&block)? {
            EnvironmentBlock::ColoredFloor(config) => Some(config.minimap_color(tile)),
            EnvironmentBlock::ColoredWall(config) => Some(config.minimap_color(tile)),
            _ => None,
        }
    }
    pub fn check_floor_autotile_same(
        &self,
        world: &World,
        floor: &super::Floor,
        tile: &Tile,
        other: Option<&Tile>,
    ) -> Option<bool> {
        match self.definitions.get(&floor.block.id)? {
            EnvironmentBlock::ColoredFloor(config) => {
                Some(config.check_autotile_same(world, tile, other))
            }
            _ => None,
        }
    }
    pub fn check_wall_autotile_same(
        &self,
        block: ContentId,
        tile: &Tile,
        other: Option<&Tile>,
    ) -> Option<bool> {
        match self.definitions.get(&block)? {
            EnvironmentBlock::ColoredWall(config) => Some(config.check_autotile_same(tile, other)),
            _ => None,
        }
    }
    pub fn editor_picked(world: &mut World, position: crate::TilePosition, block: ContentId) {
        let tile = world.tiles.getp(position).unwrap();
        let Some(definition) = world.environment.definitions.get_mut(&block) else {
            return;
        };
        match definition {
            EnvironmentBlock::ColoredFloor(config) => config.editor_picked(tile),
            EnvironmentBlock::ColoredWall(config) => config.editor_picked(tile),
            _ => return,
        }
        world.blocks[block as usize].last_config = definition.block().last_config.clone();
    }
    pub fn draws_own_shadow(&self, block: ContentId) -> bool {
        matches!(
            self.definitions.get(&block),
            Some(EnvironmentBlock::TreeBlock(_) | EnvironmentBlock::TallBlock(_))
        )
    }
    pub fn refresh_block_base(world: &mut World, id: ContentId) {
        let block = &world.blocks[id as usize];
        if let Some(floor) = world.floors.get_mut(&id) {
            floor.block = block.clone();
        }
        if let Some(wall) = world.static_walls.get_mut(&id) {
            wall.prop.block = block.clone();
        }
        if let Some(definition) = world.environment.definitions.get_mut(&id) {
            let target = match definition {
                EnvironmentBlock::CharacterOverlay(value) => &mut value.overlay.floor.block,
                EnvironmentBlock::RuneOverlay(value) => &mut value.overlay.floor.block,
                EnvironmentBlock::Cliff(value) => &mut value.block,
                EnvironmentBlock::RemoveOre(value) => &mut value.overlay.floor.block,
                EnvironmentBlock::RemoveWall(value) => &mut value.block,
                EnvironmentBlock::SeaBush(value) => &mut value.prop.block,
                EnvironmentBlock::Seaweed(value) => &mut value.prop.block,
                EnvironmentBlock::StaticTree(value) => &mut value.wall.prop.block,
                EnvironmentBlock::TallBlock(value) => &mut value.block,
                EnvironmentBlock::TreeBlock(value) => &mut value.block,
                EnvironmentBlock::WobbleProp(value) => &mut value.prop.block,
                EnvironmentBlock::ShallowLiquid(value) => &mut value.floor.block,
                EnvironmentBlock::ColoredFloor(value) => &mut value.floor.block,
                EnvironmentBlock::ColoredWall(value) => &mut value.wall.prop.block,
                EnvironmentBlock::TiledFloor(value) => &mut value.floor.block,
                EnvironmentBlock::TiledWall(value) => &mut value.wall.prop.block,
                EnvironmentBlock::SteamVent(value) => &mut value.floor.block,
            };
            *target = block.clone();
        }
    }

    pub fn draw(
        &self,
        world: &World,
        tile: &Tile,
        block: ContentId,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        match self.definitions.get(&block) {
            Some(EnvironmentBlock::CharacterOverlay(value)) => value.draw_base(tile, regions, draw),
            Some(EnvironmentBlock::RuneOverlay(value)) => value.draw_base(tile, regions, draw),
            Some(EnvironmentBlock::Cliff(value)) => {
                value.draw_base(tile, world.block(tile.floor).map_color, regions, draw)
            }
            Some(EnvironmentBlock::SeaBush(value)) => {
                value.draw_base(tile, world.time, regions, draw)
            }
            Some(EnvironmentBlock::Seaweed(value)) => {
                value.draw_base(tile, world.time, regions, draw)
            }
            Some(EnvironmentBlock::StaticTree(value)) => {
                value.draw_base(world, tile, regions, draw)
            }
            Some(EnvironmentBlock::TallBlock(value)) => value.draw_base(tile, regions, draw),
            Some(EnvironmentBlock::TreeBlock(value)) => {
                value.draw_base(tile, world.time, regions, draw)
            }
            Some(EnvironmentBlock::WobbleProp(value)) => {
                value.draw_base(tile, world.time, regions, draw)
            }
            Some(EnvironmentBlock::TiledWall(value)) => value.draw_base(world, tile, regions, draw),
            Some(EnvironmentBlock::ColoredWall(value)) => {
                draw.color = crate::arc::graphics::Color::rgba8888((tile.extra_data | 0xff) as u32);
                crate::graphics::block_renderer::BlockRenderer::draw_static_wall(
                    world,
                    &value.wall,
                    tile,
                    regions,
                    draw,
                );
                draw.color = crate::arc::graphics::Color::WHITE;
            }
            Some(EnvironmentBlock::ColoredFloor(value)) => {
                draw.color = crate::arc::graphics::Color::rgba8888((tile.extra_data | 0xff) as u32);
                if !value.draw_smooth(world, tile, regions, draw) {
                    crate::graphics::floor_renderer::FloorRenderer::draw_base_inherited(
                        world,
                        &value.floor,
                        tile,
                        regions,
                        draw,
                    );
                }
                draw.color = crate::arc::graphics::Color::WHITE;
            }
            _ => return false,
        }
        true
    }
    pub fn get_config(&self, tile: &Tile, block: ContentId) -> Option<i32> {
        match self.definitions.get(&block) {
            Some(EnvironmentBlock::CharacterOverlay(value)) => Some(value.get_config(tile)),
            Some(EnvironmentBlock::RuneOverlay(value)) => Some(value.get_config(tile)),
            Some(EnvironmentBlock::ColoredFloor(value)) => Some(value.get_config(tile)),
            Some(EnvironmentBlock::ColoredWall(value)) => Some(value.get_config(tile)),
            _ => None,
        }
    }
    pub fn place_ended(
        world: &mut World,
        x: i32,
        y: i32,
        block: ContentId,
        rotation: i32,
        config: Option<i32>,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let tile = world.tiles.getn(x, y).object_ref();
        Self::place_ended_ref(world, block, &tile, rotation, config, combat, access, frame, None)?;
        Ok(())
    }
    pub fn place_ended_ref(
        world: &mut World,
        block: ContentId,
        tile: &crate::world::TileRef,
        rotation: i32,
        config: Option<i32>,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<bool> {
        // Borrow the canonical definition and original Tile independently.
        match world.environment.definitions.get(&block) {
            Some(EnvironmentBlock::CharacterOverlay(value)) => {
                value.place_ended(world.tiles.resolve_mut(tile), rotation, config);
            }
            Some(EnvironmentBlock::RuneOverlay(value)) => {
                value.place_ended(world.tiles.resolve_mut(tile), config);
            }
            Some(EnvironmentBlock::ColoredFloor(value)) => {
                value.place_ended(world.tiles.resolve_mut(tile), config);
            }
            Some(EnvironmentBlock::ColoredWall(value)) => {
                value.place_ended(world.tiles.resolve_mut(tile), config);
            }
            Some(EnvironmentBlock::RemoveOre(_)) => {
                RemoveOre::place_ended_on_tile(world, tile);
            }
            Some(EnvironmentBlock::RemoveWall(_)) => {
                RemoveWall::place_ended_on_tile(world, tile, combat, access, frame, detached_unit)?;
            }
            Some(_) => {}
            None => return Ok(false),
        }
        Ok(true)
    }
    pub fn can_place_on(&self, world: &World, tile: &Tile, block: ContentId) -> Option<bool> {
        match self.definitions.get(&block)? {
            EnvironmentBlock::CharacterOverlay(value) => {
                Some(value.overlay.can_place_on(world.block(tile.block).solid))
            }
            EnvironmentBlock::RuneOverlay(value) => {
                Some(value.overlay.can_place_on(world.block(tile.block).solid))
            }
            EnvironmentBlock::RemoveOre(value) => Some(value.can_place_on(tile)),
            EnvironmentBlock::RemoveWall(value) => Some(value.can_place_on(tile)),
            EnvironmentBlock::Cliff(_)
            | EnvironmentBlock::SeaBush(_)
            | EnvironmentBlock::Seaweed(_)
            | EnvironmentBlock::StaticTree(_)
            | EnvironmentBlock::TallBlock(_)
            | EnvironmentBlock::TreeBlock(_)
            | EnvironmentBlock::WobbleProp(_)
            | EnvironmentBlock::ShallowLiquid(_)
            | EnvironmentBlock::ColoredFloor(_)
            | EnvironmentBlock::ColoredWall(_)
            | EnvironmentBlock::TiledFloor(_)
            | EnvironmentBlock::TiledWall(_)
            | EnvironmentBlock::SteamVent(_) => None,
        }
    }
}
