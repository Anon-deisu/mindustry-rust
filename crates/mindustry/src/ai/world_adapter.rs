// Source: core/src/mindustry/ai/Pathfinder.java
// Source: core/src/mindustry/world/Tile.java

use super::pathfinder::{EnemyCoreField, EnemyTarget};
use super::{PathCost, PathTileProperties, PathWorld, Pathfinder};
use crate::{
    core::World,
    game::{GameState, Rules},
    world::{meta::BlockFlag, Building, Tile},
    ContentId, TeamId,
};

/// A view into the game's real world. Status damage and polymorphic building
/// solidity are supplied by the content/building runtime, not approximated.
pub struct WorldPathAdapter<'a> {
    pub world: &'a World,
    pub rules: &'a Rules,
    pub status_damage: &'a dyn Fn(ContentId) -> f32,
    pub building_solid: &'a dyn Fn(&Building) -> bool,
}

impl WorldPathAdapter<'_> {
    pub fn dangerous(&self, x: i32, y: i32) -> bool {
        let tile = self.world.tiles.getn(x, y);
        let block = self.world.block(tile.block);
        let floor = &self.world.floors[&tile.floor];
        !block.solid && (floor.is_deep() || floor.damages(self.status_damage))
    }

    pub fn enemy_cores(&self, team: TeamId) -> Vec<i32> {
        let mut positions = Vec::new();
        for building in self.world.buildings.values() {
            if building.team != team
                && (building.team != 0 || self.rules.core_capture)
                && self
                    .world
                    .block(building.block)
                    .flags
                    .contains(&BlockFlag::Core)
            {
                positions.push(building.tile_x() + building.tile_y() * self.world.tiles.width);
            }
        }
        positions
    }

    pub fn core_targets(
        &self,
        field: &mut EnemyCoreField,
        team: TeamId,
        state: &GameState,
        spawn_positions: &[i32],
        no_input: impl Fn(&Building) -> bool,
    ) -> Vec<i32> {
        field.positions(team, state, spawn_positions, |team, flag| {
            let teams: Vec<TeamId> = if state.teams.present.is_empty() {
                (0..=255).collect()
            } else {
                state.teams.present.clone()
            };
            let mut targets = Vec::new();
            for enemy in teams {
                if enemy == team || (enemy == 0 && !state.rules.core_capture) {
                    continue;
                }
                for building in self.world.buildings.values() {
                    let block = self.world.block(building.block);
                    if building.team == enemy && block.flags.contains(&flag) {
                        targets.push(EnemyTarget {
                            position: building.tile_x()
                                + building.tile_y() * self.world.tiles.width,
                            items_any: building.items.as_ref().is_some_and(|items| items.any()),
                            no_input: no_input(building),
                            targetable: block.targetable,
                        });
                    }
                }
            }
            targets
        })
    }

    pub fn next_tile<'a>(
        &'a self,
        pathfinder: &Pathfinder,
        team: TeamId,
        cost: PathCost,
        field_type: u8,
        from: &Tile,
        diagonals: bool,
        avoidance: Option<(&[i32], i32)>,
    ) -> &'a Tile {
        let field = &pathfinder.fields[&(team, cost, field_type)];
        let (x, y) = field.get_target_tile(
            &pathfinder.tiles,
            (self.world.tiles.width, self.world.tiles.height),
            (from.x as i32, from.y as i32),
            diagonals,
            avoidance,
            |x, y| self.dangerous(x, y),
        );
        self.world.tiles.getn(x, y)
    }
}

impl PathWorld for WorldPathAdapter<'_> {
    fn width(&self) -> i32 {
        self.world.tiles.width
    }
    fn height(&self) -> i32 {
        self.world.tiles.height
    }
    fn core_capture(&self) -> bool {
        self.rules.core_capture
    }
    fn tile_properties(&self, x: i32, y: i32) -> Option<PathTileProperties> {
        let tile = self.world.tiles.get(x, y)?;
        let block = self.world.block(tile.block);
        let floor = &self.world.floors[&tile.floor];
        let building = tile.build.map(|id| &self.world.buildings[&id]);
        Some(PathTileProperties {
            solid: tile.solid(
                block,
                &floor.block,
                building.is_some_and(self.building_solid),
            ),
            block_solid: block.solid,
            floor_liquid: floor.is_liquid,
            leg_solid: tile.leg_solid(block, &floor.block),
            deep: block.is_air() && floor.is_deep(),
            damages: floor.damages(self.status_damage),
            team_passable: block.team_passable,
            core: block.flags.contains(&BlockFlag::Core),
            building_health: building.map(|build| build.health),
            team: building.map_or(0, |build| build.team),
        })
    }
}

/// Main-loop ownership of the packed grid. Tile/floor revisions synchronize the
/// real world into existing fields while completed weights remain usable.
#[derive(Debug)]
pub struct WorldPathfinder {
    pub pathfinder: Pathfinder,
    tile_changes: i32,
    floor_changes: i32,
}

impl WorldPathfinder {
    pub fn new(adapter: &WorldPathAdapter<'_>) -> Self {
        Self {
            pathfinder: Pathfinder::new(adapter),
            tile_changes: adapter.world.tile_changes,
            floor_changes: adapter.world.floor_changes,
        }
    }

    /// WorldLoadEvent always rebuilds the grid, including same-size maps whose
    /// change counters have been reset to the same values by World.end_map_load.
    pub fn world_loaded(&mut self, adapter: &WorldPathAdapter<'_>) {
        *self = Self::new(adapter);
    }

    /// Returns true when the authoritative tile data changed. Call before the
    /// main-thread target refresh and worker update.
    pub fn synchronize(&mut self, adapter: &WorldPathAdapter<'_>) -> bool {
        if self.tile_changes == adapter.world.tile_changes
            && self.floor_changes == adapter.world.floor_changes
        {
            return false;
        }
        self.tile_changes = adapter.world.tile_changes;
        self.floor_changes = adapter.world.floor_changes;
        let width = adapter.world.tiles.width;
        let height = adapter.world.tiles.height;
        if self.pathfinder.width != width || self.pathfinder.height != height {
            self.pathfinder = Pathfinder::new(adapter);
        } else {
            self.pathfinder.update_tile(
                adapter,
                (0..height).flat_map(|y| (0..width).map(move |x| (x, y))),
            );
        }
        true
    }
}
