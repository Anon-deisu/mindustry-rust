// Source: core/src/mindustry/world/blocks/distribution/DirectionBridge.java
use super::runtime::{LogisticsBlock, LogisticsState};
use crate::{
    TilePosition,
    core::World,
    world::{Block, TILE_SIZE, meta::BlockGroup},
};
#[derive(Clone, Debug)]
pub struct DirectionBridge {
    pub range: i32,
}
impl Default for DirectionBridge {
    fn default() -> Self {
        Self { range: 4 }
    }
}
impl DirectionBridge {
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = true;
        block.rotate = true;
        block.group = BlockGroup::Transportation;
        block.no_update_disabled = true;
        block.priority = -1.0;
        block.env_enabled = 7;
        block.draw_arrow = false;
        block.allow_diagonal = false;
        block.region_rotated1 = 1;
        block.draw_cached = true;
    }
    pub fn init(&self, block: &mut Block) {
        block.clip_size = block
            .clip_size
            .max(block.size as f32 * TILE_SIZE + (self.range as f32 + 0.5) * TILE_SIZE * 2.0);
    }
    pub fn positions_valid(&self, x: i32, y: i32, other_x: i32, other_y: i32) -> bool {
        if x == other_x {
            (y - other_y).abs() <= self.range
        } else if y == other_y {
            (x - other_x).abs() <= self.range
        } else {
            false
        }
    }
    pub fn state(world: &World, position: TilePosition) -> Option<&DirectionBridgeBuild> {
        match world.logistics.states.get(&position)? {
            LogisticsState::DuctBridge(state) => Some(&state.bridge),
            LogisticsState::DirectionLiquidBridge(state) => Some(state),
            _ => None,
        }
    }
    pub fn state_mut(
        world: &mut World,
        position: TilePosition,
    ) -> Option<&mut DirectionBridgeBuild> {
        match world.logistics.states.get_mut(&position)? {
            LogisticsState::DuctBridge(state) => Some(&mut state.bridge),
            LogisticsState::DirectionLiquidBridge(state) => Some(state),
            _ => None,
        }
    }
    pub fn definition(world: &World, position: TilePosition) -> Option<&Self> {
        let b = world.build_at(position)?;
        match world.logistics.definitions.get(&b.block)? {
            LogisticsBlock::DuctBridge(config) => Some(&config.bridge),
            LogisticsBlock::DirectionLiquidBridge(config) => Some(&config.bridge),
            _ => None,
        }
    }
    pub fn find_link(&self, world: &World, position: TilePosition) -> Option<TilePosition> {
        self.find_link_building(world, world.build_at(position).unwrap())
    }
    pub fn find_link_building(
        &self,
        world: &World,
        b: &crate::world::Building,
    ) -> Option<TilePosition> {
        let [dx, dy] = crate::world::blocks::autotiler::direction(b.rotation);
        for distance in 1..=self.range {
            if let Some(other) = world.build(b.tile_x() + dx * distance, b.tile_y() + dy * distance)
            {
                if other.block == b.block
                    && other.team == b.team
                    && Self::state(world, other.tile).is_some()
                {
                    return Some(other.tile);
                }
            }
        }
        None
    }
}
#[derive(Clone, Debug, Default)]
pub struct DirectionBridgeBuild {
    pub occupied: [Option<TilePosition>; 4],
    pub last_link: Option<TilePosition>,
}
impl DirectionBridgeBuild {
    pub fn clean_occupied(&mut self, world: &World, position: TilePosition) {
        for direction in 0..4 {
            if let Some(other) = self.occupied[direction] {
                let valid = world
                    .build_at(other)
                    .is_some_and(|build| build.rotation == direction as i32 && !build.dead)
                    && DirectionBridge::state(world, other)
                        .is_some_and(|state| state.last_link == Some(position));
                if !valid {
                    self.occupied[direction] = None;
                }
            }
        }
    }
}
