// Source: core/src/mindustry/ai/Pathfinder.java
// Source: core/src/mindustry/world/Tile.java

use super::pathfinder::{EnemyCoreField, EnemyTarget};
use super::{ControlPathfinder, Flowfield, PathCost, PathTileProperties, PathWorld, Pathfinder};
use crate::{
    ContentId, TeamId,
    core::World,
    game::{GameState, Rules, building_events::SourceTileRef},
    world::{Building, Tile, meta::BlockFlag},
};
use std::collections::BTreeMap;

/// A view into the game's real world. Status damage and polymorphic building
/// solidity are supplied by the content/building runtime, not approximated.
pub struct WorldPathAdapter<'a> {
    pub world: &'a World,
    pub rules: &'a Rules,
    pub status_damage: &'a dyn Fn(ContentId) -> f32,
    pub building_solid: &'a dyn Fn(&Building) -> bool,
}

impl WorldPathAdapter<'_> {
    fn tile_properties_with_detached(
        &self,
        x: i32,
        y: i32,
        detached: Option<&Building>,
    ) -> Option<PathTileProperties> {
        let tile = self.world.tiles.get(x, y)?;
        let block = self.world.block(tile.block);
        let floor = &self.world.floors[&tile.floor];
        let building = tile.build.map(|id| {
            if let Some(building) = detached.filter(|building| building.id == id) {
                building
            } else {
                &self.world.buildings[&id]
            }
        });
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
            self.world
                .block_indexer
                .enemy_flagged(team, flag, state)
                .into_iter()
                .map(|id| {
                    let building = &self.world.buildings[&id];
                    EnemyTarget {
                        position: building.tile_x() + building.tile_y() * self.world.tiles.width,
                        items_any: building.items.as_ref().is_some_and(|items| items.any()),
                        no_input: no_input(building),
                        targetable: self.world.block(building.block).targetable,
                    }
                })
                .collect()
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
        self.tile_properties_with_detached(x, y, None)
    }
}

struct DetachedPathWorld<'a, 'world> {
    adapter: &'a WorldPathAdapter<'world>,
    detached: &'a Building,
}

struct EmptyTilePathWorld<'a, 'world> {
    adapter: &'a WorldPathAdapter<'world>,
    x: i32,
    y: i32,
}
impl PathWorld for EmptyTilePathWorld<'_, '_> {
    fn width(&self) -> i32 {
        self.adapter.width()
    }
    fn height(&self) -> i32 {
        self.adapter.height()
    }
    fn core_capture(&self) -> bool {
        self.adapter.core_capture()
    }
    fn tile_properties(&self, x: i32, y: i32) -> Option<PathTileProperties> {
        if x != self.x || y != self.y {
            return self.adapter.tile_properties(x, y);
        }
        // Vars.emptyTile is a real unplaced Tile with the canonical air block/floor.
        let block = self.adapter.world.block(crate::content::Blocks::AIR);
        let floor = &self.adapter.world.floors[&crate::content::Blocks::AIR];
        Some(PathTileProperties {
            solid: block.solid || floor.block.solid,
            block_solid: block.solid,
            floor_liquid: floor.is_liquid,
            leg_solid: floor.block.solid,
            deep: floor.is_deep(),
            damages: floor.damages(self.adapter.status_damage),
            team_passable: block.team_passable,
            core: block.flags.contains(&BlockFlag::Core),
            building_health: None,
            team: 0,
        })
    }
}
impl PathWorld for DetachedPathWorld<'_, '_> {
    fn width(&self) -> i32 {
        self.adapter.width()
    }
    fn height(&self) -> i32 {
        self.adapter.height()
    }
    fn core_capture(&self) -> bool {
        self.adapter.core_capture()
    }
    fn tile_properties(&self, x: i32, y: i32) -> Option<PathTileProperties> {
        self.adapter
            .tile_properties_with_detached(x, y, Some(self.detached))
    }
}

/// Main-loop ownership of the packed grid. Tile/floor revisions synchronize the
/// real world into existing fields while completed weights remain usable.
#[derive(Debug)]
pub struct WorldPathfinder {
    pub pathfinder: Pathfinder,
    core_fields: BTreeMap<(TeamId, PathCost), EnemyCoreField>,
    tile_changes: i32,
    floor_changes: i32,
}

impl WorldPathfinder {
    pub fn new(adapter: &WorldPathAdapter<'_>) -> Self {
        Self {
            pathfinder: Pathfinder::new(adapter),
            core_fields: BTreeMap::new(),
            tile_changes: adapter.world.tile_changes,
            floor_changes: adapter.world.floor_changes,
        }
    }

    /// WorldLoadEvent always rebuilds the grid, including same-size maps whose
    /// change counters have been reset to the same values by World.end_map_load.
    pub fn world_loaded(&mut self, adapter: &WorldPathAdapter<'_>) {
        *self = Self::new(adapter);
    }

    pub fn ensure_core_field(
        &mut self,
        adapter: &WorldPathAdapter<'_>,
        state: &GameState,
        spawn_positions: &[i32],
        team: TeamId,
        cost: PathCost,
        now_ms: u64,
        no_input: impl Fn(&Building) -> bool,
    ) -> &mut Flowfield {
        let key = (team, cost, super::pathfinder::FIELD_CORE);
        if !self.pathfinder.fields.contains_key(&key) {
            let target = self
                .core_fields
                .entry((team, cost))
                .or_insert_with(|| EnemyCoreField::new(team as i32 * 6 + cost as i32));
            let positions = adapter.core_targets(target, team, state, spawn_positions, no_input);
            self.pathfinder
                .get_field(team, cost, key.2, positions, now_ms);
        }
        self.pathfinder.fields.get_mut(&key).unwrap()
    }

    pub fn refresh_core_targets(
        &mut self,
        adapter: &WorldPathAdapter<'_>,
        state: &GameState,
        spawn_positions: &[i32],
        now_ms: u64,
        no_input: impl Fn(&Building) -> bool,
    ) {
        self.pathfinder.refresh_targets(now_ms, |team, cost, kind| {
            assert_eq!(kind, super::pathfinder::FIELD_CORE);
            let target = self.core_fields.get_mut(&(team, cost)).unwrap();
            adapter.core_targets(target, team, state, spawn_positions, &no_input)
        });
    }

    /// Pathfinder.updateTile: repack linked tiles, notify ControlPathfinder, then
    /// request the next flowfield refresh. Building team changes call this before
    /// rebuilding proximity, in the original lifecycle order.
    pub fn update_tile(
        &mut self,
        adapter: &WorldPathAdapter<'_>,
        tile: &Tile,
        control: &mut ControlPathfinder,
        network_client: bool,
    ) {
        self.update_tile_packed(adapter, tile, adapter, control, network_client);
    }

    pub fn update_tile_with_detached(
        &mut self,
        adapter: &WorldPathAdapter<'_>,
        tile: &Tile,
        detached: &Building,
        control: &mut ControlPathfinder,
        network_client: bool,
    ) {
        let packed = DetachedPathWorld { adapter, detached };
        self.update_tile_packed(adapter, tile, &packed, control, network_client);
    }

    pub fn update_source_tile(
        &mut self,
        adapter: &WorldPathAdapter<'_>,
        tile: SourceTileRef,
        detached: &Building,
        control: &mut ControlPathfinder,
        network_client: bool,
    ) {
        if network_client {
            return;
        }
        match tile {
            SourceTileRef::World(position) => self.update_tile_with_detached(
                adapter,
                adapter.world.tile_at(position).unwrap(),
                detached,
                control,
                false,
            ),
            SourceTileRef::Empty => {
                let position = tile.position();
                let x = crate::arc::math::Point2::x(position) as i32;
                let y = crate::arc::math::Point2::y(position) as i32;
                let index = (x + y * self.pathfinder.width) as usize;
                if index < self.pathfinder.tiles.len() {
                    let source = EmptyTilePathWorld { adapter, x, y };
                    let packed = self.pathfinder.pack_tile(&source, x, y);
                    self.pathfinder.tiles[index] = packed;
                }
                control.update_single_tile(x, y);
                self.pathfinder.needs_refresh = true;
            }
        }
    }

    fn update_tile_packed(
        &mut self,
        adapter: &WorldPathAdapter<'_>,
        tile: &Tile,
        packed_world: &impl PathWorld,
        control: &mut ControlPathfinder,
        network_client: bool,
    ) {
        if network_client {
            return;
        }
        let block = adapter.world.block(tile.block);
        let linked: Vec<_> = if block.is_multiblock() {
            (0..block.size)
                .flat_map(|dx| {
                    (0..block.size).filter_map(move |dy| {
                        adapter.world.tile(
                            tile.x as i32 + dx + block.size_offset,
                            tile.y as i32 + dy + block.size_offset,
                        )
                    })
                })
                .collect()
        } else {
            vec![tile]
        };
        for linked in &linked {
            let position = linked.array(self.pathfinder.width);
            if position < self.pathfinder.tiles.len() {
                let packed =
                    self.pathfinder
                        .pack_tile(packed_world, linked.x as i32, linked.y as i32);
                self.pathfinder.tiles[position] = packed;
            }
        }
        for linked in linked {
            control.update_single_tile(linked.x as i32, linked.y as i32);
        }
        self.pathfinder.needs_refresh = true;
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
            self.core_fields.clear();
        } else {
            self.pathfinder.update_tile(
                adapter,
                (0..height).flat_map(|y| (0..width).map(move |x| (x, y))),
            );
        }
        true
    }
}
