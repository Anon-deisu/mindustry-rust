// Source: core/src/mindustry/ai/Pathfinder.java
// Source: core/src/mindustry/world/Tile.java

use super::pathfinder::{EnemyCoreField, EnemyTarget};
use super::{ControlPathfinder, Flowfield, PathCost, PathTileProperties, PathWorld, Pathfinder};
use crate::{
    ContentId, TeamId, TilePosition,
    arc::events::EventListener,
    core::{
        Logic, World,
        simulation_events::{SimulationEventBus, SimulationEvents},
    },
    game::{
        GameState, Rules, Team,
        building_events::SourceTileRef,
        event_type::{TileChangeEvent, TilePreChangeEvent, Trigger},
    },
    world::{
        Building, Tile,
        blocks::defense::runtime::DefenseRuntime,
        meta::{BlockFlag, BlockStatus},
    },
};
use std::{
    cell::{RefCell, RefMut},
    collections::BTreeMap,
};

/// A view into the game's real world. The callback supplies the in-progress
/// state of a detached building, e.g. the new state of a door being toggled.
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
        Some(self.tile_properties_for(tile, detached))
    }
    fn tile_properties_for(&self, tile: &Tile, detached: Option<&Building>) -> PathTileProperties {
        let block = self.world.resolve_block(&tile.block);
        let floor = self.world.floor(&tile.floor).unwrap();
        let floor_block = self.world.resolve_block(&tile.floor);
        let (building, building_solid) = if let Some(reference) = &tile.build {
            if let Some(building) = detached.filter(|building| building.reference == *reference) {
                (Some(building), (self.building_solid)(building))
            } else if let Some(building) = self
                .world
                .buildings
                .get(&reference.id())
                .filter(|building| building.reference == *reference)
            {
                (Some(building), self.world.building_solid(building))
            } else {
                let payload = &self.world.retired_buildings[&reference.object_id()];
                let solid = if let Some(state) = &payload.construction {
                    state.check_solid(&self.world.blocks)
                } else {
                    DefenseRuntime::check_solid_state(
                        payload.defense.as_ref().and_then(|state| state.defense.as_ref()),
                    )
                    .unwrap_or_else(|| payload.build.check_solid())
                };
                (Some(&payload.build), solid)
            }
        } else {
            (None, false)
        };
        PathTileProperties {
            solid: tile.solid(block, floor_block, building_solid),
            block_solid: block.solid,
            floor_liquid: floor.is_liquid,
            leg_solid: tile.leg_solid(block, floor_block),
            deep: block.is_air() && floor.is_deep(),
            damages: floor.damages(self.status_damage),
            team_passable: block.team_passable,
            core: block.subclass.as_deref() == Some("CoreBlock"),
            building_health: building.map(|build| build.health),
            team: building.map_or(0, |build| build.team),
        }
    }
    pub fn dangerous(&self, x: i32, y: i32) -> bool {
        let tile = self.world.tiles.getn(x, y);
        let block = self.world.resolve_block(&tile.block);
        let floor = self.world.floor(&tile.floor).unwrap();
        !block.solid && (floor.is_deep() || floor.damages(self.status_damage))
    }

    pub fn enemy_cores(&self, team: TeamId) -> Vec<i32> {
        let mut positions = Vec::new();
        for building in self.world.buildings.values() {
            if building.team != team
                && (building.team != 0 || self.rules.core_capture)
                && self
                    .world
                    .resolve_block(&building.block)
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
        spawns: &[TilePosition],
        no_input: impl Fn(&Building) -> bool,
    ) -> Vec<i32> {
        let spawn_positions: Vec<_> = spawns
            .iter()
            .map(|&pos| self.world.tile_at(pos).unwrap().array(self.world.width()) as i32)
            .collect();
        field.positions(team, state, &spawn_positions, |team, flag| {
            self.world
                .block_indexer
                .enemy_flagged(team, flag, state)
                .into_iter()
                .map(|reference| {
                    let building = reference.placed(&self.world.buildings);
                    let items_any = building.items.as_ref().is_some_and(|items| items.any());
                    EnemyTarget {
                        position: building.tile_x() + building.tile_y() * self.world.tiles.width,
                        items_any,
                        no_input: flag != BlockFlag::Core && !items_any && no_input(building),
                        targetable: self.world.resolve_block(&building.block).targetable,
                    }
                })
                .collect()
        })
    }

    pub fn next_tile<'a>(
        &'a self,
        context: &super::types::AiContext<'_>,
        team: TeamId,
        cost: PathCost,
        field_type: u8,
        from: &Tile,
        diagonals: bool,
        avoidance: Option<(&[i32], i32)>,
    ) -> &'a Tile {
        assert_eq!(field_type, super::pathfinder::FIELD_CORE);
        let field = context.paths.ensure_core_field(
            self,
            context.state,
            context.spawns,
            team,
            cost,
            |building| {
                super::types::building_status(
                    self.world,
                    context.units,
                    context.combat,
                    building,
                    context.state,
                ) == BlockStatus::NoInput
            },
        );
        let (x, y) = field.get_target_tile(
            &context.paths.pathfinder.tiles,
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

struct SourceTilePathWorld<'a, 'world> {
    adapter: &'a WorldPathAdapter<'world>,
    tile: &'a Tile,
    detached: &'a Building,
}
impl PathWorld for SourceTilePathWorld<'_, '_> {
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
        if x == self.tile.x as i32 && y == self.tile.y as i32 {
            Some(
                self.adapter
                    .tile_properties_for(self.tile, Some(self.detached)),
            )
        } else {
            self.adapter
                .tile_properties_with_detached(x, y, Some(self.detached))
        }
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

/// Tile events replace individual packed cells while completed weights remain usable.
#[derive(Debug)]
pub struct WorldPathfinder {
    pub pathfinder: Pathfinder,
    core_fields: RefCell<BTreeMap<(TeamId, PathCost), EnemyCoreField>>,
}

impl Logic {
    /// Pathfinder's WorldLoadEvent completes the first wave paths before the
    /// first unit update, including naval paths on maps with a liquid spawn.
    pub(crate) fn preload_wave_paths(&mut self) {
        self.units.ai.control_pathfinder =
            ControlPathfinder::new(self.world.width(), self.world.height());
        let team = self.state.rules.wave_team;
        if self.network_client
            || !Team::get(team.into()).needs_flow_field(&self.state.rules, self.state.is_campaign())
        {
            self.pathfinder.pathfinder.start();
            return;
        }
        let world = &self.world;
        let naval = self.spawner.get_spawns().iter().any(|&pos| {
            let tile = world.tile_at(pos).unwrap();
            world.floor(&tile.floor).unwrap().is_liquid
        });
        let adapter = WorldPathAdapter {
            world,
            rules: &self.state.rules,
            status_damage: &|id| self.units.status_effects[id as usize].damage,
            building_solid: &Building::check_solid,
        };
        for cost in [PathCost::Ground, PathCost::Naval] {
            if cost == PathCost::Naval && !naval {
                continue;
            }
            let no_input = |building: &Building| {
                super::types::building_status(world, &self.units, &self.combat, building, &self.state)
                    == BlockStatus::NoInput
            };
            let mut field = self.pathfinder.ensure_core_field(
                &adapter,
                &self.state,
                self.spawner.get_spawns(),
                team,
                cost,
                no_input,
            );
            field.replace_targets(adapter.core_targets(
                self.pathfinder.core_fields.borrow_mut().get_mut(&(team, cost)).unwrap(),
                team,
                &self.state,
                self.spawner.get_spawns(),
                no_input,
            ));
            drop(field);
            self.pathfinder.pathfinder.preload_path(
                world,
                (team, cost, super::pathfinder::FIELD_CORE),
            );
        }
        self.pathfinder.pathfinder.start();
    }

    /// Pathfinder's afterGameUpdate listener sees the targets remaining after
    /// all building and unit updates, including captures during this tick.
    pub(crate) fn refresh_path_targets(&mut self) {
        if !self.pathfinder.pathfinder.needs_refresh {
            return;
        }
        let world = &self.world;
        let adapter = WorldPathAdapter {
            world,
            rules: &self.state.rules,
            status_damage: &|id| self.units.status_effects[id as usize].damage,
            building_solid: &Building::check_solid,
        };
        self.pathfinder.refresh_core_targets(
            &adapter,
            &self.state,
            self.spawner.get_spawns(),
            |building| {
                super::types::building_status(world, &self.units, &self.combat, building, &self.state)
                    == BlockStatus::NoInput
            },
        );
    }
}

impl WorldPathfinder {
    pub(crate) fn register_events(events: &SimulationEventBus) {
        events.on(&EventListener::<SimulationEvents, TilePreChangeEvent>::new(
            |_, context, event| {
                if context.state.is_editor() {
                    return Ok(());
                }
                let world = &*context.world;
                let tile = world.resolve_tile(event.tile.as_ref().unwrap());
                let adapter = WorldPathAdapter {
                    world,
                    rules: &context.state.rules,
                    status_damage: &|id| context.units.status_effects[id as usize].damage,
                    building_solid: &|building| world.building_solid(building),
                };
                let (x, y) = (tile.x as i32, tile.y as i32);
                if let Some(detached) = context.detached_buildings.first() {
                    let packed = DetachedPathWorld { adapter: &adapter, detached };
                    context.paths.pathfinder.tile_pre_change(&packed, x, y);
                } else {
                    context.paths.pathfinder.tile_pre_change(&adapter, x, y);
                }
                Ok(())
            },
        ));
        events.on(&EventListener::<SimulationEvents, TileChangeEvent>::new(
            |_, context, event| {
                let world = &*context.world;
                let tile = world.resolve_tile(event.tile.as_ref().unwrap());
                let units = &mut *context.units.world;
                let control = &mut units.ai.control_pathfinder;
                if context.state.is_editor() || context.net.client() {
                    for linked in Self::linked_tiles(world, tile) {
                        control.update_single_tile(linked.x as i32, linked.y as i32);
                    }
                    return Ok(());
                }
                let adapter = WorldPathAdapter {
                    world,
                    rules: &context.state.rules,
                    status_damage: &|id| units.status_effects[id as usize].damage,
                    building_solid: &|building| world.building_solid(building),
                };
                if let Some(detached) = context.detached_buildings.first() {
                    context.paths.update_tile_with_detached(&adapter, tile, detached, control, false);
                } else {
                    context.paths.update_tile(&adapter, tile, control, false);
                }
                Ok(())
            },
        ));
        events.run(Trigger::Update, |_, context| {
            let units = &mut *context.units.world;
            let world = &*context.world;
            units.ai.control_pathfinder.expire_requests(world, context.state.update_id, |reference| {
                crate::entities::unit_ref::resolve_parts(
                    &units.units,
                    &units.block_units,
                    &units.retired_units,
                    &world.payloads.states,
                    &world.retired_buildings,
                    reference,
                    None,
                ).added
            });
            Ok(())
        });
    }

    pub fn new(adapter: &WorldPathAdapter<'_>) -> Self {
        Self {
            pathfinder: Pathfinder::new(adapter),
            core_fields: RefCell::new(BTreeMap::new()),
        }
    }

    /// WorldLoadEvent always rebuilds the grid, including same-size maps whose
    /// change counters have been reset to the same values by World.end_map_load.
    pub fn world_loaded(&mut self, adapter: &WorldPathAdapter<'_>) {
        let last_refresh_time = self.pathfinder.last_refresh_time;
        *self = Self::new(adapter);
        self.pathfinder.last_refresh_time = last_refresh_time;
    }

    pub fn ensure_core_field(
        &self,
        adapter: &WorldPathAdapter<'_>,
        state: &GameState,
        spawns: &[TilePosition],
        team: TeamId,
        cost: PathCost,
        no_input: impl Fn(&Building) -> bool,
    ) -> RefMut<'_, Flowfield> {
        self.pathfinder.get_field(
            team,
            cost,
            super::pathfinder::FIELD_CORE,
            0,
            || {
                let mut fields = self.core_fields.borrow_mut();
                let target = fields
                    .entry((team, cost))
                    .or_insert_with(EnemyCoreField::new);
                adapter.core_targets(target, team, state, spawns, no_input)
            },
        )
    }

    pub fn refresh_core_targets(
        &mut self,
        adapter: &WorldPathAdapter<'_>,
        state: &GameState,
        spawns: &[TilePosition],
        no_input: impl Fn(&Building) -> bool,
    ) {
        self.pathfinder.refresh_targets(|team, cost, kind| {
            assert_eq!(kind, super::pathfinder::FIELD_CORE);
            let target = self.core_fields.get_mut().get_mut(&(team, cost)).unwrap();
            adapter.core_targets(target, team, state, spawns, &no_input)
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
        let tile = adapter.world.resolve_tile(tile.reference());
        if adapter.world.resolve_block(&tile.block).is_multiblock() {
            let packed = DetachedPathWorld { adapter, detached };
            self.update_tile_packed(adapter, tile, &packed, control, false);
        } else {
            let packed = SourceTilePathWorld {
                adapter,
                tile,
                detached,
            };
            self.update_tile_packed(adapter, tile, &packed, control, false);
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
        let linked = Self::linked_tiles(adapter.world, tile);
        self.pathfinder.update_tile(
            packed_world,
            linked.iter().map(|tile| (tile.x as i32, tile.y as i32)),
        );
        for linked in linked {
            control.update_single_tile(linked.x as i32, linked.y as i32);
        }
    }

    fn linked_tiles<'a>(world: &'a World, tile: &'a Tile) -> Vec<&'a Tile> {
        let block = world.resolve_block(&tile.block);
        if block.is_multiblock() {
            (0..block.size)
                .flat_map(|dx| {
                    (0..block.size).filter_map(move |dy| {
                        world.tile(
                            tile.x as i32 + dx + block.size_offset,
                            tile.y as i32 + dy + block.size_offset,
                        )
                    })
                })
                .collect()
        } else {
            vec![tile]
        }
    }
}
