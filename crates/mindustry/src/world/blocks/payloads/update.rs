// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
use super::{
    BlockProducer, Payload, PayloadBlock, PayloadConveyor, PayloadConveyorState, PayloadDefinition,
    PayloadRuntime, PayloadRuntimeError, PayloadState,
};
use crate::{
    ContentId, EntityId,
    arc::math::{Mathf, Vec2, geom::Rect},
    core::World,
    entities::unit_world::UnitWorld,
    game::GameState,
    world::{
        Block, Definition, TILE_SIZE,
        consumers::{ConsumerContext, ConsumptionInputs, ConsumptionState},
    },
};

#[derive(Clone, Debug)]
pub enum PayloadEvent {
    Extra(super::extra_runtime::PayloadExtraEvent),
    UnitCreated(crate::world::blocks::units::UnitProductionEvent),
    UnitAux(crate::world::blocks::units::UnitAuxEvent),
    Incinerate {
        building: EntityId,
        sound: String,
        x: f32,
        y: f32,
    },
}

impl PayloadRuntime {
    pub(crate) fn update_consumption_carried(
        world: &mut World,
        units: &UnitWorld,
        object_id: u64,
        delta: f32,
        game: &GameState,
    ) -> Option<Box<crate::world::consumers::ConsumptionPass>> {
        let (building, state) = {
            let payload = world.retired_buildings.get(&object_id).unwrap();
            (
                payload.build.clone(),
                payload.payloads.as_deref().unwrap(),
            )
        };
        let handle = world.payloads.definitions[&building.block.object_id()].clone();
        let guard = handle.borrow();
        let definition = &*guard;
        let recipe = match definition {
            PayloadDefinition::Constructor(_) => match state {
                PayloadState::Producer(state) => state.recipe.clone(),
                _ => unreachable!(),
            },
            PayloadDefinition::SingleBlockProducer(config) => Some(config.result.clone()),
            _ => None,
        };
        let producer = matches!(
            definition,
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_)
        );
        let requirements = match definition {
            PayloadDefinition::Constructor(config) => Some(config.producer.requirements(
                recipe.as_ref().map(|reference| world.resolve_block(reference)),
                &game.rules,
            )),
            PayloadDefinition::SingleBlockProducer(config) => Some(config.producer.requirements(
                recipe.as_ref().map(|reference| world.resolve_block(reference)),
                &game.rules,
            )),
            _ => None,
        };
        let should_consume = world
            .payloads
            .payload_should_consume(world, &building, state, units, game);
        let producer_empty = state.payload().is_none();
        // UnitAssembler payload requirements are carried in `inputs` and are
        // evaluated by the same ConsumptionInputs pass as item/liquid plans.
        let extra = None;
        let inputs = match definition {
            PayloadDefinition::Units(config) => {
                let PayloadState::Units(state) = state else {
                    unreachable!()
                };
                config.consumption_inputs(state, &game.rules, building.team)
            }
            _ => crate::world::consumers::ConsumptionInputs {
                items: requirements,
                ..crate::world::consumers::ConsumptionInputs::default()
            },
        };
        let payload = world.retired_buildings.get_mut(&object_id).unwrap();
        payload.build.update_time_scale(delta);
        let mut consumption = crate::world::consumers::ConsumptionState::base(&payload.build);
        consumption.cheating = game.rules.teams.get(payload.build.team).cheat;
        consumption.should_consume = if producer {
            payload.build.enabled && recipe.is_some() && producer_empty
        } else {
            should_consume
        };
        payload.build.update_consumption_inputs(
            world.blocks.resolve(&payload.build.block),
            delta,
            consumption,
            crate::world::consumers::ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
            inputs,
            extra,
        )
    }

    pub fn after_handle_payload(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        id: EntityId,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let receiver = world.buildings[&id].object_ref();
        Self::after_handle_payload_ref(world, units, combat, frame, &receiver, delta, None)
    }
    pub fn after_handle_payload_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        receiver: &crate::world::BuildingRef,
        delta: f32,
        detached: Option<&mut crate::entities::Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        if matches!(
            world.payloads.definitions.get(&building.block.object_id()).map(|handle| handle.borrow()),
            Some(ref definition) if matches!(&**definition, PayloadDefinition::Router(_))
        ) {
            Self::pick_next_ref(world, units, combat, frame, receiver, delta, detached)?;
        }
        Ok(())
    }
    pub fn update_one(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        id: EntityId,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let receiver = world.buildings[&id].object_ref();
        Self::update_one_ref(world, units, combat, frame, &receiver, delta, None)
    }
    pub fn update_consumption(
        world: &mut World,
        units: &UnitWorld,
        id: EntityId,
        delta: f32,
        game: &GameState,
    ) -> Option<Box<crate::world::consumers::ConsumptionPass>> {
        let reference = world.buildings[&id].block.clone();
        let handle = world.payloads.definitions[&reference.object_id()].clone();
        let guard = handle.borrow();
        let definition = &*guard;
        let recipe = world.payloads.recipe(id, &reference);
        let producer = matches!(
            definition,
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_)
        );
        let requirements = match definition {
            PayloadDefinition::Constructor(config) => Some(
                config.producer.requirements(
                    recipe
                        .as_ref()
                        .map(|reference| world.resolve_block(reference)),
                    &game.rules,
                ),
            ),
            PayloadDefinition::SingleBlockProducer(config) => Some(
                config.producer.requirements(
                    recipe
                        .as_ref()
                        .map(|reference| world.resolve_block(reference)),
                    &game.rules,
                ),
            ),
            _ => None,
        };
        let should_consume = world.payloads.payload_should_consume(
            world,
            &world.buildings[&id],
            &world.payloads.states[&id],
            units,
            game,
        );
        // UnitAssembler payload requirements are part of `inputs`; the
        // generic consumption pass evaluates them with item/liquid inputs.
        let extra = None;
        let inputs = match definition {
            PayloadDefinition::Units(config) => {
                let PayloadState::Units(state) = &world.payloads.states[&id] else {
                    unreachable!()
                };
                config.consumption_inputs(state, &game.rules, world.buildings[&id].team)
            }
            _ => ConsumptionInputs {
                items: requirements,
                ..ConsumptionInputs::default()
            },
        };
        let building = world.buildings.get_mut(&id).unwrap();
        building.update_time_scale(delta);
        let mut state = ConsumptionState::base(building);
        state.cheating = game.rules.teams.get(building.team).cheat;
        state.should_consume = should_consume;
        if producer {
            state.should_consume = building.enabled
                && recipe.is_some()
                && world.payloads.states[&id].payload().is_none();
        }
        building.update_consumption_inputs(
            world.blocks.resolve(&reference),
            delta,
            state,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
            inputs,
            extra,
        )
    }
    pub(crate) fn move_out(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        id: EntityId,
        definition: &Definition<PayloadDefinition>,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let receiver = world.buildings[&id].object_ref();
        Self::move_out_ref(
            world, units, combat, frame, &receiver, definition, delta, None,
        )
    }
    pub(crate) fn move_out_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        receiver: &crate::world::BuildingRef,
        definition: &Definition<PayloadDefinition>,
        delta: f32,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        if payload_state(world, units, receiver, detached.as_deref())
            .payload()
            .is_none()
        {
            return Ok(());
        }
        let (distance, arrived) = with_payload_state_base(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |base, building, state| {
                let guard = definition.borrow();
                let state = state.block_state_mut();
                let (dest, arrived) =
                    state.approach_out(building, base, payload_block(&guard), delta);
                (
                    ((state.pay_vector.x - dest.x).powi(2) + (state.pay_vector.y - dest.y).powi(2))
                        .sqrt(),
                    arrived,
                )
            },
        );
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][building.rotation.rem_euclid(4) as usize];
        let stride = world.resolve_block(definition.content_ref()).size / 2 + 1;
        let front = world
            .build(
                building.tile_x() + dx * stride,
                building.tile_y() + dy * stride,
            )
            .map(|building| building.object_ref());
        let can_dump = front.as_ref().is_none_or(|front| {
            let building = resolve_payload_build(world, units, front, detached.as_deref());
            !world.solid(building.tile_x(), building.tile_y())
        });
        let can_move = front.as_ref().is_some_and(|front| {
            let building = resolve_payload_build(world, units, front, detached.as_deref());
            let block = world.resolve_block(&building.block);
            block.outputs_payload || block.accepts_payload
        });
        if can_dump && !can_move {
            let size = world.resolve_block(definition.content_ref()).size as f32 * TILE_SIZE;
            let progress = 1.0 - distance / (size / 2.0);
            Self::push_output_ref(world, units, receiver, progress, detached.as_deref_mut());
        }
        if arrived {
            if can_move {
                let front = front.unwrap();
                let same_team = resolve_payload_build(world, units, receiver, detached.as_deref())
                    .team
                    == resolve_payload_build(world, units, &front, detached.as_deref()).team;
                if same_team
                    && Self::accept_held_payload_ref(
                        world,
                        units,
                        frame,
                        receiver,
                        &front,
                        receiver,
                        detached.as_deref_mut(),
                    )?
                {
                    let payload = with_payload_state(
                        world,
                        units,
                        receiver,
                        detached.as_deref_mut(),
                        |_, state| state.take().unwrap(),
                    );
                    world.handle_payload_ref(
                        &front,
                        receiver,
                        payload,
                        units,
                        detached.as_deref_mut(),
                    )?;
                    Self::after_handle_payload_ref(
                        world,
                        units,
                        combat,
                        frame,
                        &front,
                        delta,
                        detached.as_deref_mut(),
                    )?;
                }
            } else if can_dump {
                let mut payload = with_payload_state(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |_, state| state.take().unwrap(),
                );
                let unit_block = matches!(&*definition.borrow(), PayloadDefinition::Units(config) if config.is_unit_block());
                let rotation = payload.rotation();
                let (dx, dy) = (
                    Mathf::cos_deg(rotation) * 0.1,
                    Mathf::sin_deg(rotation) * 0.1,
                );
                if !unit_block {
                    payload.set(payload.x() + dx, payload.y() + dy, rotation);
                }
                if unit_block && frame.services.net.client() {
                    let Payload::Unit(unit) = &mut payload else {
                        unreachable!("UnitBlock owns UnitPayload")
                    };
                    let accepted = units.check_unit_payload_dump(world, &frame.state, unit);
                    with_payload_state(
                        world,
                        units,
                        receiver,
                        detached.as_deref_mut(),
                        |_, state| state.put(payload),
                    );
                    if accepted {
                        Self::unit_block_spawn_call_ref(
                            world,
                            units,
                            frame,
                            receiver,
                            detached.as_deref(),
                        )?;
                    }
                    return Ok(());
                }
                match payload.dump(world, units, frame).map_err(|error| {
                    PayloadRuntimeError::Event {
                        block: definition.content_ref().id(),
                        error: error.to_string(),
                    }
                })? {
                    Err(mut payload) => {
                        if !unit_block {
                            payload.set(payload.x() - dx, payload.y() - dy, rotation);
                        }
                        with_payload_state(
                            world,
                            units,
                            receiver,
                            detached.as_deref_mut(),
                            |_, state| state.put(payload),
                        );
                    }
                    Ok(()) => {
                        if unit_block {
                            Self::unit_block_spawn_call_ref(
                                world,
                                units,
                                frame,
                                receiver,
                                detached.as_deref(),
                            )?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
    pub(super) fn update_conveyor_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        receiver: &crate::world::BuildingRef,
        definition: &Definition<PayloadDefinition>,
        delta: f32,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let time = world.time;
        let enabled = with_payload_state_base(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |base, building, state| {
                let guard = definition.borrow();
                let block = conveyor_block(&guard);
                let state = state.conveyor_mut();
                if building.enabled {
                    state.last_interp = state.cur_interp;
                    state.cur_interp = state.fract(block);
                    if state.last_interp > state.cur_interp {
                        state.last_interp = 0.0;
                    }
                    state.progress = time % block.move_time;
                }
                state.update_payload(block, building, base);
                building.enabled
            },
        );
        if !enabled {
            return Ok(());
        }
        let state = payload_state(world, units, receiver, detached.as_deref()).conveyor();
        if state.item.is_some() && state.next.is_none() {
            let progress = state.progress / conveyor_block(&definition.borrow()).move_time;
            Self::push_output_ref(world, units, receiver, progress, detached.as_deref_mut());
        }
        let current = PayloadConveyorState::cur_step(conveyor_block(&definition.borrow()), time);
        let transition = with_payload_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                let state = state.conveyor_mut();
                if current <= state.step {
                    return None;
                }
                let valid = state.step != -1;
                state.step = current;
                let had = state.item.is_some();
                Some((had, valid && state.step_accepted != current && had))
            },
        );
        if let Some((had, transfer)) = transition {
            if transfer {
                Self::check_blocked_ref(world, units, receiver, detached.as_deref_mut());
                let next = payload_state(world, units, receiver, detached.as_deref())
                    .conveyor()
                    .next
                    .clone();
                if let Some(next) = next {
                    Self::update_next_ref(
                        world,
                        units,
                        combat,
                        frame,
                        &next,
                        delta,
                        detached.as_deref_mut(),
                    )?;
                    let next = payload_state(world, units, receiver, detached.as_deref())
                        .conveyor()
                        .next
                        .clone();
                    if let Some(next) = next {
                        if Self::accept_held_payload_ref(
                            world,
                            units,
                            frame,
                            receiver,
                            &next,
                            receiver,
                            detached.as_deref_mut(),
                        )? {
                            let payload = with_payload_state(
                                world,
                                units,
                                receiver,
                                detached.as_deref_mut(),
                                |_, state| state.take().unwrap(),
                            );
                            world.handle_payload_ref(
                                &next,
                                receiver,
                                payload,
                                units,
                                detached.as_deref_mut(),
                            )?;
                            Self::after_handle_payload_ref(
                                world,
                                units,
                                combat,
                                frame,
                                &next,
                                delta,
                                detached.as_deref_mut(),
                            )?;
                        }
                    }
                } else if !payload_state(world, units, receiver, detached.as_deref())
                    .conveyor()
                    .blocked
                {
                    let payload = with_payload_state(
                        world,
                        units,
                        receiver,
                        detached.as_deref_mut(),
                        |_, state| state.take().unwrap(),
                    );
                    match payload.dump(world, units, frame).map_err(|error| {
                        PayloadRuntimeError::Event {
                            block: definition.content_ref().id(),
                            error: error.to_string(),
                        }
                    })? {
                        Ok(()) => {
                            let building =
                                resolve_payload_build(world, units, receiver, detached.as_deref());
                            let state = payload_state(world, units, receiver, detached.as_deref());
                            let writer = crate::io::entity_save::EntityWriter {
                                world,
                                units,
                                registry: frame.services.registry,
                                fog: frame.state.rules.fog,
                            };
                            frame
                                .services
                                .net_server
                                .sync_building(frame.services.net, building, |out| {
                                    building.write_base(out, writer.fog, world, |disabler| {
                                        if let Some(unit) = detached.as_deref() {
                                            writer.building_in_scope(
                                                disabler,
                                                crate::io::entity_save::EntityWriteScope::Unit(unit),
                                            )
                                        } else {
                                            writer.units.building(world, disabler)
                                        }
                                    })?;
                                    world.payloads.write_payload_state(
                                        &building.block,
                                        state,
                                        out,
                                        &mut |out, payload| {
                                            if let Some(unit) = detached.as_deref() {
                                                writer.write_payload_scoped(
                                                    out,
                                                    payload,
                                                    crate::io::entity_save::EntityWriteScope::Unit(
                                                        unit,
                                                    ),
                                                )
                                            } else {
                                                writer.write_payload(out, payload)
                                            }
                                        },
                                    )?;
                                    Ok(())
                                })
                                .map_err(|error| PayloadRuntimeError::Event {
                                    block: definition.content_ref().id(),
                                    error: error.to_string(),
                                })?;
                        }
                        Err(payload) => with_payload_state(
                            world,
                            units,
                            receiver,
                            detached.as_deref_mut(),
                            |_, state| state.put(payload),
                        ),
                    }
                }
            }
            if had
                && matches!(payload_state(world, units, receiver, detached.as_deref()), PayloadState::Router(state) if state.conveyor.item.is_some())
            {
                Self::pick_next_ref(
                    world,
                    units,
                    combat,
                    frame,
                    receiver,
                    delta,
                    detached.as_deref_mut(),
                )?;
            }
        }
        Ok(())
    }
    fn update_next_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        receiver: &crate::world::BuildingRef,
        delta: f32,
        detached: Option<&mut crate::entities::Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        use crate::world::{
            blocks::{
                construct_block::ConstructRuntime, defense::runtime::DefenseRuntime,
                production::runtime::ProductionRuntime, units::CargoRuntime,
            },
            building_ref::{BuildingRefTarget, with_building_ref, with_detached_payload_registered},
        };
        let block = resolve_payload_build(world, units, receiver, detached.as_deref())
            .block
            .clone();
        if world.payloads.definitions.contains_key(&block.object_id()) {
            return Self::update_one_ref(world, units, combat, frame, receiver, delta, detached);
        }

        // Alignment, not acceptPayload or blocked, selects next. This is a direct
        // updateTile call, even if the target already ran its Building.update.
        with_detached_payload_registered(world, detached, receiver, |world| {
            let event = |error: String| PayloadRuntimeError::Event {
                block: block.id(),
                error,
            };
            if world.production.blocks.contains_key(&block.object_id()) {
                ProductionRuntime::update_tile_ref(
                    world,
                    combat,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    frame,
                    receiver,
                    delta,
                )
                .map_err(|error| event(error.to_string()))
            } else if world.defense.handles(&block) {
                DefenseRuntime::update_tile_ref(world, combat, units, frame, receiver, delta)
                    .map_err(|error| event(error.to_string()))
            } else if world.cargo.definitions.contains_key(&block.object_id()) {
                CargoRuntime::update_tile_ref(world, units, combat, frame, receiver, delta)
                    .map_err(|error| event(error.to_string()))
            } else if world.logistics.definitions.contains_key(&block.object_id()) {
                world
                    .update_logistics_tile_ref(
                        receiver.clone(),
                        delta,
                        combat,
                        &mut crate::entities::UnitCombatAccess::new(units),
                        frame,
                    )
                    .map_err(|error| event(error.to_string()))
            } else if world.processors.definitions.contains_key(&block.object_id()) {
                Self::update_logic_tile_ref(world, units, combat, frame, receiver, delta)
                    .map_err(|error| event(error.to_string()))
            } else if world.resolve_block(&block).subclass.as_deref() == Some("ConstructBlock") {
                with_building_ref(world, units, receiver, |target, world, _| match target {
                    BuildingRefTarget::Live(id) => ConstructRuntime::update_one(world, id, delta),
                    BuildingRefTarget::Payload(payload) => {
                        payload.update_construct_tile(world, delta)
                    }
                });
                Ok(())
            } else if Self::unported_override(world.resolve_block(&block)) {
                Err(PayloadRuntimeError::RuntimeUnavailable(block.id()))
            } else {
                Ok(()) // BuildingComp.updateTile
            }
        })
    }

    fn update_logic_tile_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        receiver: &crate::world::BuildingRef,
        delta: f32,
    ) -> Result<(), crate::logic::LogicExecutionError> {
        use crate::world::blocks::logic::runtime::{LogicRuntime, LogicState};
        let id = receiver.id();
        if world
            .buildings
            .get(&id)
            .is_some_and(|b| b.reference == *receiver)
        {
            let mut processors = std::mem::take(&mut world.processors);
            let mut weather = std::mem::take(&mut processors.payload_weather);
            let result = processors.update_one(world, units, combat, &mut weather, frame, id, delta);
            processors.payload_weather = weather;
            world.processors = processors;
            return result;
        }
        let payload = world
            .building_ref_parts_mut(units)
            .find_payload(receiver, None, None)
            .unwrap();
        match payload.logic.as_deref_mut().unwrap() {
            LogicState::Processor(_) => {
                return LogicRuntime::update_processor_payload(
                    world, units, combat, frame, receiver, delta,
                );
            }
            LogicState::TileableDisplay(_) => {
                LogicRuntime::update_tileable_payload(world, units, receiver);
            }
            LogicState::Light(light) => light.update(&payload.build, delta),
            LogicState::Canvas(_)
            | LogicState::Memory(_)
            | LogicState::Message(_)
            | LogicState::Display(_) => {}
        }
        Ok(())
    }
    pub fn proximity_updated_ref(
        world: &mut World,
        receiver: &crate::world::BuildingRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        _frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        Self::proximity_updated_ref_detached(world, access.world, receiver, None);
    }

    pub fn proximity_updated_ref_detached(
        world: &mut World,
        units: &mut UnitWorld,
        receiver: &crate::world::BuildingRef,
        mut detached: Option<&mut crate::entities::Unit>,
    ) {
        // The receiver may belong to the retired store or an original payload.
        // Its own coordinates still query CURRENT world neighbours, as nearby()
        // does in PayloadConveyorBuild.onProximityUpdate.
        let type_id = resolve_payload_build(world, units, receiver, detached.as_deref())
            .block
            .clone();
        if !matches!(
            world.payloads.definitions.get(&type_id.object_id()).map(|handle| handle.borrow()),
            Some(ref definition) if matches!(&**definition, PayloadDefinition::Conveyor(_) | PayloadDefinition::Router(_))
        ) {
            return;
        }
        // The Router also calls this hook directly when selecting its next
        // direction; retain the original super.onProximityUpdate here.
        with_payload_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |building, _| {
                building.no_sleep();
            },
        );
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let next = proximity_target(world, units, building, detached.as_deref());
        with_payload_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                state.conveyor_mut().next = next;
            },
        );
        // Java publishes next before checkBlocked reads this.next.
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let next = payload_state(world, units, receiver, detached.as_deref())
            .conveyor()
            .next
            .as_ref();
        let blocked = conveyor_blocked(
            world,
            building,
            next.map(|next| resolve_payload_build(world, units, next, detached.as_deref())),
        );
        with_payload_state(world, units, receiver, detached, |_, state| {
            state.conveyor_mut().blocked = blocked;
        });
    }
    fn check_blocked_ref(
        world: &mut World,
        units: &mut UnitWorld,
        receiver: &crate::world::BuildingRef,
        detached: Option<&mut crate::entities::Unit>,
    ) {
        let next = payload_state(world, units, receiver, detached.as_deref())
            .conveyor()
            .next
            .as_ref();
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let blocked = conveyor_blocked(
            world,
            building,
            next.map(|next| resolve_payload_build(world, units, next, detached.as_deref())),
        );
        with_payload_state(world, units, receiver, detached, |_, state| {
            state.conveyor_mut().blocked = blocked
        });
    }
    fn pick_next_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        receiver: &crate::world::BuildingRef,
        delta: f32,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let PayloadState::Router(state) =
            payload_state(world, units, receiver, detached.as_deref())
        else {
            unreachable!()
        };
        if state.conveyor.item.is_some() && state.control_time <= 0.0 {
            if state.matches {
                with_payload_state(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |building, state| {
                        let PayloadState::Router(state) = state else {
                            unreachable!()
                        };
                        building.rotation = state.rec_dir;
                    },
                );
                Self::proximity_updated_ref_detached(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                );
            } else {
                let mut rotations = 0;
                loop {
                    with_payload_state(
                        world,
                        units,
                        receiver,
                        detached.as_deref_mut(),
                        |building, state| {
                            let PayloadState::Router(state) = state else {
                                unreachable!()
                            };
                            building.rotation = (building.rotation + 1) % 4;
                            if !state.matches
                                && state.sorted.is_some()
                                && building.rotation == state.rec_dir
                            {
                                building.rotation += 1;
                            }
                        },
                    );
                    Self::proximity_updated_ref_detached(
                        world,
                        units,
                        receiver,
                        detached.as_deref_mut(),
                    );
                    let next = payload_state(world, units, receiver, detached.as_deref())
                        .conveyor()
                        .next
                        .clone();
                    if let Some(next) = next {
                        let next_block =
                            resolve_payload_build(world, units, &next, detached.as_deref())
                                .block
                                .clone();
                        if matches!(
                            world.payloads.definitions.get(&next_block.object_id()).map(|handle| handle.borrow()),
                            Some(ref definition) if matches!(&**definition, PayloadDefinition::Conveyor(_))
                        ) {
                            Self::update_one_ref(
                                world,
                                units,
                                combat,
                                frame,
                                &next,
                                delta,
                                detached.as_deref_mut(),
                            )?;
                        }
                    }
                    let state =
                        payload_state(world, units, receiver, detached.as_deref()).conveyor();
                    let next = state.next.clone();
                    let retry = state.blocked
                        || next.is_none()
                        || !Self::accept_held_payload_ref(
                            world,
                            units,
                            frame,
                            receiver,
                            next.as_ref().unwrap(),
                            next.as_ref().unwrap(),
                            detached.as_deref_mut(),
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
            Self::proximity_updated_ref_detached(world, units, receiver, detached.as_deref_mut());
        }
        Ok(())
    }
    fn unit_block_spawn_call_ref(
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        receiver: &crate::world::BuildingRef,
        detached: Option<&crate::entities::Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let building = resolve_payload_build(world, units, receiver, detached);
        let (tile, block) = (building.tile, building.block.id());
        let rpc = crate::net::rpc_schema::RpcId::UnitBlockSpawn;
        if frame.services.net.invokes_locally(rpc) {
            crate::world::blocks::units::UnitDefinition::unit_block_spawned(
                world,
                units,
                Some(tile),
            );
        }
        if frame.services.net.transmits(rpc) {
            let packet = crate::net::rpc::RpcPacket::new(rpc, |output| output.write_i32(tile))
                .map_err(|error| PayloadRuntimeError::Event {
                    block,
                    error: error.to_string(),
                })?;
            frame
                .services
                .net
                .send_rpc(&packet)
                .map_err(|error| PayloadRuntimeError::Event {
                    block,
                    error: error.to_string(),
                })?;
        }
        Ok(())
    }
    fn accept_held_payload_ref(
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        holder: &crate::world::BuildingRef,
        target: &crate::world::BuildingRef,
        source: &crate::world::BuildingRef,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> Result<bool, PayloadRuntimeError> {
        let (decision, overlay) = world.check_payload_accept_readonly_ref(
            target,
            source,
            payload_state(world, units, holder, detached.as_deref())
                .payload()
                .unwrap(),
            units,
            &frame.state,
            detached.as_deref(),
        )?;
        world.apply_payload_acceptance(&decision, units, detached.as_deref_mut());
        if let Some(overlay) = overlay {
            with_payload_state(world, units, holder, detached.as_deref_mut(), |_, state| {
                let Payload::Unit(payload) = state.payload_mut().unwrap() else {
                    unreachable!()
                };
                payload.show_overlay(overlay);
            });
        }
        if let super::runtime::PayloadAcceptance::CannotUpgrade { receiver, .. } = &decision {
            let block = resolve_payload_build(world, units, receiver, detached.as_deref())
                .block
                .id();
            frame
                .fire_trigger_with_detached(
                    world,
                    units,
                    crate::game::event_type::Trigger::CannotUpgrade,
                    detached.as_deref_mut(),
                    None,
                )
                .map_err(|error| PayloadRuntimeError::Event {
                    block,
                    error: error.to_string(),
                })?;
        }
        let (accepted, cancel) = world.finish_payload_accept(
            &decision,
            units,
            &frame.state,
            detached.as_deref().as_slice(),
        );
        if cancel {
            with_payload_state(world, units, holder, detached.as_deref_mut(), |_, state| {
                let Payload::Unit(payload) = state.payload_mut().unwrap() else {
                    unreachable!()
                };
                payload.show_overlay("cancel");
            });
        }
        Ok(accepted)
    }
    fn push_output_ref(
        world: &mut World,
        units: &mut UnitWorld,
        receiver: &crate::world::BuildingRef,
        progress: f32,
        mut detached: Option<&mut crate::entities::Unit>,
    ) {
        if progress < 0.55 {
            return;
        }
        let payload = payload_state(world, units, receiver, detached.as_deref())
            .payload()
            .unwrap();
        let leg_step = matches!(payload, Payload::Unit(unit) if units.unit_type(unit.unit.type_id).allow_leg_step);
        let (x, y) = (payload.x(), payload.y());
        let size = payload.size(&world.blocks);
        let radius = size / 2.0;
        let scale = Mathf::clamp(((progress - 0.55) / (1.0 - 0.55)) * 1.1);
        let bounds = Rect::new(x - radius, y - radius, size, size);
        // Groups.unit.intersect retains the indexed objects until the next rebuild.
        for reference in units.units_in_rect_with(world, None, bounds, detached.as_deref()) {
            let unit = units.resolve_ref(world, &reference, detached.as_deref());
            let length = ((unit.x - x).powi(2) + (unit.y - y).powi(2)).sqrt();
            let sum_radius = radius + unit.hit_size / 2.0;
            if unit.is_grounded()
                && units.unit_type(unit.type_id).allow_leg_step == leg_step
                && length < sum_radius
            {
                let mut impulse = Vec2::new(unit.x - x, unit.y - y);
                impulse.set_length((sum_radius - length).min(1.0));
                impulse.scl(scale);
                units
                    .resolve_ref_mut(world, &reference, detached.as_deref_mut())
                    .vel
                    .add(impulse);
            }
        }
    }
}

pub(crate) fn resolve_payload_build<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &crate::world::BuildingRef,
    detached: Option<&'a crate::entities::Unit>,
) -> &'a crate::world::Building {
    world.resolve_building_ref_with_detached(units, reference, &[], detached.as_slice(), &[])
}
pub(crate) fn payload_state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &crate::world::BuildingRef,
    detached: Option<&'a crate::entities::Unit>,
) -> &'a PayloadState {
    if let Some(payload) =
        detached.and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
    {
        return payload.payloads.as_deref().unwrap();
    }
    if let Some((&id, _)) = world
        .buildings
        .iter()
        .find(|(_, building)| building.reference == *reference)
    {
        return &world.payloads.states[&id];
    }
    world
        .building_ref_parts(units)
        .find_payload(reference)
        .unwrap()
        .payloads
        .as_deref()
        .unwrap()
}
pub(crate) fn with_payload_state<R>(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &crate::world::BuildingRef,
    detached: Option<&mut crate::entities::Unit>,
    action: impl FnOnce(&mut crate::world::Building, &mut PayloadState) -> R,
) -> R {
    if let Some((&id, _)) = world
        .buildings
        .iter()
        .find(|(_, building)| building.reference == *reference)
    {
        return action(
            world.buildings.get_mut(&id).unwrap(),
            world.payloads.states.get_mut(&id).unwrap(),
        );
    }
    let payload = world
        .building_ref_parts_mut(units)
        .find_payload(reference, detached, None)
        .unwrap();
    action(&mut payload.build, payload.payloads.as_deref_mut().unwrap())
}
/// Short mutable state operation paired with its actual original definition.
/// No game callback is invoked while the base borrow is held.
pub(crate) fn with_payload_state_base<R>(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &crate::world::BuildingRef,
    detached: Option<&mut crate::entities::Unit>,
    action: impl FnOnce(&Block, &mut crate::world::Building, &mut PayloadState) -> R,
) -> R {
    let blocks = &world.blocks;
    if let Some((&id, _)) = world
        .buildings
        .iter()
        .find(|(_, building)| building.reference == *reference)
    {
        let building = world.buildings.get_mut(&id).unwrap();
        let base = blocks.resolve(&building.block);
        return action(base, building, world.payloads.states.get_mut(&id).unwrap());
    }
    let payload = crate::world::building_ref::BuildingRefPartsMut {
        buildings: &mut world.buildings,
        retired_buildings: &mut world.retired_buildings,
        payloads: &mut world.payloads.states,
        units: &mut units.units,
        block_units: &mut units.block_units,
        retired_units: &mut units.retired_units,
    }
    .find_payload(reference, detached, None)
    .unwrap();
    let base = blocks.resolve(&payload.build.block);
    action(
        base,
        &mut payload.build,
        payload.payloads.as_deref_mut().unwrap(),
    )
}

pub(crate) fn payload_block(definition: &PayloadDefinition) -> &PayloadBlock {
    match definition {
        PayloadDefinition::Block(config) => config,
        PayloadDefinition::Void(config) => &config.payload,
        PayloadDefinition::Constructor(config) => &config.producer.payload,
        PayloadDefinition::SingleBlockProducer(config) => &config.producer.payload,
        PayloadDefinition::Loader(config) => &config.payload,
        PayloadDefinition::Unloader(config) => &config.loader.payload,
        PayloadDefinition::Units(config) => config.payload_block(),
        PayloadDefinition::Extra(config) => config.payload_block(),
        PayloadDefinition::Conveyor(_) | PayloadDefinition::Router(_) => {
            unreachable!("PayloadBlock subclass operation")
        }
    }
}
fn conveyor_block(definition: &PayloadDefinition) -> &PayloadConveyor {
    match definition {
        PayloadDefinition::Conveyor(config) => config,
        PayloadDefinition::Router(config) => &config.conveyor,
        _ => unreachable!("PayloadConveyor subclass operation"),
    }
}

fn proximity_target(
    world: &World,
    units: &UnitWorld,
    base: &crate::world::Building,
    detached: Option<&crate::entities::Unit>,
) -> Option<crate::world::BuildingRef> {
    let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][base.rotation.rem_euclid(4) as usize];
    let stride = world.resolve_block(&base.block).size / 2 + 1;
    world
        .tile(base.tile_x() + dx * stride, base.tile_y() + dy * stride)
        .and_then(|tile| tile.build.as_ref())
        .filter(|reference| {
            let other = resolve_payload_build(world, units, reference, detached);
            let size = world.resolve_block(&other.block).size;
            (size == world.resolve_block(&base.block).size
                && base.tile_x() + dx * size == other.tile_x()
                && base.tile_y() + dy * size == other.tile_y())
                || (size > world.resolve_block(&base.block).size
                    && if base.rotation % 2 == 0 {
                        (other.y - base.y).abs()
                            <= (size - world.resolve_block(&base.block).size) as f32 * TILE_SIZE
                                / 2.0
                    } else {
                        (other.x - base.x).abs()
                            <= (size - world.resolve_block(&base.block).size) as f32 * TILE_SIZE
                                / 2.0
                    })
        })
        .cloned()
}
fn conveyor_blocked(
    world: &World,
    base: &crate::world::Building,
    next: Option<&crate::world::Building>,
) -> bool {
    let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][base.rotation.rem_euclid(4) as usize];
    let stride = world.resolve_block(&base.block).size / 2 + 1;
    world
        .tile(base.tile_x() + dx * stride, base.tile_y() + dy * stride)
        .is_some_and(|tile| {
            world.solid(tile.x as i32, tile.y as i32)
                && !(world.resolve_block(&tile.block).outputs_payload
                    || world.resolve_block(&tile.block).accepts_payload)
        })
        || next.is_some_and(|next| {
            world.resolve_block(&next.block).rotate && (next.rotation + 2) % 4 == base.rotation
        })
}
