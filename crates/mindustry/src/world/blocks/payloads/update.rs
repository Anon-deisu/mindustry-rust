// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
use super::{
    BlockProducer, BuildPayload, Payload, PayloadBlock, PayloadConveyor, PayloadConveyorState,
    PayloadDefinition, PayloadRuntime, PayloadRuntimeError, PayloadState,
};
use crate::{
    ai::types::ControllerState,
    arc::math::{Mathf, Vec2},
    core::World,
    entities::unit_world::UnitWorld,
    game::GameState,
    world::{
        consumers::{ConsumeItems, Consumer, ConsumerContext, ConsumptionState},
        TILE_SIZE,
    },
    ContentId, EntityId,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum PayloadEvent {
    ProducedBlock {
        building: EntityId,
        block: ContentId,
        x: f32,
        y: f32,
        size: f32,
    },
    Incinerate {
        building: EntityId,
        effect: String,
        sound: String,
        x: f32,
        y: f32,
    },
    SyncBuilding(EntityId),
    Deconstruct {
        block: ContentId,
        x: f32,
        y: f32,
        size: f32,
    },
}

impl PayloadRuntime {
    pub fn after_handle_payload(
        world: &mut World,
        units: &mut UnitWorld,
        game: &GameState,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
        id: EntityId,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        if matches!(
            world.payloads.states.get(&id),
            Some(PayloadState::Router(_))
        ) {
            Self::pick_next(world, units, game, controllers, id, delta)?;
        }
        Ok(())
    }
    pub fn update_one(
        world: &mut World,
        units: &mut UnitWorld,
        game: &GameState,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
        id: EntityId,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let definition = world.payloads.definitions[&world.buildings[&id].block].clone();
        if let Some(payload) = world.payloads.states.get_mut(&id).unwrap().take() {
            match payload.update(world, &game.rules, None, Some(id), delta) {
                Ok(payload) => {
                    if !payload.is_dead() {
                        world.payloads.states.get_mut(&id).unwrap().put(payload);
                    }
                }
                Err((error, payload)) => {
                    world.payloads.states.get_mut(&id).unwrap().put(payload);
                    return Err(error);
                }
            }
        }
        match definition {
            PayloadDefinition::Conveyor(block) => {
                Self::update_conveyor(world, units, game, controllers, id, &block, delta)?
            }
            PayloadDefinition::Router(block) => {
                Self::update_conveyor(world, units, game, controllers, id, &block.conveyor, delta)?;
                let rotation = world.buildings[&id].rotation as f32 * 90.0;
                let PayloadState::Router(state) = world.payloads.states.get_mut(&id).unwrap()
                else {
                    unreachable!()
                };
                state.control_time -= delta;
                state.smooth_rot = Mathf::slerp_delta(state.smooth_rot, rotation, 0.2, delta);
            }
            PayloadDefinition::Block(_) => {}
            PayloadDefinition::Constructor(constructor) => {
                Self::update_producer(
                    world,
                    units,
                    game,
                    controllers,
                    id,
                    &constructor.producer,
                    delta,
                )?;
            }
            PayloadDefinition::SingleBlockProducer(producer) => {
                Self::update_producer(
                    world,
                    units,
                    game,
                    controllers,
                    id,
                    &producer.producer,
                    delta,
                )?;
            }
            PayloadDefinition::Loader(block) => {
                let PayloadState::Loader(state) = &world.payloads.states[&id] else {
                    unreachable!()
                };
                if state.should_export(&world.buildings[&id], &world.blocks) {
                    Self::move_out(world, units, game, controllers, id, &block.payload, delta)?;
                } else {
                    let mut state = world.payloads.states.remove(&id).unwrap();
                    let PayloadState::Loader(loader) = &mut state else {
                        unreachable!()
                    };
                    let mut building = world.buildings.remove(&id).unwrap();
                    let result =
                        if loader
                            .base
                            .move_in_payload(&building, &block.payload, delta, true)
                        {
                            block.load_contents(world, &mut building, loader, delta)
                        } else {
                            Ok(())
                        };
                    world.buildings.insert(id, building);
                    world.payloads.states.insert(id, state);
                    result?;
                }
            }
            PayloadDefinition::Unloader(block) => {
                let PayloadState::Unloader(state) = world.payloads.states.get_mut(&id).unwrap()
                else {
                    unreachable!()
                };
                state.last_output_power = 0.0;
                if state.should_export(&world.blocks) {
                    let Payload::Build(payload) = state.loader.base.payload.as_ref().unwrap()
                    else {
                        unreachable!()
                    };
                    let payload_block = &world.blocks[payload.build.block as usize];
                    if payload_block.instant_deconstruct {
                        world.payloads.events.push(PayloadEvent::Deconstruct {
                            block: payload_block.id,
                            x: world.buildings[&id].x,
                            y: world.buildings[&id].y,
                            size: payload_block.size as f32,
                        });
                        state.loader.base.payload = None;
                    } else {
                        Self::move_out(
                            world,
                            units,
                            game,
                            controllers,
                            id,
                            &block.loader.payload,
                            delta,
                        )?;
                    }
                } else {
                    let building = world.buildings.get_mut(&id).unwrap();
                    if state.loader.base.move_in_payload(
                        building,
                        &block.loader.payload,
                        delta,
                        true,
                    ) {
                        block.unload_contents(building, state, &world.blocks, world.time, delta);
                    }
                }
                block.dump_contents(world, id, delta);
            }
            PayloadDefinition::Void(block) => {
                let base = &world.buildings[&id];
                let PayloadState::Void(state) = world.payloads.states.get_mut(&id).unwrap() else {
                    unreachable!()
                };
                if state.move_in_payload(base, &block.payload, delta, false)
                    && base.efficiency > 0.0
                {
                    state.payload = None;
                    world.payloads.events.push(PayloadEvent::Incinerate {
                        building: id,
                        effect: block.incinerate_effect,
                        sound: block.incinerate_sound,
                        x: base.x,
                        y: base.y,
                    });
                }
            }
        }
        Ok(())
    }
    pub fn update_consumption(
        world: &mut World,
        id: EntityId,
        delta: f32,
        rules: &crate::game::Rules,
    ) {
        let definition = &world.payloads.definitions[&world.buildings[&id].block];
        let mut block = definition.block().clone();
        let recipe = world.payloads.recipe(id, block.id);
        let producer = matches!(
            definition,
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_)
        );
        if producer {
            // ConsumeItemDynamic obtains the current recipe on every efficiency/trigger call.
            block.consumers.push(Consumer::Items(ConsumeItems::new(
                BlockProducer::requirements(recipe.map(|id| world.block(id)), rules),
            )));
            block.has_consumers = true;
        }
        let base = world.buildings.get_mut(&id).unwrap();
        base.update_time_scale(delta);
        let mut state = ConsumptionState::base(base);
        state.cheating = world.logistics.cheating_teams.contains(&base.team);
        state.should_consume = world
            .payloads
            .payload_should_consume(base, &world.payloads.states[&id]);
        if producer {
            state.should_consume =
                base.enabled && recipe.is_some() && world.payloads.states[&id].payload().is_none();
        }
        base.update_consumption(
            &block,
            delta,
            state,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
    }
    fn update_producer(
        world: &mut World,
        units: &mut UnitWorld,
        game: &GameState,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
        id: EntityId,
        block: &BlockProducer,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let building = &world.buildings[&id];
        let recipe = world.payloads.recipe(id, building.block);
        let producing = recipe.is_some()
            && building.efficiency > 0.0
            && world.payloads.states[&id].payload().is_none();
        let edelta = building.edelta(delta);
        let scaled_delta = building.delta(delta);
        if producing {
            let recipe = recipe.unwrap();
            let build_time = world.block(recipe).build_time;
            let PayloadState::Producer(state) = world.payloads.states.get_mut(&id).unwrap() else {
                unreachable!()
            };
            state.progress += block.build_speed * edelta;
            if state.progress >= build_time {
                let mut consumed = block.payload.block.clone();
                consumed.consumers.push(Consumer::Items(ConsumeItems::new(
                    BlockProducer::requirements(Some(world.block(recipe)), &game.rules),
                )));
                let building = world.buildings.get_mut(&id).unwrap();
                building.consume(
                    &consumed,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                let (team, x, y) = (building.team, building.x, building.y);
                let graph = crate::world::blocks::power::PowerGraph::new();
                let graph_id = graph.id();
                world.logistics.graphs.insert(graph_id, graph);
                let mut payload = BuildPayload::new(
                    world.block(recipe),
                    team,
                    (world.item_count, world.liquid_count),
                    graph_id,
                );
                payload.initialize_state(world);
                let payload = Payload::Build(payload);
                let size = payload.size(&world.blocks) / TILE_SIZE;
                let PayloadState::Producer(state) = world.payloads.states.get_mut(&id).unwrap()
                else {
                    unreachable!()
                };
                state.payload.payload = Some(payload);
                state.payload.pay_vector = Vec2::new(0.0, 0.0);
                state.progress %= 1.0;
                world.payloads.events.push(PayloadEvent::ProducedBlock {
                    building: id,
                    block: recipe,
                    x,
                    y,
                    size,
                });
            }
        }
        let PayloadState::Producer(state) = world.payloads.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        state.heat +=
            (if producing { 1.0 } else { 0.0 } - state.heat) * (0.15 * delta).clamp(0.0, 1.0);
        state.time += state.heat * scaled_delta;
        Self::move_out(world, units, game, controllers, id, &block.payload, delta)
    }
    pub(crate) fn move_out(
        world: &mut World,
        units: &mut UnitWorld,
        game: &GameState,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
        id: EntityId,
        block: &PayloadBlock,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        if world.payloads.states[&id].payload().is_none() {
            return Ok(());
        }
        let building = &world.buildings[&id];
        let state = world
            .payloads
            .states
            .get_mut(&id)
            .unwrap()
            .block_state_mut();
        let (dest, arrived) = state.approach_out(building, block, delta);
        let distance =
            ((state.pay_vector.x - dest.x).powi(2) + (state.pay_vector.y - dest.y).powi(2)).sqrt();
        let base = &world.buildings[&id];
        let front = world
            .nearby(base.tile, base.rotation)
            .map(|building| building.id);
        let can_dump = front.is_none()
            || front.is_some_and(|front| {
                let b = &world.buildings[&front];
                !world.solid(b.tile_x(), b.tile_y())
            });
        let can_move = front.is_some_and(|front| {
            let b = world.block(world.buildings[&front].block);
            b.outputs_payload || b.accepts_payload
        });
        if can_dump && !can_move {
            push_output(
                world,
                units,
                world.payloads.states[&id].payload().unwrap(),
                1.0 - distance / (block.block.size as f32 * TILE_SIZE / 2.0),
            );
        }
        if arrived {
            if can_move {
                let front = front.unwrap();
                if world.accept_payload(front, id, world.payloads.states[&id].payload().unwrap())? {
                    let payload = world.payloads.states.get_mut(&id).unwrap().take().unwrap();
                    world.handle_payload(front, id, payload)?;
                    Self::after_handle_payload(world, units, game, controllers, front, delta)?;
                }
            } else if can_dump {
                let mut payload = world.payloads.states.get_mut(&id).unwrap().take().unwrap();
                let rotation = payload.rotation();
                let (dx, dy) = (
                    Mathf::cos_deg(rotation) * 0.1,
                    Mathf::sin_deg(rotation) * 0.1,
                );
                payload.set(payload.x() + dx, payload.y() + dy, rotation);
                if let Err(mut payload) = payload.dump(world, units, game, controllers) {
                    payload.set(payload.x() - dx, payload.y() - dy, rotation);
                    world.payloads.states.get_mut(&id).unwrap().put(payload);
                }
            }
        }
        Ok(())
    }
    fn update_conveyor(
        world: &mut World,
        units: &mut UnitWorld,
        game: &GameState,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
        id: EntityId,
        block: &PayloadConveyor,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        Self::update_proximity(world, id, block);
        let building = &world.buildings[&id];
        let enabled = building.enabled;
        {
            let state = world.payloads.states.get_mut(&id).unwrap().conveyor_mut();
            if enabled {
                state.last_interp = state.cur_interp;
                state.cur_interp = state.fract(block);
                if state.last_interp > state.cur_interp {
                    state.last_interp = 0.0;
                }
                state.progress = world.time % block.move_time;
            }
            state.update_payload(block, building);
        }
        if !enabled {
            return Ok(());
        }
        let conveyor = world.payloads.states[&id].conveyor();
        if let Some(payload) = conveyor.item.as_ref().filter(|_| conveyor.next.is_none()) {
            push_output(world, units, payload, conveyor.progress / block.move_time);
        }
        let current = PayloadConveyorState::cur_step(block, world.time);
        let conveyor = world.payloads.states.get_mut(&id).unwrap().conveyor_mut();
        if current > conveyor.step {
            let valid = conveyor.step != -1;
            conveyor.step = current;
            let had = conveyor.item.is_some();
            let transfer = valid && conveyor.step_accepted != current && had;
            if transfer {
                Self::update_proximity(world, id, block);
                let next = world.payloads.states[&id].conveyor().next;
                if let Some(next) = next {
                    let next_block = world.buildings[&next].block;
                    if world.payloads.definitions.contains_key(&next_block) {
                        Self::update_one(world, units, game, controllers, next, delta)?;
                    } else if PayloadRuntime::unported_override(world.block(next_block)) {
                        return Err(PayloadRuntimeError::RuntimeUnavailable(next_block));
                    }
                    let state = world.payloads.states[&id].conveyor();
                    if let Some(next) = state.next {
                        if world.accept_payload(next, id, state.item.as_ref().unwrap())? {
                            let payload =
                                world.payloads.states.get_mut(&id).unwrap().take().unwrap();
                            world.handle_payload(next, id, payload)?;
                            Self::after_handle_payload(
                                world,
                                units,
                                game,
                                controllers,
                                next,
                                delta,
                            )?;
                        }
                    }
                } else if !world.payloads.states[&id].conveyor().blocked {
                    let payload = world.payloads.states.get_mut(&id).unwrap().take().unwrap();
                    match payload.dump(world, units, game, controllers) {
                        Ok(()) => world.payloads.events.push(PayloadEvent::SyncBuilding(id)),
                        Err(payload) => world.payloads.states.get_mut(&id).unwrap().put(payload),
                    }
                }
            }
            if had
                && world.payloads.states[&id].payload().is_some()
                && matches!(world.payloads.states[&id], PayloadState::Router(_))
            {
                Self::pick_next(world, units, game, controllers, id, delta)?;
            }
        }
        Ok(())
    }
    pub fn update_proximity(world: &mut World, id: EntityId, block: &PayloadConveyor) {
        let base = &world.buildings[&id];
        let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][base.rotation.rem_euclid(4) as usize];
        let stride = block.block.size / 2 + 1;
        let next = world
            .build(base.tile_x() + dx * stride, base.tile_y() + dy * stride)
            .filter(|other| {
                let size = world.block(other.block).size;
                (size == block.block.size
                    && base.tile_x() + dx * size == other.tile_x()
                    && base.tile_y() + dy * size == other.tile_y())
                    || (size > block.block.size
                        && if base.rotation % 2 == 0 {
                            (other.y - base.y).abs()
                                <= (size - block.block.size) as f32 * TILE_SIZE / 2.0
                        } else {
                            (other.x - base.x).abs()
                                <= (size - block.block.size) as f32 * TILE_SIZE / 2.0
                        })
            })
            .map(|other| other.id);
        let blocked = world
            .tile(base.tile_x() + dx * stride, base.tile_y() + dy * stride)
            .is_some_and(|tile| {
                world.solid(tile.x as i32, tile.y as i32)
                    && !(world.block(tile.block).outputs_payload
                        || world.block(tile.block).accepts_payload)
            })
            || next.is_some_and(|next| {
                let next = &world.buildings[&next];
                world.block(next.block).rotate && (next.rotation + 2) % 4 == base.rotation
            });
        let state = world.payloads.states.get_mut(&id).unwrap().conveyor_mut();
        state.next = next;
        state.blocked = blocked;
    }
    fn pick_next(
        world: &mut World,
        units: &mut UnitWorld,
        game: &GameState,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
        id: EntityId,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let definition = world.payloads.definitions[&world.buildings[&id].block].clone();
        let PayloadDefinition::Router(block) = definition else {
            unreachable!()
        };
        let PayloadState::Router(state) = &world.payloads.states[&id] else {
            unreachable!()
        };
        if state.conveyor.item.is_some() && state.control_time <= 0.0 {
            if state.matches {
                world.buildings.get_mut(&id).unwrap().rotation = state.rec_dir;
                Self::update_proximity(world, id, &block.conveyor);
            } else {
                let mut rotations = 0;
                loop {
                    let PayloadState::Router(state) = &world.payloads.states[&id] else {
                        unreachable!()
                    };
                    let rec_dir = state.rec_dir;
                    let sorted = state.sorted.is_some();
                    let matches = state.matches;
                    let base = world.buildings.get_mut(&id).unwrap();
                    base.rotation = (base.rotation + 1) % 4;
                    if !matches && sorted && base.rotation == rec_dir {
                        base.rotation += 1;
                    }
                    Self::update_proximity(world, id, &block.conveyor);
                    let next = world.payloads.states[&id].conveyor().next;
                    if let Some(next) = next {
                        if matches!(
                            world.payloads.states.get(&next),
                            Some(PayloadState::Conveyor(_))
                        ) {
                            Self::update_one(world, units, game, controllers, next, delta)?;
                        }
                    }
                    let state = world.payloads.states[&id].conveyor();
                    let retry = state.blocked
                        || state.next.is_none()
                        || !world.accept_payload(
                            state.next.unwrap(),
                            state.next.unwrap(),
                            state.item.as_ref().unwrap(),
                        )?;
                    if !retry {
                        break;
                    }
                    rotations += 1;
                    if rotations >= 4 {
                        break;
                    }
                }
            }
        } else {
            Self::update_proximity(world, id, &block.conveyor);
        }
        Ok(())
    }
}

fn push_output(world: &World, units: &mut UnitWorld, payload: &Payload, progress: f32) {
    if progress < 0.55 {
        return;
    }
    let leg_step = match payload {
        Payload::Unit(unit) => units.unit_type(unit.unit.type_id).allow_leg_step,
        _ => false,
    };
    let size = payload.size(&world.blocks);
    let radius = size / 2.0;
    let (x, y) = (payload.x(), payload.y());
    let scale = (((progress - 0.55) / (1.0 - 0.55)) * 1.1).clamp(0.0, 1.0);
    let ids: Vec<_> = units
        .units
        .values()
        .filter(|unit| {
            unit.x >= x - radius - unit.hit_size / 2.0
                && unit.x <= x + radius + unit.hit_size / 2.0
                && unit.y >= y - radius - unit.hit_size / 2.0
                && unit.y <= y + radius + unit.hit_size / 2.0
        })
        .map(|unit| unit.id)
        .collect();
    for id in ids {
        let unit = &units.units[&id];
        let length = ((unit.x - x).powi(2) + (unit.y - y).powi(2)).sqrt();
        let sum_radius = radius + unit.hit_size / 2.0;
        if unit.is_grounded()
            && units.unit_type(unit.type_id).allow_leg_step == leg_step
            && length < sum_radius
        {
            let mut impulse = Vec2::new(unit.x - x, unit.y - y);
            impulse.set_length((sum_radius - length).min(1.0));
            impulse.scl(scale);
            let unit = units.units.get_mut(&id).unwrap();
            unit.vel.add(impulse);
        }
    }
}
