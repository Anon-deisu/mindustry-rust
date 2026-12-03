// Source: core/src/mindustry/core/Logic.java (BlockDestroyEvent listeners)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (addPlan)
// Source: core/src/mindustry/service/GameService.java (BlockDestroyEvent listener)
use super::{BlockPlan, GameState, team::DERELICT};
use crate::{
    EntityId, TeamId, TilePosition, core::World, io::type_io::Object, type_::Planet,
    world::build::BuildEnvironment,
};
use std::rc::Rc;

/// The source event keeps a Tile object, including Vars.emptyTile for payloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceTileRef {
    World(TilePosition),
    Empty,
}
impl From<TilePosition> for SourceTileRef {
    fn from(position: TilePosition) -> Self {
        Self::World(position)
    }
}
impl SourceTileRef {
    pub fn position(self) -> TilePosition {
        match self {
            Self::World(position) => position,
            Self::Empty => {
                let value = i16::MAX as i32 - 20;
                (value << 16) | value
            }
        }
    }
    pub fn block(self, world: &World) -> crate::ContentId {
        match self {
            Self::World(position) => world.tile_at(position).unwrap().block,
            Self::Empty => crate::content::Blocks::AIR,
        }
    }
    pub fn building(self, world: &World) -> Option<EntityId> {
        match self {
            Self::World(position) => world.tile_at(position).unwrap().build,
            Self::Empty => None,
        }
    }
    pub fn team(self, world: &World) -> TeamId {
        self.building(world)
            .map_or(DERELICT, |id| world.buildings[&id].team)
    }
}

/// The first Logic BlockDestroyEvent listener. It runs while the old tile,
/// building configuration, and construction state still exist.
pub fn record_ghost_plan(
    world: &World,
    environment: &BuildEnvironment<'_>,
    tile: impl Into<SourceTileRef>,
) -> Result<(), String> {
    if !environment.state.rules.ghost_blocks {
        return Ok(());
    }
    let tile = tile.into();
    let Some(building) = tile.building(world) else {
        return Ok(());
    };
    if !world.block(tile.block(world)).rebuildable {
        return Ok(());
    }
    add_plan(world, environment, building, true, false)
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
        world, environment, &world.buildings[&id], world.construction.states.get(&id),
        check_previous, ignore_conditions, || world.building_configuration(id),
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
        world, environment, building, construction, check_previous, ignore_conditions,
        || crate::world::building_configuration::configuration_for_reference(world, units, reference)
            .map_err(|error| error.to_string()),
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
    let block = world.block(building.block);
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

    let mut to_add = building.block;
    let mut override_config = None;
    if let Some(construct) = construction {
        if world.block(construct.current).synthetic() && construct.was_constructing {
            to_add = construct.current;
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
    world: &World,
    state: &mut GameState,
    planets: &mut [Planet],
    network_client: bool,
    tile: impl Into<SourceTileRef>,
) {
    let tile = tile.into();
    let team = tile.team(world);
    let block = tile.block(world);
    let own_team = team == state.rules.default_team;
    if own_team {
        state.stats.buildings_destroyed = state.stats.buildings_destroyed.wrapping_add(1);
    } else {
        let count = state.stats.destroyed_block_count.entry(block).or_default();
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
        let count = counts.entry(block).or_default();
        *count = count.wrapping_add(1);
    }
}

/// GameService's listener receives the active platform's existing statistics.
/// Its source campaign predicate has no network-client or team-AI exclusion.
pub fn record_service_destroyed_stat(
    world: &World,
    state: &GameState,
    stats: &mut crate::service::StatState,
    player_team: TeamId,
    tile: impl Into<SourceTileRef>,
) {
    let team = tile.into().team(world);
    if state.is_campaign() && team != player_team {
        stats.increment(crate::service::SStat::BlocksDestroyed);
    }
}
