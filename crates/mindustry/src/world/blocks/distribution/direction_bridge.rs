// Source: core/src/mindustry/world/blocks/distribution/DirectionBridge.java
use super::runtime::{LogisticsBlock, LogisticsState};
use crate::{
    TilePosition,
    core::World,
    world::{Block, Building, TILE_SIZE, edges, meta::BlockGroup},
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
    /// Building.relativeToEdge uses the receiver's absolute direction, even across a gap.
    pub(super) fn relative_to_edge(world: &World, receiver: &Building, source: &Building) -> i32 {
        let tile = world.resolve_tile(receiver.tile_ref());
        let source = world.resolve_tile(source.tile_ref());
        let edge = edges::get_facing_edge(
            &world.tiles,
            world.resolve_block(&source.block).size,
            source.x as i32,
            source.y as i32,
            tile.x as i32,
            tile.y as i32,
        )
        .unwrap_or(source);
        tile.absolute_relative_to(
            edge.x as i32,
            edge.y as i32,
            world.resolve_block(&tile.block).size,
        ) as i32
    }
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
    pub fn definition(world: &World, position: TilePosition) -> Option<std::cell::Ref<'_, Self>> {
        let b = world.build_at(position)?;
        let definition = world.logistics.definition(&b.block)?;
        std::cell::Ref::filter_map(definition, |definition| match definition {
            LogisticsBlock::DuctBridge(config) => Some(&config.bridge),
            LogisticsBlock::DirectionLiquidBridge(config) => Some(&config.bridge),
            _ => None,
        })
        .ok()
    }
    pub fn find_link(&self, world: &World, position: TilePosition) -> Option<TilePosition> {
        self.find_link_building(world, world.build_at(position).unwrap())
    }
    pub fn find_link_building(
        &self,
        world: &World,
        b: &crate::world::Building,
    ) -> Option<TilePosition> {
        Self::find_link_with_range(world, b, self.range)
    }
    pub fn find_link_with_range(
        world: &World,
        b: &crate::world::Building,
        range: i32,
    ) -> Option<TilePosition> {
        let [dx, dy] = crate::world::blocks::autotiler::direction(b.rotation);
        for distance in 1..=range {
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
    pub(crate) fn find_link_ref(
        world: &World,
        access: &crate::entities::UnitCombatAccess<'_>,
        source: &crate::world::BuildingRef,
        range: i32,
    ) -> Option<crate::world::BuildingRef> {
        use crate::world::blocks::defense::block_unit_world::resolve_building;
        let building = resolve_building(world, access, source, None, None);
        let [dx, dy] = crate::world::blocks::autotiler::direction(building.rotation);
        for distance in 1..=range {
            let reference = world
                .tile(
                    building.tile_x() + dx * distance,
                    building.tile_y() + dy * distance,
                )
                .and_then(|tile| tile.build.as_ref());
            if let Some(reference) = reference {
                let other = resolve_building(world, access, reference, None, None);
                if other.block == building.block && other.team == building.team {
                    return Some(reference.clone());
                }
            }
        }
        None
    }
}
#[derive(Clone, Debug, Default)]
pub struct DirectionBridgeBuild {
    pub occupied: [Option<crate::world::BuildingRef>; 4],
    pub last_link: Option<crate::world::BuildingRef>,
}
