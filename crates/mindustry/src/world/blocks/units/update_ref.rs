// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
use super::{
    Reconstructor, UnitAssembler, UnitAssemblerModule, UnitDefinition, UnitFactory,
    UnitProductionEvent, UnitState,
    assembler_update::{add_assembled, record_deposit},
    runtime::{create_unit_payload, create_unit_payload_base},
    unit_assembler::payload_key,
};
use crate::{
    ai::types::ControllerState,
    arc::math::{Angles, Mathf, Vec2},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitWorld},
    game::event_type::{Trigger, UnitCreateEvent},
    world::{
        Block, Building, BuildingRef, TILE_SIZE,
        blocks::payloads::{
            Payload, PayloadDefinition, PayloadRuntime, PayloadRuntimeError, PayloadState,
            runtime::PayloadAcceptance,
            update::{payload_state, resolve_payload_build, with_payload_state},
        },
        building_ref::{BuildingRefTarget, with_building_ref_detached},
        consumers::ConsumerContext,
    },
};

impl UnitDefinition {
    /// updateTile resumes on the same object after every synchronous source call.
    /// The object and its typed state stay in their canonical owning slot at events.
    pub fn update_tile_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        detached: Option<&mut Unit>,
    ) -> Result<Option<UnitProductionEvent>, PayloadRuntimeError> {
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let PayloadDefinition::Units(definition) =
            world.payloads.definitions[&building.block].clone()
        else {
            unreachable!("unit block dispatch uses its registered definition");
        };
        match definition {
            Self::Factory(config) => update_factory_ref(
                world, units, combat, frame, receiver, &config, delta, detached,
            ),
            Self::Reconstructor(config) => update_reconstructor_ref(
                world, units, combat, frame, receiver, &config, delta, detached,
            ),
            Self::Assembler(config) => update_assembler_ref(
                world, units, combat, frame, receiver, &config, delta, detached,
            ),
            Self::AssemblerModule(config) => {
                update_module_ref(world, units, frame, receiver, &config, delta, detached)?;
                Ok(None)
            }
        }
    }
}

fn state_ref<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&'a Unit>,
) -> &'a UnitState {
    let PayloadState::Units(state) = payload_state(world, units, receiver, detached) else {
        unreachable!("unit block owns unit state");
    };
    state
}

fn with_state<R>(
    world: &mut World,
    units: &mut UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&mut Unit>,
    action: impl FnOnce(&mut Building, &mut UnitState) -> R,
) -> R {
    with_payload_state(world, units, receiver, detached, |building, state| {
        let PayloadState::Units(state) = state else {
            unreachable!("unit block owns unit state");
        };
        action(building, state)
    })
}

fn consume_ref(
    world: &mut World,
    units: &mut UnitWorld,
    receiver: &BuildingRef,
    consumption: &Block,
    detached: Option<&mut Unit>,
) {
    // Consumer.trigger only touches the receiving building's modules. No event
    // or world callback runs while this same-object borrow is open.
    with_building_ref_detached(world, units, receiver, detached, |target, world, _, _| {
        let building = match target {
            BuildingRefTarget::Live(id) => world.buildings.get_mut(&id).unwrap(),
            BuildingRefTarget::Payload(payload) => &mut payload.build,
        };
        building.consume(
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
    });
}

fn fire_created(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    event: &UnitProductionEvent,
    block: crate::ContentId,
    detached: Option<&mut Unit>,
) -> Result<(), PayloadRuntimeError> {
    let mut created = UnitCreateEvent::new(event.unit.clone(), Some(event.building.clone()), None);
    frame
        .fire_event(world, units, &mut created, detached, None)
        .map_err(|error| PayloadRuntimeError::Event {
            block,
            error: error.to_string(),
        })
}

fn update_factory_ref(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    config: &UnitFactory,
    delta: f32,
    mut detached: Option<&mut Unit>,
) -> Result<Option<UnitProductionEvent>, PayloadRuntimeError> {
    with_state(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |building, state| {
            let UnitState::Factory(state) = state else {
                unreachable!()
            };
            state.advance(config, building, &frame.state.rules, delta);
        },
    );
    PayloadRuntime::move_out_ref(
        world,
        units,
        combat,
        frame,
        receiver,
        &config.unit.payload,
        delta,
        detached.as_deref_mut(),
    )?;
    let plan_index = with_state(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            let UnitState::Factory(state) = state else {
                unreachable!()
            };
            if state.current_plan == -1 || state.unit.payload.payload.is_some() {
                state.unit.progress = 0.0;
                None
            } else {
                Some(state.current_plan as usize)
            }
        },
    );
    let Some(plan_index) = plan_index else {
        return Ok(None);
    };
    let plan = &config.plans[plan_index];
    if frame.state.rules.is_unit_banned(plan.unit) {
        with_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                let UnitState::Factory(state) = state else {
                    unreachable!()
                };
                state.current_plan = -1;
            },
        );
        return Ok(None);
    }
    let ready = with_state(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |building, state| {
            let UnitState::Factory(state) = state else {
                unreachable!()
            };
            if state.unit.progress >= plan.time {
                state.unit.progress %= 1.0;
                Some((
                    building.team,
                    building.x,
                    building.y,
                    building.rotation as f32 * 90.0,
                    state.command_position,
                    state.command,
                    config.consumption_block(state, &frame.state.rules, building.team),
                ))
            } else {
                None
            }
        },
    );
    let event = if let Some((team, x, y, rotation, command_position, command, consumption)) = ready
    {
        let payload = create_unit_payload(
            world,
            units,
            &frame.state.rules,
            config.unit.payload.block.id,
            plan.unit,
            team,
            command_position,
            command,
        )?;
        let unit = payload.unit.unit_ref();
        let pitch = 1.0 + world.rng.range(0.06);
        with_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                let UnitState::Factory(state) = state else {
                    unreachable!()
                };
                state.unit.payload.payload = Some(Payload::Unit(payload));
                state.unit.payload.pay_vector = Vec2::new(0.0, 0.0);
            },
        );
        consume_ref(
            world,
            units,
            receiver,
            &consumption,
            detached.as_deref_mut(),
        );
        let event = UnitProductionEvent {
            unit,
            building: receiver.clone(),
            sound: config.create_sound.clone(),
            x,
            y,
            pitch,
            volume: config.create_sound_volume,
            reconstruction: false,
            assembly: false,
            rotation,
            unit_type: plan.unit,
        };
        fire_created(
            world,
            units,
            frame,
            &event,
            config.unit.payload.block.id,
            detached.as_deref_mut(),
        )?;
        Some(event)
    } else {
        None
    };
    with_state(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            let UnitState::Factory(state) = state else {
                unreachable!()
            };
            state.unit.progress = Mathf::clamp_range(state.unit.progress, 0.0, plan.time);
        },
    );
    Ok(event)
}

fn update_reconstructor_ref(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    config: &Reconstructor,
    delta: f32,
    mut detached: Option<&mut Unit>,
) -> Result<Option<UnitProductionEvent>, PayloadRuntimeError> {
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let UnitState::Reconstructor(state) = state_ref(world, units, receiver, detached.as_deref())
    else {
        unreachable!()
    };
    let constructing = state.is_constructing(config, building.team, units, &frame.state);
    let upgrade = state.unit.payload.payload.as_ref().map(|payload| {
        let Payload::Unit(payload) = payload else {
            unreachable!()
        };
        config.has_upgrade(payload.unit.type_id, building.team, units, &frame.state)
    });
    with_state(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            let UnitState::Reconstructor(state) = state else {
                unreachable!()
            };
            state.constructing = constructing;
        },
    );
    let mut valid = false;
    let mut event = None;
    if upgrade == Some(false) {
        PayloadRuntime::move_out_ref(
            world,
            units,
            combat,
            frame,
            receiver,
            &config.unit.payload,
            delta,
            detached.as_deref_mut(),
        )?;
    } else if upgrade == Some(true) {
        let ready = with_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |building, state| {
                let UnitState::Reconstructor(state) = state else {
                    unreachable!()
                };
                if !state
                    .unit
                    .payload
                    .move_in_payload(building, &config.unit.payload, delta, true)
                {
                    return None;
                }
                if building.efficiency > 0.0 {
                    valid = true;
                    state.unit.progress +=
                        building.edelta(delta) * frame.state.rules.unit_build_speed(building.team);
                }
                if state.unit.progress >= config.construct_time {
                    let Payload::Unit(payload) = state.unit.payload.payload.as_ref().unwrap()
                    else {
                        unreachable!()
                    };
                    Some((
                        config.upgrade(payload.unit.type_id).unwrap(),
                        payload.unit.team,
                        state.command_position,
                        state.command,
                    ))
                } else {
                    None
                }
            },
        );
        if let Some((output, team, command_position, command)) = ready {
            let produced = create_unit_payload(
                world,
                units,
                &frame.state.rules,
                config.unit.payload.block.id,
                output,
                team,
                command_position,
                command,
            )?;
            let unit = produced.unit.unit_ref();
            let pitch = 1.0 + world.rng.range(0.06);
            let (previous, controller, x, y, rotation, consumption) = with_state(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |building, state| {
                    let UnitState::Reconstructor(state) = state else {
                        unreachable!()
                    };
                    let Payload::Unit(payload) = state.unit.payload.payload.as_mut().unwrap()
                    else {
                        unreachable!()
                    };
                    let previous = std::mem::replace(&mut payload.unit, produced.unit);
                    let controller =
                        std::mem::replace(&mut payload.controller_state, produced.controller_state);
                    state.unit.progress %= 1.0;
                    (
                        previous,
                        controller,
                        building.x,
                        building.y,
                        building.rotation as f32 * 90.0,
                        config.consumption_block(&frame.state.rules, building.team),
                    )
                },
            );
            units.retain_removed_with_controller(*previous, controller);
            consume_ref(
                world,
                units,
                receiver,
                &consumption,
                detached.as_deref_mut(),
            );
            let created = UnitProductionEvent {
                unit,
                building: receiver.clone(),
                sound: config.create_sound.clone(),
                x,
                y,
                pitch,
                volume: config.create_sound_volume,
                reconstruction: true,
                assembly: false,
                rotation,
                unit_type: output,
            };
            fire_created(
                world,
                units,
                frame,
                &created,
                config.unit.payload.block.id,
                detached.as_deref_mut(),
            )?;
            event = Some(created);
        }
    }
    with_state(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |building, state| {
            let UnitState::Reconstructor(state) = state else {
                unreachable!()
            };
            state.unit.speed_scale = Mathf::lerp_delta(
                state.unit.speed_scale,
                if valid { 1.0 } else { 0.0 },
                0.05,
                delta,
            );
            state.unit.time += building.edelta(delta)
                * state.unit.speed_scale
                * frame.state.rules.unit_build_speed(building.team);
        },
    );
    Ok(event)
}

fn assembler_state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&'a Unit>,
) -> &'a super::UnitAssemblerBuild {
    let UnitState::Assembler(state) = state_ref(world, units, receiver, detached) else {
        unreachable!()
    };
    state
}

fn with_assembler<R>(
    world: &mut World,
    units: &mut UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&mut Unit>,
    action: impl FnOnce(&mut Building, &mut super::UnitAssemblerBuild) -> R,
) -> R {
    with_state(world, units, receiver, detached, |building, state| {
        let UnitState::Assembler(state) = state else {
            unreachable!()
        };
        action(building, state)
    })
}

fn update_assembler_ref(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    config: &UnitAssembler,
    delta: f32,
    mut detached: Option<&mut Unit>,
) -> Result<Option<UnitProductionEvent>, PayloadRuntimeError> {
    let read = &assembler_state(world, units, receiver, detached.as_deref()).read_units;
    if !read.is_empty() {
        let resolved = read.iter().filter_map(|id| units.unit_ref(*id)).collect();
        with_assembler(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                state.units = resolved;
                state.read_units.clear();
            },
        );
    }
    with_assembler(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            if state.last_tier != state.current_tier {
                if state.last_tier >= 0 {
                    state.progress = 0.0;
                }
                state.last_tier = if state.last_tier == -2 {
                    -1
                } else {
                    state.current_tier
                };
            }
        },
    );
    let state = assembler_state(world, units, receiver, detached.as_deref());
    if (state.units.len() as i32) < config.drones_created && !state.when_synced_units.is_empty() {
        let resolved: Vec<_> = state
            .when_synced_units
            .iter()
            .filter_map(|id| units.unit_ref(*id))
            .collect();
        with_assembler(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                for reference in resolved {
                    if !state.units.contains(&reference) {
                        state.units.push(reference);
                    }
                }
            },
        );
    }
    let retained = assembler_state(world, units, receiver, detached.as_deref())
        .units
        .iter()
        .filter(|reference| {
            let unit = units.resolve_ref(world, reference, detached.as_deref());
            unit.added
                && !unit.dead
                && matches!(
                    units.ai.controllers.get(&unit.id),
                    Some(ControllerState::Assembler(_))
                )
        })
        .cloned()
        .collect();
    with_assembler(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| state.units = retained,
    );
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let allowed = building.team != 0
        && config.payload.block.supports_env(frame.state.rules.env)
        && (config.payload.block.privileged
            || !frame.state.rules.limit_map_area
            || !frame.state.rules.disable_outside_area
            || (building.tile_x() >= frame.state.rules.limit_x
                && building.tile_y() >= frame.state.rules.limit_y
                && building.tile_x() <= frame.state.rules.limit_x + frame.state.rules.limit_width
                && building.tile_y()
                    <= frame.state.rules.limit_y + frame.state.rules.limit_height));
    if !allowed {
        with_assembler(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| state.progress = 0.0,
        );
        // Arc Seq.each reads the current list size and element at each iteration.
        let mut index = 0;
        loop {
            let reference = assembler_state(world, units, receiver, detached.as_deref())
                .units
                .get(index)
                .cloned();
            let Some(reference) = reference else { break };
            let unit = units.resolve_ref(world, &reference, detached.as_deref());
            if !unit.dead && !frame.services.net.client() && units.unit_type(unit.type_id).killable
            {
                let id = unit.id;
                crate::net::call::unit_death_parts(
                    world,
                    units,
                    combat,
                    frame,
                    id,
                    detached.as_deref_mut(),
                )
                .map_err(|error| PayloadRuntimeError::Event {
                    block: config.payload.block.id,
                    error: error.to_string(),
                })?;
            }
            index += 1;
        }
        with_assembler(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| state.units.clear(),
        );
    }
    let spawn_drone = with_assembler(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |building, state| {
            let power = if !building.enabled {
                0.0
            } else {
                building.power.as_ref().map_or(1.0, |power| power.status)
            };
            state.power_warmup =
                Mathf::lerp_delta(power, if power > 0.0001 { 1.0 } else { 0.0 }, 0.1, delta);
            state.drone_warmup = Mathf::lerp_delta(
                state.drone_warmup,
                if (state.units.len() as i32) < config.drones_created {
                    power
                } else {
                    0.0
                },
                0.1,
                delta,
            );
            state.total_drone_progress += state.drone_warmup * building.delta(delta);
            if (state.units.len() as i32) < config.drones_created && building.enabled {
                state.drone_progress += building.delta(delta)
                    * frame.state.rules.unit_build_speed(building.team)
                    * power
                    / config.drone_construct_time;
                state.drone_progress >= 1.0
            } else {
                false
            }
        },
    );
    if spawn_drone && !frame.services.net.client() {
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let (team, x, y) = (building.team, building.x, building.y);
        let mut payload = create_unit_payload_base(
            world,
            units,
            &frame.state.rules,
            config.payload.block.id,
            config.drone_type,
            team,
        )?;
        if matches!(
            payload.controller_state.as_deref(),
            Some(ControllerState::Assembler(_))
        ) {
            if payload.unit.entity_kind == crate::type_::UnitEntityKind::BuildingTetherPayload {
                payload.unit.tether_building = Some(receiver.clone());
            }
            payload.set(x, y, 90.0);
            let drone = payload.unit.id;
            let added = units.add(
                *payload.unit,
                payload.controller_state.take(),
                &mut crate::entities::unit_creation::UnitCreateContext { world, frame },
            );
            added.map_err(|error| PayloadRuntimeError::Event {
                block: config.payload.block.id,
                error: error.to_string(),
            })?;
            let reference = units.unit_ref(drone).unwrap();
            let tile = with_assembler(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |building, state| {
                    state.units.push(reference);
                    building.tile
                },
            );
            crate::net::call::assembler_drone_spawned(
                frame.services.net,
                Some(tile),
                drone,
                || {
                    UnitDefinition::assembler_drone_spawned(world, Some(tile), drone, false);
                    Ok(())
                },
            )
            .map_err(|error| PayloadRuntimeError::Event {
                block: config.payload.block.id,
                error: error.to_string(),
            })?;
        } else {
            with_assembler(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |_, state| state.drone_progress = 0.0,
            );
            units.retire_payload(world, Payload::Unit(payload));
        }
    }
    with_assembler(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            if (state.units.len() as i32) >= config.drones_created {
                state.drone_progress = 0.0;
            }
        },
    );
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let spawn = config.spawn_position(building);
    let deposited = with_assembler(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |building, state| {
            if state
                .payload
                .move_in_payload(building, &config.payload, delta, true)
                && !state.was_occupied
            {
                let payload = state.payload.payload.take().unwrap();
                state.blocks.add_one(payload_key(&payload));
                Some((payload, building.id, Vec2::new(building.x, building.y)))
            } else {
                None
            }
        },
    );
    if let Some((payload, id, sound_position)) = deposited {
        record_deposit(world, id, &payload, spawn, sound_position);
        units.retire_payload(world, payload);
    }
    let mut index = 0;
    while index
        < assembler_state(world, units, receiver, detached.as_deref())
            .units
            .len()
    {
        let reference = &assembler_state(world, units, receiver, detached.as_deref()).units[index];
        let id = units.resolve_ref(world, reference, detached.as_deref()).id;
        let ControllerState::Assembler(ai) = units.ai.controllers.get_mut(&id).unwrap() else {
            unreachable!()
        };
        let angle = index as f32 * 90.0 + 45.0;
        let distance = config.area_size as f32 / 2.0 * std::f32::consts::SQRT_2 * TILE_SIZE;
        ai.target_pos = Vec2::new(
            spawn.x + Angles::trnsx(angle, distance),
            spawn.y + Angles::trnsy(angle, distance),
        );
        ai.target_angle = angle + 180.0;
        index += 1;
    }
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let state = assembler_state(world, units, receiver, detached.as_deref());
    let occupied = state.check_solid(config, building, world, units, false, detached.as_deref());
    let visual = state.check_solid(config, building, world, units, true, detached.as_deref());
    let efficiency = state
        .units
        .iter()
        .filter(|reference| {
            let unit = units.resolve_ref(world, reference, detached.as_deref());
            let ControllerState::Assembler(ai) = &units.ai.controllers[&unit.id] else {
                unreachable!()
            };
            ai.in_position(unit)
        })
        .count() as f32
        / config.drones_created as f32;
    let can_create =
        units.can_create_payload_unit(&frame.state, building.team, state.plan(config).unit);
    let ready = with_assembler(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |building, state| {
            state.was_occupied = occupied;
            state.same_type_warmup = Mathf::lerp_delta(
                state.same_type_warmup,
                if occupied && !visual { 0.0 } else { 1.0 },
                0.1,
                delta,
            );
            state.invalid_warmup = Mathf::lerp_delta(
                state.invalid_warmup,
                if visual { 1.0 } else { 0.0 },
                0.1,
                delta,
            );
            if !state.was_occupied && building.efficiency > 0.0 && can_create {
                state.warmup = Mathf::lerp_delta(state.warmup, building.efficiency, 0.1, delta);
                state.progress += building.edelta(delta)
                    * frame.state.rules.unit_build_speed(building.team)
                    * efficiency
                    / state.plan(config).time;
                state.progress >= 1.0
            } else {
                state.warmup = Mathf::lerp_delta(state.warmup, 0.0, 0.1, delta);
                false
            }
        },
    );
    if !ready {
        return Ok(None);
    }
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let (tile, block) = (building.tile, building.block);
    let rpc = crate::net::rpc_schema::RpcId::AssemblerUnitSpawned;
    let mut event = None;
    if frame.services.net.invokes_locally(rpc) {
        // Call's tile argument is the real Tile reference. A picked-up building
        // does not become a synthetic live tile receiver.
        let target = world.build_at(tile).and_then(|building| {
            matches!(
                world.payloads.definitions.get(&building.block),
                Some(PayloadDefinition::Units(UnitDefinition::Assembler(_)))
            )
            .then(|| building.object_ref())
        });
        if let Some(target) = target {
            event = Some(spawn_assembler_ref(
                world,
                units,
                frame,
                &target,
                detached.as_deref_mut(),
            )?);
        }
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
    Ok(event)
}

pub(super) fn spawn_assembler_ref(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    mut detached: Option<&mut Unit>,
) -> Result<UnitProductionEvent, PayloadRuntimeError> {
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let PayloadDefinition::Units(UnitDefinition::Assembler(config)) =
        world.payloads.definitions[&building.block].clone()
    else {
        unreachable!()
    };
    let state = assembler_state(world, units, receiver, detached.as_deref());
    let plan = state.plan(&config);
    let (team, rotation, output, command_position) = (
        building.team,
        building.rotation as f32 * 90.0,
        plan.unit,
        state.command_position,
    );
    let spawn = config.spawn_position(building);
    let consumption = config.consumption_block(state, &frame.state.rules, team);
    consume_ref(
        world,
        units,
        receiver,
        &consumption,
        detached.as_deref_mut(),
    );
    with_assembler(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            for stack in &plan.requirements {
                state.blocks.remove(
                    stack.item,
                    (stack.amount as f32 * frame.state.rules.unit_cost(team) + 0.5).floor() as i32,
                );
            }
        },
    );
    let mut payload = create_unit_payload_base(
        world,
        units,
        &frame.state.rules,
        config.payload.block.id,
        output,
        team,
    )?;
    if let (Some(position), Some(ControllerState::Command(ai))) =
        (command_position, payload.controller_state.as_deref_mut())
    {
        ai.command_position_world(position, false, &payload.unit, world, &world.unit_commands);
    }
    payload.set(
        spawn.x + world.rng.range(0.001),
        spawn.y + world.rng.range(0.001),
        rotation,
    );
    let reference = payload.unit.unit_ref();
    let target = world
        .build_world(payload.unit.x, payload.unit.y)
        .filter(|building| building.team == team)
        .map(|building| building.object_ref());
    let mut payload = Payload::Unit(payload);
    let accepted = if let Some(target) = &target {
        accept_assembled_ref(
            world,
            units,
            frame,
            target,
            &mut payload,
            detached.as_deref_mut(),
        )
    } else {
        Ok(false)
    };
    let accepted = match accepted {
        Ok(accepted) => accepted,
        Err(error) => {
            units.retire_payload(world, payload);
            return Err(error);
        }
    };
    if accepted {
        let target = target.as_ref().unwrap();
        world.handle_payload_ref(target, target, payload, units, detached.as_deref_mut())?;
    } else {
        add_assembled(world, units, frame, payload).map_err(|error| {
            PayloadRuntimeError::Event {
                block: config.payload.block.id,
                error: error.to_string(),
            }
        })?;
    }
    let pitch = 1.0 + world.rng.range(0.06);
    let rotation = with_assembler(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |building, state| {
            state.progress = 0.0;
            state.blocks.clear();
            building.rotation as f32 * 90.0
        },
    );
    let event = UnitProductionEvent {
        unit: reference,
        building: receiver.clone(),
        sound: config.create_sound.clone(),
        x: spawn.x,
        y: spawn.y,
        pitch,
        volume: config.create_sound_volume,
        reconstruction: false,
        assembly: true,
        rotation,
        unit_type: output,
    };
    fire_created(
        world,
        units,
        frame,
        &event,
        config.payload.block.id,
        detached,
    )?;
    Ok(event)
}

fn accept_assembled_ref(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    target: &BuildingRef,
    payload: &mut Payload,
    mut detached: Option<&mut Unit>,
) -> Result<bool, PayloadRuntimeError> {
    let (decision, overlay) = world.check_payload_accept_readonly_ref(
        target,
        target,
        payload,
        units,
        &frame.state,
        detached.as_deref(),
    )?;
    let Payload::Unit(payload) = payload else {
        unreachable!()
    };
    if let Some(overlay) = overlay {
        payload.show_overlay(overlay);
    }
    if let PayloadAcceptance::CannotUpgrade { receiver, .. } = &decision {
        let block = resolve_payload_build(world, units, receiver, detached.as_deref()).block;
        let mut roots = vec![payload.unit.as_mut()];
        if let Some(carrier) = detached.as_deref_mut() {
            roots.push(carrier);
        }
        frame
            .fire_trigger_with_detached_units(world, units, Trigger::CannotUpgrade, roots, None)
            .map_err(|error| PayloadRuntimeError::Event {
                block,
                error: error.to_string(),
            })?;
    }
    let mut roots = vec![payload.unit.as_ref()];
    if let Some(carrier) = detached.as_deref() {
        roots.push(carrier);
    }
    let (accepted, cancel) = world.finish_payload_accept(&decision, units, &frame.state, &roots);
    if cancel {
        payload.show_overlay("cancel");
    }
    Ok(accepted)
}

fn update_module_ref(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    config: &UnitAssemblerModule,
    delta: f32,
    mut detached: Option<&mut Unit>,
) -> Result<(), PayloadRuntimeError> {
    let UnitState::AssemblerModule(state) = state_ref(world, units, receiver, detached.as_deref())
    else {
        unreachable!()
    };
    if state.last_change != world.tile_changes {
        let previous = state.link.clone();
        let changes = world.tile_changes;
        with_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                let UnitState::AssemblerModule(state) = state else {
                    unreachable!()
                };
                state.last_change = changes;
            },
        );
        if let Some(link) = previous {
            super::unit_assembler_module::remove_module_access(
                world,
                &mut crate::entities::unit_combat_access::UnitCombatAccess::new(units),
                &link,
                receiver,
                detached.as_deref_mut(),
            );
        }
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let link = config.get_link(
            world,
            building.team,
            building.x,
            building.y,
            building.rotation,
        );
        with_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                let UnitState::AssemblerModule(state) = state else {
                    unreachable!()
                };
                state.link = link.clone();
            },
        );
        if let Some(link) = link {
            with_assembler(world, units, &link, detached.as_deref_mut(), |_, state| {
                if !state.modules.contains(receiver) {
                    state.modules.push(receiver.clone());
                }
            });
            super::unit_assembler_module::check_tier_access(
                world,
                &mut crate::entities::unit_combat_access::UnitCombatAccess::new(units),
                &link,
                detached.as_deref_mut(),
            );
        }
    }
    let arrived = with_state(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |building, state| {
            let UnitState::AssemblerModule(state) = state else {
                unreachable!()
            };
            state
                .payload
                .move_in_payload(building, &config.payload, delta, true)
        },
    );
    if !arrived {
        return Ok(());
    }
    let UnitState::AssemblerModule(state) = state_ref(world, units, receiver, detached.as_deref())
    else {
        unreachable!()
    };
    let Some(link) = state.link.clone() else {
        return Ok(());
    };
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let linked = resolve_payload_build(world, units, &link, detached.as_deref());
    let target = assembler_state(world, units, &link, detached.as_deref());
    let PayloadDefinition::Units(UnitDefinition::Assembler(assembler)) =
        &world.payloads.definitions[&linked.block]
    else {
        unreachable!()
    };
    let payload = state.payload.payload.as_ref().unwrap();
    if assembler.module_fits(
        linked,
        &config.payload.block,
        building.x,
        building.y,
        building.rotation,
    ) && !target.was_occupied
        && target.accept_content(
            assembler,
            linked,
            payload_key(payload),
            true,
            &frame.state.rules,
        )
        && building.efficiency > 0.0
    {
        let (spawn, id, sound_position) = (
            assembler.spawn_position(linked),
            linked.id,
            Vec2::new(linked.x, linked.y),
        );
        let payload = with_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                let UnitState::AssemblerModule(state) = state else {
                    unreachable!()
                };
                state.payload.payload.take().unwrap()
            },
        );
        with_assembler(world, units, &link, detached.as_deref_mut(), |_, state| {
            state.blocks.add_one(payload_key(&payload))
        });
        record_deposit(world, id, &payload, spawn, sound_position);
        units.retire_payload(world, payload);
    }
    Ok(())
}
