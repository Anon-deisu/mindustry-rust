// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadUnloader.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
use super::{
    payload_loader::PayloadLoader,
    payload_unloader::PayloadUnloader,
    update::{payload_state, resolve_payload_build, with_payload_state, PayloadEvent},
    BlockProducer, BuildPayload, Payload, PayloadDefinition, PayloadRuntime, PayloadRuntimeError,
    PayloadState,
};
use crate::{
    arc::math::{Mathf, Vec2},
    core::{runtime_context::UnitFrameContext, World},
    entities::{combat_world::CombatWorld, unit_world::UnitWorld, Unit},
    world::{
        building_ref::{with_building_ref_detached, BuildingRefTarget},
        consumers::{ConsumeItems, Consumer, ConsumerContext},
        BuildingRef, ItemContext, TILE_SIZE,
    },
    ContentId, EntityId,
};

impl PayloadRuntime {
    /// Calls updateTile on the referenced Java object, independently of its
    /// current live, carried or retired owning slot.
    pub fn update_one_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,

        receiver: &BuildingRef,
        delta: f32,
        mut detached: Option<&mut Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let definition = world.payloads.definitions[&building.block].clone();
        let holder = building.id;
        let reference_update = payload_state(world, units, receiver, detached.as_deref())
            .payload()
            .and_then(|payload| super::reference_update::needs_reference_update(payload, world));
        if let Some(payload_reference) = reference_update {
            let block = payload_state(world, units, receiver, detached.as_deref())
                .payload().unwrap().content_id();
            super::reference_update::update_power_payload_ref(
                world,
                combat,
                &mut crate::entities::UnitCombatAccess::new(units),
                frame,
                &payload_reference,
                delta,
                false,
                detached.as_deref_mut(),
            ).map_err(|error| PayloadRuntimeError::Event { block, error: error.to_string() })?;
            // Java reads this.payload again after the synchronous update.
            if payload_state(world, units, receiver, detached.as_deref())
                .payload().unwrap().is_dead()
            {
                let payload = with_payload_state(
                    world, units, receiver, detached.as_deref_mut(), |_, state| state.take(),
                ).unwrap();
                units.retire_payload(world, payload);
            }
        } else {
            let payload = with_payload_state(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |_, state| state.take(),
            );
            if let Some(payload) = payload {
                match payload.update(world, units, combat, frame, detached.as_deref_mut(), None, Some(holder), delta) {
                    Ok(payload) if payload.is_dead() => units.retire_payload(world, payload),
                    Ok(payload) => with_payload_state(
                        world,
                        units,
                        receiver,
                        detached.as_deref_mut(),
                        |_, state| state.put(payload),
                    ),
                    Err((error, payload)) => {
                        with_payload_state(
                            world,
                            units,
                            receiver,
                            detached.as_deref_mut(),
                            |_, state| state.put(payload),
                        );
                        return Err(error);
                    }
                }
            }
        }
        match definition {
            PayloadDefinition::Extra(config) => {
                let events = config.update_ref(
                    world,
                    units,
                    combat,
                    frame,
                    receiver,
                    delta,
                    detached.as_deref_mut(),
                )?;
                world
                    .payloads
                    .events
                    .extend(events.into_iter().map(PayloadEvent::Extra));
            }
            PayloadDefinition::Units(_) => {
                if let Some(event) = crate::world::blocks::units::UnitDefinition::update_tile_ref(
                    world,
                    units,
                    combat,
                    frame,
                    receiver,
                    delta,
                    detached.as_deref_mut(),
                )? {
                    world.payloads.events.push(PayloadEvent::UnitCreated(event));
                }
            }
            PayloadDefinition::Conveyor(block) => Self::update_conveyor_ref(
                world,
                units,
                combat,
                frame,
                receiver,
                &block,
                delta,
                detached.as_deref_mut(),
            )?,
            PayloadDefinition::Router(block) => {
                Self::update_conveyor_ref(
                    world,
                    units,
                    combat,
                    frame,
                    receiver,
                    &block.conveyor,
                    delta,
                    detached.as_deref_mut(),
                )?;
                with_payload_state(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |building, state| {
                        let PayloadState::Router(state) = state else {
                            unreachable!()
                        };
                        state.control_time -= delta;
                        state.smooth_rot = Mathf::slerp_delta(
                            state.smooth_rot,
                            building.rotation as f32 * 90.0,
                            0.2,
                            delta,
                        );
                    },
                );
            }
            PayloadDefinition::Block(_) => {}
            PayloadDefinition::Constructor(config) => Self::update_producer_ref(
                world,
                units,
                combat,
                frame,
                receiver,
                &config.producer,
                None,
                delta,
                detached.as_deref_mut(),
            )?,
            PayloadDefinition::SingleBlockProducer(config) => Self::update_producer_ref(
                world,
                units,
                combat,
                frame,
                receiver,
                &config.producer,
                Some(config.result),
                delta,
                detached.as_deref_mut(),
            )?,
            PayloadDefinition::Loader(block) => {
                let building = resolve_payload_build(world, units, receiver, detached.as_deref());
                let PayloadState::Loader(state) =
                    payload_state(world, units, receiver, detached.as_deref())
                else {
                    unreachable!()
                };
                if state.should_export(building, &world.blocks) {
                    Self::move_out_ref(
                        world,
                        units,
                        combat,
                        frame,
                        receiver,
                        &block.payload,
                        delta,
                        detached.as_deref_mut(),
                    )?;
                } else {
                    load_contents_ref(
                        world,
                        units,
                        receiver,
                        &block,
                        delta,
                        ItemContext {
                            rules: &frame.state.rules,
                        },
                        detached.as_deref_mut(),
                    )?;
                }
            }
            PayloadDefinition::Unloader(block) => {
                with_payload_state(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |_, state| {
                        let PayloadState::Unloader(state) = state else {
                            unreachable!()
                        };
                        state.last_output_power = 0.0;
                    },
                );
                let PayloadState::Unloader(state) =
                    payload_state(world, units, receiver, detached.as_deref())
                else {
                    unreachable!()
                };
                if state.should_export(&world.blocks) {
                    let Payload::Build(payload) = state.loader.base.payload.as_ref().unwrap()
                    else {
                        unreachable!()
                    };
                    let payload_block = world.block(payload.build.block);
                    if payload_block.instant_deconstruct {
                        let base =
                            resolve_payload_build(world, units, receiver, detached.as_deref());
                        let event = PayloadEvent::Deconstruct {
                            block: payload_block.id,
                            x: base.x,
                            y: base.y,
                            size: payload_block.size as f32,
                        };
                        world.payloads.events.push(event);
                        let payload = with_payload_state(
                            world,
                            units,
                            receiver,
                            detached.as_deref_mut(),
                            |_, state| state.take().unwrap(),
                        );
                        units.retire_payload(world, payload);
                    } else {
                        Self::move_out_ref(
                            world,
                            units,
                            combat,
                            frame,
                            receiver,
                            &block.loader.payload,
                            delta,
                            detached.as_deref_mut(),
                        )?;
                    }
                } else {
                    unload_contents_ref(
                        world,
                        units,
                        receiver,
                        &block,
                        delta,
                        detached.as_deref_mut(),
                    );
                }
                dump_contents_ref(
                    world,
                    units,
                    combat,
                    frame,
                    receiver,
                    &block,
                    delta,
                    detached.as_deref_mut(),
                )?;
            }
            PayloadDefinition::Void(block) => {
                let removed = with_payload_state(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |building, state| {
                        let PayloadState::Void(state) = state else {
                            unreachable!()
                        };
                        if state.move_in_payload(building, &block.payload, delta, false)
                            && building.efficiency > 0.0
                        {
                            Some((
                                state.payload.take().unwrap(),
                                building.id,
                                building.x,
                                building.y,
                            ))
                        } else {
                            None
                        }
                    },
                );
                if let Some((payload, building, x, y)) = removed {
                    units.retire_payload(world, payload);
                    world.payloads.events.push(PayloadEvent::Incinerate {
                        building,
                        effect: block.incinerate_effect,
                        sound: block.incinerate_sound,
                        x,
                        y,
                    });
                }
            }
        }
        Ok(())
    }

    fn update_producer_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,

        receiver: &BuildingRef,
        block: &BlockProducer,
        fixed_recipe: Option<ContentId>,
        delta: f32,
        mut detached: Option<&mut Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let PayloadState::Producer(state) =
            payload_state(world, units, receiver, detached.as_deref())
        else {
            unreachable!()
        };
        let recipe = fixed_recipe.or(state.recipe);
        let producing =
            recipe.is_some() && building.efficiency > 0.0 && state.payload.payload.is_none();
        let edelta = building.edelta(delta);
        let scaled_delta = building.delta(delta);
        if producing {
            let recipe = recipe.unwrap();
            let build_time = world.block(recipe).build_time;
            let complete = with_payload_state(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |_, state| {
                    let PayloadState::Producer(state) = state else {
                        unreachable!()
                    };
                    state.progress += block.build_speed * edelta;
                    state.progress >= build_time
                },
            );
            if complete {
                let mut consumed = block.payload.block.clone();
                consumed.consumers.push(Consumer::Items(ConsumeItems::new(
                    BlockProducer::requirements(Some(world.block(recipe)), &frame.state.rules),
                )));
                with_building_ref_detached(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |target, world, _, _| {
                        let building = match target {
                            BuildingRefTarget::Live(id) => world.buildings.get_mut(&id).unwrap(),
                            BuildingRefTarget::Payload(payload) => &mut payload.build,
                        };
                        building.consume(
                            &consumed,
                            ConsumerContext {
                                items: &world.items,
                                liquids: &world.liquids,
                            },
                        );
                    },
                );
                let building = resolve_payload_build(world, units, receiver, detached.as_deref());
                let (team, x, y, id) = (building.team, building.x, building.y, building.id);
                let graph_id = if world.block(recipe).has_power {
                    let graph = crate::world::blocks::power::PowerGraph::new();
                    let id = graph.id();
                    world.logistics.graphs.insert(id, graph);
                    id
                } else {
                    // Building.create constructs no PowerModule for this recipe.
                    0
                };
                let mut payload = BuildPayload::new(
                    world.block(recipe),
                    team,
                    (world.item_count, world.liquid_count),
                    graph_id,
                    world.empty_tile_ref(),
                );
                payload.initialize_state(world);
                let payload = Payload::Build(payload);
                let size = payload.size(&world.blocks) / TILE_SIZE;
                with_payload_state(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |_, state| {
                        let PayloadState::Producer(state) = state else {
                            unreachable!()
                        };
                        state.payload.payload = Some(payload);
                        state.payload.pay_vector = Vec2::new(0.0, 0.0);
                        state.progress %= 1.0;
                    },
                );
                world.payloads.events.push(PayloadEvent::ProducedBlock {
                    building: id,
                    block: recipe,
                    x,
                    y,
                    size,
                });
            }
        }
        with_payload_state(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                let PayloadState::Producer(state) = state else {
                    unreachable!()
                };
                state.heat += (if producing { 1.0 } else { 0.0 } - state.heat)
                    * (0.15 * delta).clamp(0.0, 1.0);
                state.time += state.heat * scaled_delta;
            },
        );
        Self::move_out_ref(
            world,
            units,
            combat,
            frame,
            receiver,
            &block.payload,
            delta,
            detached,
        )
    }
}

fn load_contents_ref(
    world: &mut World,
    units: &mut UnitWorld,
    receiver: &BuildingRef,
    block: &PayloadLoader,
    delta: f32,
    context: ItemContext<'_>,
    detached: Option<&mut Unit>,
) -> Result<(), PayloadRuntimeError> {
    // loadContents only performs synchronous module and subtype item/liquid
    // operations. The same live pair is moved for this borrow, never recreated.
    with_building_ref_detached(
        world,
        units,
        receiver,
        detached,
        |target, world, _, _| match target {
            BuildingRefTarget::Live(id) => {
                let mut building = world.buildings.remove(&id).unwrap();
                let mut state = world.payloads.states.remove(&id).unwrap();
                let PayloadState::Loader(loader) = &mut state else {
                    unreachable!()
                };
                let result = if loader
                    .base
                    .move_in_payload(&building, &block.payload, delta, true)
                {
                    block.load_contents(world, &mut building, loader, delta, context)
                } else {
                    Ok(())
                };
                world.buildings.insert(id, building);
                world.payloads.states.insert(id, state);
                result
            }
            BuildingRefTarget::Payload(receiver) => {
                let PayloadState::Loader(loader) = receiver.payloads.as_mut().unwrap().as_mut()
                else {
                    unreachable!()
                };
                if loader
                    .base
                    .move_in_payload(&receiver.build, &block.payload, delta, true)
                {
                    block.load_contents(world, &mut receiver.build, loader, delta, context)
                } else {
                    Ok(())
                }
            }
        },
    )
}

fn unload_contents_ref(
    world: &mut World,
    units: &mut UnitWorld,
    receiver: &BuildingRef,
    block: &PayloadUnloader,
    delta: f32,
    detached: Option<&mut Unit>,
) {
    with_building_ref_detached(world, units, receiver, detached, |target, world, _, _| {
        let (building, state) = match target {
            BuildingRefTarget::Live(id) => (
                world.buildings.get_mut(&id).unwrap(),
                world.payloads.states.get_mut(&id).unwrap(),
            ),
            BuildingRefTarget::Payload(receiver) => (
                &mut receiver.build,
                receiver.payloads.as_mut().unwrap().as_mut(),
            ),
        };
        let PayloadState::Unloader(state) = state else {
            unreachable!()
        };
        if state
            .loader
            .base
            .move_in_payload(building, &block.loader.payload, delta, true)
        {
            block.unload_contents(building, state, &world.blocks, world.time, delta);
        }
    });
}

fn dump_contents_ref(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    block: &PayloadUnloader,
    delta: f32,
    detached: Option<&mut Unit>,
) -> Result<(), PayloadRuntimeError> {
    let mut access = crate::entities::UnitCombatAccess::new(units);
    block
        .dump_contents(world, combat, &mut access, frame, receiver, delta, detached)
        .map_err(|error| PayloadRuntimeError::Event {
            block: block.loader.payload.block.id,
            error: error.to_string(),
        })
}
