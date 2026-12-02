use super::{
    CharacterOverlay, Cliff, RemoveOre, RemoveWall, RuneOverlay, SeaBush, Seaweed, StaticTree,
    TallBlock, TreeBlock, WobbleProp,
};
use crate::{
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
        }
    }
}
#[derive(Default)]
pub struct EnvironmentRuntime {
    pub definitions: BTreeMap<ContentId, EnvironmentBlock>,
}
impl EnvironmentRuntime {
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
            _ => return false,
        }
        true
    }
    pub fn get_config(&self, tile: &Tile, block: ContentId) -> Option<i32> {
        match self.definitions.get(&block) {
            Some(EnvironmentBlock::CharacterOverlay(value)) => Some(value.get_config(tile)),
            Some(EnvironmentBlock::RuneOverlay(value)) => Some(value.get_config(tile)),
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
    ) {
        let Some(definition) = world.environment.definitions.get(&block).cloned() else {
            return;
        };
        match definition {
            EnvironmentBlock::CharacterOverlay(value) => {
                value.place_ended(world.tile_mut(x, y).unwrap(), rotation, config)
            }
            EnvironmentBlock::RuneOverlay(value) => {
                value.place_ended(world.tile_mut(x, y).unwrap(), config)
            }
            EnvironmentBlock::RemoveOre(value) => value.place_ended(world, x, y),
            EnvironmentBlock::RemoveWall(value) => value.place_ended(world, x, y),
            EnvironmentBlock::Cliff(_)
            | EnvironmentBlock::SeaBush(_)
            | EnvironmentBlock::Seaweed(_)
            | EnvironmentBlock::StaticTree(_)
            | EnvironmentBlock::TallBlock(_)
            | EnvironmentBlock::TreeBlock(_)
            | EnvironmentBlock::WobbleProp(_) => {}
        }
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
            | EnvironmentBlock::WobbleProp(_) => None,
        }
    }
}
