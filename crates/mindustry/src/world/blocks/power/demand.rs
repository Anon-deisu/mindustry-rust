// Source: core/src/mindustry/world/consumers/ConsumePower.java
// Source: core/src/mindustry/world/blocks/power/PowerGraph.java
use crate::{
    core::World,
    entities::{Unit, UnitWorld},
    game::GameState,
    world::{
        Building,
        blocks::{
            defense::runtime::{DefenseBlock, DefenseState},
            distribution::runtime::{LogisticsBlock, LogisticsState, world_power_payload},
            payloads::{BuildPayload, runtime::PayloadState},
        },
        building_ref::find_in_unit,
    },
};

/// A live graph and the power bar read the same unit plans, limits and game
/// tick. The detached unit may itself own the building being queried.
#[derive(Clone, Copy)]
pub(crate) struct DemandContext<'a> {
    pub units: &'a UnitWorld,
    pub game: &'a GameState,
    pub detached_unit: Option<&'a Unit>,
}

/// PowerGraph already checked shouldConsumePower (availability of other
/// inputs). ConsumePower additionally calls the concrete shouldConsume now.
pub(crate) fn requested_power(
    world: &World,
    building: &Building,
    context: Option<DemandContext<'_>>,
) -> f32 {
    let reference = &building.reference;
    let payload = if world
        .buildings
        .get(&building.id)
        .is_some_and(|owner| owner.reference == *reference)
    {
        None
    } else if let Some(context) = context {
        context
            .detached_unit
            .and_then(|unit| find_in_unit(unit, reference))
            .or_else(|| {
                world
                    .building_ref_parts(context.units)
                    .find_payload(reference)
            })
    } else {
        world_power_payload(world, reference)
    };
    requested_power_from_state(world, building, payload, context)
}

pub(crate) fn requested_power_from_state(
    world: &World,
    building: &Building,
    payload: Option<&BuildPayload>,
    context: Option<DemandContext<'_>>,
) -> f32 {
    let block = world.resolve_block(&building.block);
    let power = block.cons_power.as_ref().unwrap().power();
    if power.buffered {
        return power.requested_power(building, false);
    }
    let reference = &building.reference;
    let kind = building.block.object_id();
    let should_consume = if world.production.blocks.contains_key(&kind) {
        let env = match context {
            Some(context) => &context.game.env_attrs,
            None => &world.logistics.power_environment.attributes,
        };
        match payload {
            Some(payload) => world.production.payload_should_consume(
                building,
                payload.production.as_deref().unwrap(),
                block,
                env,
            ),
            None => world
                .production
                .production_should_consume(building, block, env),
        }
    } else if world.defense.handles(&building.block) {
        defense_demand(world, building, payload, context)
    } else if world.cargo.definitions.contains_key(&kind) {
        match payload {
            Some(payload) => payload.cargo.as_ref().unwrap().borrow().should_consume(building),
            None => world.cargo.state_ref(reference).borrow().should_consume(building),
        }
    } else if world.payloads.definitions.contains_key(&kind) {
        let state = match payload {
            Some(payload) => payload.payloads.as_deref().unwrap(),
            None => &world.payloads.states[&building.id],
        };
        if let Some(requested) = world
            .payloads
            .payload_requested_power(building, state, &world.blocks)
        {
            return requested;
        }
        match (state, context) {
            (PayloadState::Units(_), Some(context)) => world.payloads.payload_should_consume(
                world, building, state, context.units, context.game,
            ),
            _ => building.should_consume(),
        }
    } else {
        let state = match payload {
            Some(payload) => payload.logistics.as_deref(),
            None => world.logistics.states.get_ref(reference),
        };
        logistics_should_consume(world, building, state)
    };
    power.requested_power(building, should_consume)
}

pub(crate) fn logistics_should_consume(
    world: &World,
    building: &Building,
    state: Option<&LogisticsState>,
) -> bool {
    match (world.logistics.definition(&building.block).as_deref(), state) {
        (Some(LogisticsBlock::LaunchPad(config)), Some(LogisticsState::LaunchPad(state))) => {
            state.should_consume(config)
        }
        (_, Some(state)) => state.should_consume(building),
        _ => building.should_consume(),
    }
}

pub(crate) fn defense_demand(
    world: &World,
    building: &Building,
    payload: Option<&BuildPayload>,
    context: Option<DemandContext<'_>>,
) -> bool {
    let turrets = &world.defense.turrets;
    let id = &building.id;
    let (defense, turret, point, tractor) = match payload {
        Some(payload) => {
            let state = payload.defense.as_deref().unwrap();
            (
                state.defense.as_ref(),
                state.turret.as_ref(),
                state.point.as_ref(),
                state.tractor.as_ref(),
            )
        }
        None => (
            world.defense.states.get(id),
            turrets.states.get(id),
            turrets.point_states.get(id),
            turrets.tractor_states.get(id),
        ),
    };
    if let Some(turret) = turret {
        return turret.should_consume(
            &turrets.blocks[&building.block.object_id()].borrow(),
            building,
        );
    }
    if let Some(point) = point {
        return point.should_consume(building);
    }
    if let Some(tractor) = tractor {
        return tractor.should_consume(building);
    }
    match (defense, context) {
        (Some(DefenseState::BuildTurret(state)), Some(context)) => {
            let unit = context
                .units
                .resolve_ref(world, &state.unit, context.detached_unit);
            !unit.plans.is_empty()
                && !building.is_heal_suppressed(
                    world.resolve_block(&building.block).suppressable,
                    world.time,
                )
        }
        (Some(DefenseState::RepairTurret(state)), _) => world
            .resolve_block(&building.block)
            .cons_power
            .as_ref()
            .unwrap()
            .power()
            .repair_demand(building, state),
        (Some(DefenseState::RepairTower(state)), _) => state.should_consume(),
        (Some(DefenseState::Regen(state)), _) => state.should_consume(),
        (Some(DefenseState::Shockwave(state)), _) => {
            let definition = world.defense.blocks[&building.block.object_id()].borrow();
            let DefenseBlock::Shockwave(config) = &*definition else {
                unreachable!()
            };
            state.should_consume(config)
        }
        _ => building.should_consume(),
    }
}
