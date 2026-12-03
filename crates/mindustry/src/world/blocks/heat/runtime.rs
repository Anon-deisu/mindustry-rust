// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/heat/HeatConductor.java
use crate::{
    core::World,
    world::{
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            heat::HeatBlock,
            production::ProductionBlock,
        },
        Building, Tile, TILE_SIZE,
    },
    ContentId, EntityId, TeamId, TilePosition,
};
use std::collections::BTreeSet;

pub struct HeatState {
    pub heat: f32,
    pub side_heat: [f32; 4],
    pub came_from: BTreeSet<EntityId>,
    pub last_update: i64,
}
impl Default for HeatState {
    fn default() -> Self {
        Self {
            heat: 0.0,
            side_heat: [0.0; 4],
            came_from: BTreeSet::new(),
            last_update: -1,
        }
    }
}

pub fn calculate_heat(
    world: &mut World,
    source: &Building,
    track_cycles: bool,
) -> (f32, [f32; 4], BTreeSet<EntityId>) {
    calculate(world, &HeatGeometry::from(source), track_cycles)
}

/// A read-only geometric view keeps the canonical Building present during recursion.
struct HeatGeometry {
    id: EntityId,
    team: TeamId,
    block: ContentId,
    x: f32,
    y: f32,
    proximity: Vec<TilePosition>,
}
impl From<&Building> for HeatGeometry {
    fn from(building: &Building) -> Self {
        Self {
            id: building.id,
            team: building.team,
            block: building.block,
            x: building.x,
            y: building.y,
            proximity: building.proximity.clone(),
        }
    }
}
fn calculate(
    world: &mut World,
    source: &HeatGeometry,
    track_cycles: bool,
) -> (f32, [f32; 4], BTreeSet<EntityId>) {
    let mut heat = 0.0;
    let mut side_heat = [0.0; 4];
    let mut came_from = BTreeSet::new();
    if track_cycles {
        let state = world.production.heat_states.get_mut(&source.id).unwrap();
        state.side_heat = [0.0; 4];
        state.came_from.clear();
    }
    for position in &source.proximity {
        let Some(other) = world.build_at(*position) else {
            continue;
        };
        if other.team != source.team {
            continue;
        }
        let (split, conductor_state, neighbor_heat) =
            match world.production.blocks.get(&other.block) {
                Some(ProductionBlock::HeatProducer(_)) => {
                    (false, None, world.production.heat_states[&other.id].heat)
                }
                Some(ProductionBlock::HeatConductor(block)) => {
                    let state = &world.production.heat_states[&other.id];
                    (block.split_heat, Some(state), state.heat)
                }
                _ => {
                    let Some(LogisticsBlock::NuclearReactor(config)) =
                        world.logistics.definitions.get(&other.block)
                    else {
                        continue;
                    };
                    let LogisticsState::NuclearReactor(state) =
                        world.logistics.states.get_ref(&other.reference).unwrap()
                    else {
                        unreachable!("nuclear reactor state matches its registered definition")
                    };
                    (false, None, state.heat_block(config).heat())
                }
            };
        let conductor = conductor_state.is_some();
        let relative = Tile::relative_float(source.x, source.y, other.x, other.y) as i32;
        let other_block = world.block(other.block);
        if !other_block.rotate
            || (!split && (relative + 2) % 4 == other.rotation)
            || (split && relative != other.rotation)
        {
            let id = other.id;
            let source_size = world.block(source.block).size;
            if !conductor_state.is_some_and(|state| state.came_from.contains(&source.id)) {
                let diff = (other.x - source.x).abs().min((other.y - source.y).abs()) / TILE_SIZE;
                let contact_points = ((source_size as f32 / 2.0 + other_block.size as f32 / 2.0
                    - diff) as i32)
                    .min(other_block.size.min(source_size));
                let mut add = neighbor_heat / other_block.size as f32 * contact_points as f32;
                if split {
                    add /= 3.0;
                }
                side_heat[relative.rem_euclid(4) as usize] += add;
                heat += add;
            }
            if track_cycles {
                came_from.insert(id);
                if let Some(state) = conductor_state {
                    came_from.extend(state.came_from.iter().copied());
                }
                world
                    .production
                    .heat_states
                    .get_mut(&source.id)
                    .unwrap()
                    .came_from = came_from.clone();
            }
            // The source intentionally reads the old neighbor heat before updating it.
            if conductor {
                update_conductor(world, id);
            }
        }
    }
    (heat, side_heat, came_from)
}

pub fn update_conductor(world: &mut World, id: EntityId) {
    let update_id = world.production.update_id;
    let state = world.production.heat_states.get_mut(&id).unwrap();
    if state.last_update == update_id {
        return;
    }
    state.last_update = update_id;
    let building = &world.buildings[&id];
    let geometry = HeatGeometry::from(building);
    let result = if building.enabled {
        Some(calculate(world, &geometry, true))
    } else {
        None
    };
    let state = world.production.heat_states.get_mut(&id).unwrap();
    match result {
        Some((heat, side_heat, came_from)) => {
            state.heat = heat;
            state.side_heat = side_heat;
            state.came_from = came_from;
        }
        None => state.heat = 0.0,
    }
}
