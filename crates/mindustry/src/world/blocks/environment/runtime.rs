use super::{CharacterOverlay, Cliff, RemoveOre, RemoveWall, RuneOverlay};
use crate::{
    ContentId,
    core::World,
    graphics::draw::{DrawList, RegionSource},
    world::{Block, Tile},
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum EnvironmentBlock {
    CharacterOverlay(CharacterOverlay),
    RuneOverlay(RuneOverlay),
    Cliff(Cliff),
    RemoveOre(RemoveOre),
    RemoveWall(RemoveWall),
}
impl EnvironmentBlock {
    pub fn block(&self) -> &Block {
        match self {
            Self::CharacterOverlay(value) => &value.overlay.floor.block,
            Self::RuneOverlay(value) => &value.overlay.floor.block,
            Self::Cliff(value) => &value.block,
            Self::RemoveOre(value) => &value.overlay.floor.block,
            Self::RemoveWall(value) => &value.block,
        }
    }
}
#[derive(Default)]
pub struct EnvironmentRuntime {
    pub definitions: BTreeMap<ContentId, EnvironmentBlock>,
}
impl EnvironmentRuntime {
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
            EnvironmentBlock::Cliff(_) => {}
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
            EnvironmentBlock::Cliff(_) => None,
        }
    }
}
