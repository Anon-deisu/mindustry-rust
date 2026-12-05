// Source: core/src/mindustry/core/Logic.java (BlockDestroyEvent listeners)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (addPlan)
// Source: core/src/mindustry/service/GameService.java (BlockDestroyEvent listener)
use super::{BlockPlan, GameState};
use crate::{
    EntityId, TeamId, TilePosition, core::World, io::type_io::Object, type_::Planet,
    world::build::BuildEnvironment,
};
use std::rc::Rc;

/// Logic.checkOverlappingPlans mutates the original plan objects before removing
/// their entries from the team queue; builders may still retain those objects.
pub fn check_overlapping_plans(
    world: &World,
    state: &mut GameState,
    team: TeamId,
    tile: &crate::world::TileRef,
) {
    let tile = world.resolve_tile(tile);
    let bounds = crate::world::build::Build::bounds(
        world.resolve_block(&tile.block),
        tile.x as i32,
        tile.y as i32,
    );
    state
        .teams
        .get_mut(team)
        .plans
        .borrow_mut()
        .retain(|reference| {
            let mut plan = reference.borrow_mut();
            let overlaps = bounds.overlaps(crate::world::build::Build::bounds(
                world.resolve_block(&plan.block),
                plan.x as i32,
                plan.y as i32,
            ));
            if overlaps {
                plan.removed = true;
            }
            !overlaps
        });
}

/// The source event retains the original Tile, including the canonical emptyTile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceTileRef(crate::world::TileRef);
impl From<crate::world::TileRef> for SourceTileRef {
    fn from(tile: crate::world::TileRef) -> Self {
        Self(tile)
    }
}
impl From<&SourceTileRef> for SourceTileRef {
    fn from(tile: &SourceTileRef) -> Self {
        tile.clone()
    }
}
impl SourceTileRef {
    pub fn reference(&self) -> &crate::world::TileRef {
        &self.0
    }
    pub fn position(&self) -> TilePosition {
        self.0.pos()
    }
    pub fn is_empty(&self, world: &World) -> bool {
        self.0 == world.empty_tile_ref()
    }
    pub fn block(&self, world: &World) -> crate::ctype::ContentRef {
        world.resolve_tile(&self.0).block.clone()
    }
    pub fn building(&self, world: &World) -> Option<EntityId> {
        world.resolve_tile(&self.0).build_id()
    }
    pub fn building_ref<'a>(&self, world: &'a World) -> Option<&'a crate::world::BuildingRef> {
        world.resolve_tile(&self.0).build.as_ref()
    }
}

/// The first Logic BlockDestroyEvent listener. It runs while the old tile,
/// building configuration, and construction state still exist.
pub fn record_ghost_plan(
    world: &World,
    environment: &BuildEnvironment<'_>,
    units: &crate::entities::UnitWorld,
    tile: &SourceTileRef,
    detached_buildings: &[&crate::world::Building],
    detached_units: &[&crate::entities::Unit],
) -> Result<(), String> {
    if !environment.state.rules.ghost_blocks {
        return Ok(());
    }
    let Some(reference) = tile.building_ref(world) else {
        return Ok(());
    };
    if !world.resolve_block(&tile.block(world)).rebuildable {
        return Ok(());
    }
    let parts = world.building_ref_parts(units);
    let building = parts.resolve(reference, detached_buildings, detached_units, &[]);
    let payload = detached_units
        .iter()
        .find_map(|unit| crate::world::building_ref::find_in_unit(unit, reference))
        .or_else(|| parts.find_payload(reference));
    let construction = match payload {
        Some(payload) => payload.construction.as_deref(),
        None => world.construction.states.get(&building.id),
    };
    add_plan_from_building(
        world,
        environment,
        building,
        construction,
        true,
        false,
        || {
            crate::world::building_configuration::configuration_for_reference_detached(
                world,
                units,
                reference,
                detached_buildings,
                detached_units,
            )
            .map_err(|error| error.to_string())
        },
    )
}

/// Adds the original BlockPlan object to the canonical team's front queue.
/// `override_config` keeps the construction configuration's shared identity.
pub fn add_plan(
    world: &World,
    environment: &BuildEnvironment<'_>,
    id: EntityId,
    check_previous: bool,
    ignore_conditions: bool,
) -> Result<(), String> {
    add_plan_from_building(
        world,
        environment,
        &world.buildings[&id],
        world.construction.states.get(&id),
        check_previous,
        ignore_conditions,
        || world.building_configuration(id),
    )
}

/// Control retains the actual Building across Reset and calls addPlan before
/// Tile.setBlock invokes its supplier. Read configuration from that same owner.
pub fn add_plan_ref(
    world: &World,
    environment: &BuildEnvironment<'_>,
    units: &crate::entities::UnitWorld,
    reference: &crate::world::BuildingRef,
    check_previous: bool,
    ignore_conditions: bool,
) -> Result<(), String> {
    let parts = world.building_ref_parts(units);
    let building = parts.resolve(reference, &[], &[], &[]);
    let construction = match parts.find_payload(reference) {
        Some(payload) => payload.construction.as_deref(),
        None => world.construction.states.get(&building.id),
    };
    add_plan_from_building(
        world,
        environment,
        building,
        construction,
        check_previous,
        ignore_conditions,
        || {
            crate::world::building_configuration::configuration_for_reference(
                world, units, reference,
            )
            .map_err(|error| error.to_string())
        },
    )
}

fn add_plan_from_building(
    world: &World,
    environment: &BuildEnvironment<'_>,
    building: &crate::world::Building,
    construction: Option<&crate::world::blocks::construct_block::ConstructState>,
    check_previous: bool,
    ignore_conditions: bool,
    configuration: impl FnOnce() -> Result<Object, String>,
) -> Result<(), String> {
    let block = world.resolve_block(&building.block);
    let state = environment.state;
    if !ignore_conditions
        && (!block.rebuildable
            || (building.team == state.rules.default_team
                && state.is_campaign()
                && !block.is_visible(
                    &state.rules,
                    Some(environment.visibility),
                    environment.advanced_launch_pad_unlocked,
                )))
    {
        return Ok(());
    }

    let mut to_add = building.block.clone();
    let mut override_config = None;
    if let Some(construct) = construction {
        if world.resolve_block(&construct.current).synthetic() && construct.was_constructing {
            to_add = construct.current.clone();
            override_config = construct.last_config.clone();
        } else {
            return Ok(());
        }
    }

    let team = state.teams.get(building.team).unwrap();
    let mut plans = team.plans.borrow_mut();
    if check_previous {
        if let Some(index) = plans.iter().position(|plan| {
            let plan = plan.borrow();
            plan.x as i32 == building.tile_x() && plan.y as i32 == building.tile_y()
        }) {
            plans.remove(index);
        }
    }
    let config = match override_config {
        Some(config) => Some(config),
        None => match configuration()? {
            Object::Null => None,
            value => Some(Rc::new(value)),
        },
    };
    plans.push_front(
        BlockPlan {
            x: building.tile_x() as i16,
            y: building.tile_y() as i16,
            rotation: building.rotation as i16,
            block: to_add,
            config,
            removed: false,
        }
        .into(),
    );
    Ok(())
}

/// Logic's third BlockDestroyEvent listener. The AI core-clear listener is
/// invoked between this and record_ghost_plan by the synchronous dispatcher.
pub fn record_destroyed_stats(
    state: &mut GameState,
    planets: &mut [Planet],
    network_client: bool,
    team: TeamId,
    block: &crate::ctype::ContentRef,
) {
    let own_team = team == state.rules.default_team;
    if own_team {
        state.stats.buildings_destroyed = state.stats.buildings_destroyed.wrapping_add(1);
    } else {
        let count = state.stats.destroyed_block_count.entry(block.clone()).or_default();
        *count = count.wrapping_add(1);
    }
    if state.is_campaign() && !network_client {
        let planet_id = state.get_planet() as usize;
        let stats_id = planets[planet_id]
            .stat_parent
            .map_or(planet_id, |id| id as usize);
        let stats = &mut planets[stats_id].campaign_stats;
        let counts = if own_team {
            &mut stats.buildings_destroyed
        } else {
            &mut stats.enemy_buildings_destroyed
        };
        let count = counts.entry(block.clone()).or_default();
        *count = count.wrapping_add(1);
    }
}

/// GameService's listener receives the active platform's existing statistics.
/// Its source campaign predicate has no network-client or team-AI exclusion.
pub fn record_service_destroyed_stat(
    state: &GameState,
    stats: &mut crate::service::StatState,
    player_team: TeamId,
    team: TeamId,
) {
    if state.is_campaign() && team != player_team {
        stats.increment(crate::service::SStat::BlocksDestroyed);
    }
}
