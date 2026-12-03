// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
use super::{
    BlockProducer, Payload, PayloadBlock, PayloadConveyor, PayloadConveyorState, PayloadDefinition,
    PayloadRuntime, PayloadRuntimeError, PayloadState,
};
use crate::{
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

#[derive(Clone, Debug)]
pub enum PayloadEvent {
    Extra(super::extra_runtime::PayloadExtraEvent),
    UnitCreated(crate::world::blocks::units::UnitProductionEvent),
    UnitAux(crate::world::blocks::units::UnitAuxEvent),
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
            world.payloads.definitions.get(&building.block),
            Some(PayloadDefinition::Router(_))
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
    ) {
        let definition = &world.payloads.definitions[&world.buildings[&id].block];
        let mut block = match definition {
            PayloadDefinition::Units(config) => {
                let PayloadState::Units(state) = &world.payloads.states[&id] else {
                    unreachable!()
                };
                config.consumption_block(state, &game.rules, world.buildings[&id].team)
            }
            _ => definition.block().clone(),
        };
        let recipe = world.payloads.recipe(id, block.id);
        let producer = matches!(
            definition,
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_)
        );
        if producer {
            // ConsumeItemDynamic obtains the current recipe on every efficiency/trigger call.
            block.consumers.push(Consumer::Items(ConsumeItems::new(
                BlockProducer::requirements(recipe.map(|id| world.block(id)), &game.rules),
            )));
            block.has_consumers = true;
        }
        let should_consume = world.payloads.payload_should_consume(
            world,
            &world.buildings[&id],
            &world.payloads.states[&id],
            units,
            game,
        );
        let extra = match definition {
            PayloadDefinition::Units(config) => {
                let PayloadState::Units(state) = &world.payloads.states[&id] else {
                    unreachable!()
                };
                config.payload_efficiency(state, &world.buildings[&id], &game.rules)
            }
            _ => None,
        };
        let base = world.buildings.get_mut(&id).unwrap();
        base.update_time_scale(delta);
        let mut state = ConsumptionState::base(base);
        state.cheating = game.rules.teams.get(base.team).cheat;
        state.should_consume = should_consume;
        if producer {
            state.should_consume =
                base.enabled && recipe.is_some() && world.payloads.states[&id].payload().is_none();
        }
        let content = ConsumerContext {
            items: &world.items,
            liquids: &world.liquids,
        };
        if let Some(extra) = extra {
            base.update_consumption_with_extra(&block, delta, state, content, |_| extra);
        } else {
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
    }
    pub(crate) fn move_out(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        id: EntityId,
        block: &PayloadBlock,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let receiver = world.buildings[&id].object_ref();
        Self::move_out_ref(world, units, combat, frame, &receiver, block, delta, None)
    }
    pub(crate) fn move_out_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,

        receiver: &crate::world::BuildingRef,
        block: &PayloadBlock,
        delta: f32,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        if payload_state(world, units, receiver, detached.as_deref())
            .payload()
            .is_none()
        {
            return Ok(());
        }
        let (distance, arrived) = with_payload_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |building, state| {
                let state = state.block_state_mut();
                let (dest, arrived) = state.approach_out(building, block, delta);
                (
                    ((state.pay_vector.x - dest.x).powi(2) + (state.pay_vector.y - dest.y).powi(2))
                        .sqrt(),
                    arrived,
                )
            },
        );
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][building.rotation.rem_euclid(4) as usize];
        let stride = block.block.size / 2 + 1;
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
            let block = world.block(building.block);
            block.outputs_payload || block.accepts_payload
        });
        if can_dump && !can_move {
            Self::push_output_ref(
                world,
                units,
                receiver,
                1.0 - distance / (block.block.size as f32 * TILE_SIZE / 2.0),
                detached.as_deref_mut(),
            );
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
                let rotation = payload.rotation();
                let (dx, dy) = (
                    Mathf::cos_deg(rotation) * 0.1,
                    Mathf::sin_deg(rotation) * 0.1,
                );
                payload.set(payload.x() + dx, payload.y() + dy, rotation);
                let building = resolve_payload_build(world, units, receiver, detached.as_deref());
                let unit_block = matches!(&world.payloads.definitions[&building.block], PayloadDefinition::Units(config) if config.is_unit_block());
                if unit_block && frame.services.net.client() {
                    let Payload::Unit(unit) = &mut payload else {
                        unreachable!("UnitBlock owns UnitPayload")
                    };
                    let accepted = units.check_unit_payload_dump(world, &frame.state, unit);
                    payload.set(payload.x() - dx, payload.y() - dy, rotation);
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
                        block: block.block.id,
                        error: error.to_string(),
                    }
                })? {
                    Err(mut payload) => {
                        payload.set(payload.x() - dx, payload.y() - dy, rotation);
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
        block: &PayloadConveyor,
        delta: f32,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let time = world.time;
        let enabled = with_payload_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |building, state| {
                let state = state.conveyor_mut();
                if building.enabled {
                    state.last_interp = state.cur_interp;
                    state.cur_interp = state.fract(block);
                    if state.last_interp > state.cur_interp {
                        state.last_interp = 0.0;
                    }
                    state.progress = time % block.move_time;
                }
                state.update_payload(block, building);
                building.enabled
            },
        );
        if !enabled {
            return Ok(());
        }
        let state = payload_state(world, units, receiver, detached.as_deref()).conveyor();
        if state.item.is_some() && state.next.is_none() {
            let progress = state.progress / block.move_time;
            Self::push_output_ref(world, units, receiver, progress, detached.as_deref_mut());
        }
        let current = PayloadConveyorState::cur_step(block, time);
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
                Self::check_blocked_ref(world, units, receiver, block, detached.as_deref_mut());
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
                            block: block.block.id,
                            error: error.to_string(),
                        }
                    })? {
                        Ok(()) => world
                            .payloads
                            .events
                            .push(PayloadEvent::SyncBuilding(receiver.id())),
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
        let block = resolve_payload_build(world, units, receiver, detached.as_deref()).block;
        if world.payloads.definitions.contains_key(&block) {
            Self::update_one_ref(world, units, combat, frame, receiver, delta, detached)
        } else if Self::unported_override(world.block(block)) {
            Err(PayloadRuntimeError::RuntimeUnavailable(block))
        } else {
            Ok(())
        }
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
        let type_id = resolve_payload_build(world, units, receiver, detached.as_deref()).block;
        if !matches!(
            world.payloads.definitions.get(&type_id),
            Some(PayloadDefinition::Conveyor(_) | PayloadDefinition::Router(_))
        ) {
            return;
        }
        // The Router also calls this hook directly when selecting its next
        // direction; retain the original super.onProximityUpdate here.
        with_payload_state(world, units, receiver, detached.as_deref_mut(), |building, _| {
            building.no_sleep();
        });
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let block = match world.payloads.definitions.get(&building.block) {
            Some(PayloadDefinition::Conveyor(block)) => block,
            Some(PayloadDefinition::Router(block)) => &block.conveyor,
            _ => unreachable!("Payload conveyor proximity receiver retains its subtype"),
        };
        let next = proximity_target(world, units, building, block, detached.as_deref());
        with_payload_state(world, units, receiver, detached.as_deref_mut(), |_, state| {
            state.conveyor_mut().next = next;
        });
        // Java publishes next before checkBlocked reads this.next.
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let block = match &world.payloads.definitions[&building.block] {
            PayloadDefinition::Conveyor(block) => block,
            PayloadDefinition::Router(block) => &block.conveyor,
            _ => unreachable!("Payload conveyor proximity receiver retains its subtype"),
        };
        let next = payload_state(world, units, receiver, detached.as_deref())
            .conveyor()
            .next
            .as_ref();
        let blocked = conveyor_blocked(
            world,
            building,
            block,
            next
                .map(|next| resolve_payload_build(world, units, next, detached.as_deref())),
        );
        with_payload_state(world, units, receiver, detached, |_, state| {
            state.conveyor_mut().blocked = blocked;
        });
    }
    fn check_blocked_ref(
        world: &mut World,
        units: &mut UnitWorld,
        receiver: &crate::world::BuildingRef,
        block: &PayloadConveyor,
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
            block,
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
                            resolve_payload_build(world, units, &next, detached.as_deref()).block;
                        if matches!(
                            world.payloads.definitions.get(&next_block),
                            Some(PayloadDefinition::Conveyor(_))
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
            Self::proximity_updated_ref_detached(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
            );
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
        let (tile, block) = (building.tile, building.block);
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
            let block = resolve_payload_build(world, units, receiver, detached.as_deref()).block;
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
        world: &World,
        units: &mut UnitWorld,
        receiver: &crate::world::BuildingRef,
        progress: f32,
        detached: Option<&mut crate::entities::Unit>,
    ) {
        // pushOutput needs only immutable payload geometry; do not detach the owning payload.
        let payload = payload_state(world, units, receiver, detached.as_deref())
            .payload()
            .unwrap();
        let geometry = PushGeometry::from_payload(payload, world, units);
        push_output_geometry(units, geometry, progress);
    }
}

struct PushGeometry {
    leg_step: bool,
    x: f32,
    y: f32,
    radius: f32,
}
impl PushGeometry {
    fn from_payload(payload: &Payload, world: &World, units: &UnitWorld) -> Self {
        Self {
            leg_step: match payload {
                Payload::Unit(unit) => units.unit_type(unit.unit.type_id).allow_leg_step,
                _ => false,
            },
            x: payload.x(),
            y: payload.y(),
            radius: payload.size(&world.blocks) / 2.0,
        }
    }
}
fn push_output_geometry(units: &mut UnitWorld, geometry: PushGeometry, progress: f32) {
    if progress < 0.55 {
        return;
    }
    let PushGeometry {
        leg_step,
        x,
        y,
        radius,
    } = geometry;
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
fn proximity_target(
    world: &World,
    units: &UnitWorld,
    base: &crate::world::Building,
    block: &PayloadConveyor,
    detached: Option<&crate::entities::Unit>,
) -> Option<crate::world::BuildingRef> {
    let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][base.rotation.rem_euclid(4) as usize];
    let stride = block.block.size / 2 + 1;
    world
        .tile(base.tile_x() + dx * stride, base.tile_y() + dy * stride)
        .and_then(|tile| tile.build.as_ref())
        .filter(|reference| {
            let other = resolve_payload_build(world, units, reference, detached);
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
        .cloned()
}
fn conveyor_blocked(
    world: &World,
    base: &crate::world::Building,
    block: &PayloadConveyor,
    next: Option<&crate::world::Building>,
) -> bool {
    let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][base.rotation.rem_euclid(4) as usize];
    let stride = block.block.size / 2 + 1;
    world
        .tile(base.tile_x() + dx * stride, base.tile_y() + dy * stride)
        .is_some_and(|tile| {
            world.solid(tile.x as i32, tile.y as i32)
                && !(world.block(tile.block).outputs_payload
                    || world.block(tile.block).accepts_payload)
        })
        || next.is_some_and(|next| {
            world.block(next.block).rotate && (next.rotation + 2) % 4 == base.rotation
        })
}
