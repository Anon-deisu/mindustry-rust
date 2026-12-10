// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/heat/HeatConductor.java
use crate::{
    EntityId, TeamId,
    core::World,
    ctype::ContentRef,
    entities::{Unit, UnitCombatAccess},
    world::{
        Building, BuildingRef, TILE_SIZE, Tile,
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            heat::HeatBlock,
            production::ProductionBlock,
        },
    },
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
    access: &mut UnitCombatAccess<'_>,
    source: &Building,
    track_cycles: bool,
    detached_unit: Option<&mut Unit>,
) -> (f32, [f32; 4], BTreeSet<EntityId>) {
    calculate(
        world,
        access,
        &HeatGeometry::from(source),
        track_cycles,
        detached_unit,
        Some(source),
    )
}

/// Same heat algorithm for an original receiver in canonical ownership.
pub fn calculate_heat_ref(world: &mut World, access: &mut UnitCombatAccess<'_>, source: &BuildingRef) -> (f32, [f32; 4], BTreeSet<EntityId>) {
    calculate_heat_ref_with_detached(world, access, source, None)
}

pub fn calculate_heat_ref_with_detached(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    source: &BuildingRef,
    detached_unit: Option<&mut Unit>,
) -> (f32, [f32; 4], BTreeSet<EntityId>) {
    let building = crate::world::blocks::defense::block_unit_world::resolve_building(world, access, source, detached_unit.as_deref(), None);
    let geometry = HeatGeometry::from(building);
    calculate(world, access, &geometry, false, detached_unit, None)
}

/// Geometry is not mutated by recursive HeatConductor.updateHeat. The neighbor
/// entries remain the original Building objects, including retired/payload ones.
struct HeatGeometry {
    reference: BuildingRef,
    id: EntityId,
    team: TeamId,
    block: ContentRef,
    x: f32,
    y: f32,
    proximity: Vec<BuildingRef>,
}
impl From<&Building> for HeatGeometry {
    fn from(building: &Building) -> Self {
        Self {
            reference: building.object_ref(),
            id: building.id,
            team: building.team,
            block: building.block.clone(),
            x: building.x,
            y: building.y,
            proximity: building.proximity.clone(),
        }
    }
}

fn map_owns_heat(world: &World, reference: &BuildingRef, detached: Option<&Building>) -> bool {
    world
        .buildings
        .get(&reference.id())
        .is_some_and(|building| building.reference == *reference)
        || detached.is_some_and(|building| building.reference == *reference)
}

fn heat_state<'a>(
    world: &'a World,
    _access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    _detached_unit: Option<&'a Unit>,
    detached_building: Option<&Building>,
) -> &'a HeatState {
    if map_owns_heat(world, reference, detached_building) {
        return &world.production.heat_states[&reference.id()];
    }
    let payload = world.building_owned_state(reference).unwrap();
    payload.production.as_ref().unwrap().heat.as_ref().unwrap()
}

fn heat_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a mut Unit>,
    detached_building: Option<&Building>,
) -> &'a mut HeatState {
    if map_owns_heat(world, reference, detached_building) {
        return world
            .production
            .heat_states
            .get_mut(&reference.id())
            .unwrap();
    }
    crate::world::blocks::defense::block_unit_world::building_ref_parts_mut(world, access)
        .find_payload(reference, detached_unit, None)
        .unwrap()
        .production
        .as_mut()
        .unwrap()
        .heat
        .as_mut()
        .unwrap()
}

fn calculate(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    source: &HeatGeometry,
    track_cycles: bool,
    mut detached_unit: Option<&mut Unit>,
    detached_building: Option<&Building>,
) -> (f32, [f32; 4], BTreeSet<EntityId>) {
    use crate::world::blocks::defense::block_unit_world::resolve_building;
    let mut heat = 0.0;
    let mut side_heat = [0.0; 4];
    let mut came_from = BTreeSet::new();
    if track_cycles {
        let state = heat_state_mut(
            world,
            access,
            &source.reference,
            detached_unit.as_deref_mut(),
            detached_building,
        );
        state.side_heat = [0.0; 4];
        state.came_from.clear();
    }
    for reference in &source.proximity {
        let other = resolve_building(
            world,
            access,
            reference,
            detached_unit.as_deref(),
            detached_building,
        );
        if other.team != source.team {
            continue;
        }
        let production = world.production.blocks.get(&other.block.object_id()).cloned();
        let production_body = production.as_ref().map(|definition| definition.borrow());
        let (split, conductor_state, neighbor_heat) =
            match production_body.as_deref() {
                Some(ProductionBlock::HeatProducer(_)) => (
                    false,
                    None,
                    heat_state(
                        world,
                        access,
                        reference,
                        detached_unit.as_deref(),
                        detached_building,
                    )
                    .heat,
                ),
                Some(ProductionBlock::HeatConductor(block)) => {
                    let state = heat_state(
                        world,
                        access,
                        reference,
                        detached_unit.as_deref(),
                        detached_building,
                    );
                    (block.split_heat, Some(state), state.heat)
                }
                _ => {
                    let definition = match world.logistics.definitions.get(&other.block.object_id()) {
                        Some(definition) => definition.clone(),
                        None => continue,
                    };
                    let definition_body = definition.borrow();
                    let config = match &*definition_body {
                        config @ (LogisticsBlock::NuclearReactor(_)
                        | LogisticsBlock::HeaterGenerator(_)) => config,
                        _ => continue,
                    };
                    let state =
                        crate::world::blocks::distribution::state_refs::state(
                            world,
                            access,
                            reference,
                            detached_unit.as_deref(),
                            detached_building,
                        )
                        .unwrap();
                    let heat = match (config, state) {
                        (LogisticsBlock::NuclearReactor(config), LogisticsState::NuclearReactor(state)) => {
                            state.heat_block(config).heat()
                        }
                        (LogisticsBlock::HeaterGenerator(config), LogisticsState::HeaterGenerator(state)) => {
                            state.heat_block(config).heat()
                        }
                        _ => unreachable!("heat provider state matches its registered definition"),
                    };
                    (false, None, heat)
                }
            };
        drop(production_body);
        let conductor = conductor_state.is_some();
        let relative = Tile::relative_float(source.x, source.y, other.x, other.y) as i32;
        let other_block = world.resolve_block(&other.block);
        if !other_block.rotate
            || (!split && (relative + 2) % 4 == other.rotation)
            || (split && relative != other.rotation)
        {
            let id = other.id;
            let source_size = world.resolve_block(&source.block).size;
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
                let state = heat_state_mut(
                    world,
                    access,
                    &source.reference,
                    detached_unit.as_deref_mut(),
                    detached_building,
                );
                state.side_heat = side_heat;
                state.came_from.clone_from(&came_from);
            }
            // Java intentionally reads the old neighbor heat before updating it.
            if conductor {
                update_conductor_ref(
                    world,
                    access,
                    reference,
                    detached_unit.as_deref_mut(),
                    detached_building,
                );
            }
        }
    }
    (heat, side_heat, came_from)
}

/// HeatConductor.updateTile for the original body borrowed by production.
/// Placed and payload buildings both reach this after Building.update's gate;
/// their heat state remains in ProductionRuntime for the duration of the update.
pub fn update_conductor(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    building: &Building,
    detached_unit: Option<&mut Unit>,
) {
    update_conductor_ref(
        world,
        access,
        &building.object_ref(),
        detached_unit,
        Some(building),
    );
}

pub fn update_conductor_ref(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    mut detached_unit: Option<&mut Unit>,
    detached_building: Option<&Building>,
) {
    let update_id = world.production.update_id;
    let state = heat_state_mut(
        world,
        access,
        reference,
        detached_unit.as_deref_mut(),
        detached_building,
    );
    if state.last_update == update_id {
        return;
    }
    state.last_update = update_id;
    let building = crate::world::blocks::defense::block_unit_world::resolve_building(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building,
    );
    let geometry = HeatGeometry::from(building);
    let result = if building.enabled {
        Some(calculate(
            world,
            access,
            &geometry,
            true,
            detached_unit.as_deref_mut(),
            detached_building,
        ))
    } else {
        None
    };
    let state = heat_state_mut(world, access, reference, detached_unit, detached_building);
    match result {
        Some((heat, side_heat, came_from)) => {
            state.heat = heat;
            state.side_heat = side_heat;
            state.came_from = came_from;
        }
        None => state.heat = 0.0,
    }
}
