// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadUnloader.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
use super::{
    BlockProducer, BuildPayload, BuildingOwnedState, Payload, PayloadRef, PayloadDefinition, PayloadRuntime, PayloadRuntimeError,
    PayloadState,
    payload_loader::PayloadLoader,
    payload_unloader::PayloadUnloader,
    update::{
        PayloadEvent, payload_state, resolve_payload_build, with_payload_state,
        with_payload_state_base,
    },
};
use crate::{
    arc::graphics::Color,
    arc::math::{Mathf, Vec2},
    core::{World, runtime_context::UnitFrameContext},
    entities::{Unit, combat_world::CombatWorld, unit_world::UnitWorld},
    world::{
        BuildingRef, Definition, ItemContext, TILE_SIZE,
        building_ref::{BuildingRefTarget, with_building_ref_detached},
        consumers::{ConsumerContext, ConsumptionInputs},
    },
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
        let definition = world.payloads.definitions[&building.block.object_id()].clone();
        let payload = match payload_state(world, units, receiver, detached.as_deref()) {
            // Factory, reconstructor, assembler and module override updateTile
            // without calling PayloadBlockBuild.updateTile.
            PayloadState::Units(_) => None,
            state => state.payload().cloned(),
        };
        if let Some(payload) = payload {
            payload.update(world, units, combat, frame, detached.as_deref_mut(),
                None, Some(receiver.clone()), delta)?;
            // updateTile may replace the holder field; Java reads it again.
            let current = payload_state(world, units, receiver, detached.as_deref()).payload().unwrap().clone();
            if current.is_dead_with_detached(world, units, detached.as_deref(), None) {
                with_payload_state(world, units, receiver, detached.as_deref_mut(), |_, state| { state.take(); });
            }
        }
        let kind = {
            let config = definition.borrow();
            match &*config {
                PayloadDefinition::Extra(_) => 0,
                PayloadDefinition::Units(_) => 1,
                PayloadDefinition::Conveyor(_) => 2,
                PayloadDefinition::Router(_) => 3,
                PayloadDefinition::Block(_) | PayloadDefinition::UnitBlock(_) => 4,
                PayloadDefinition::Constructor(_) => 5,
                PayloadDefinition::SingleBlockProducer(_) => 6,
                PayloadDefinition::Loader(_) => 7,
                PayloadDefinition::Unloader(_) => 8,
                PayloadDefinition::Void(_) => 9,
            }
        };
        match kind {
            0 => {
                let events = super::extra_runtime::PayloadExtraDefinition::update_ref(
                    &definition,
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
            1 => {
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
            2 => Self::update_conveyor_ref(
                world,
                units,
                combat,
                frame,
                receiver,
                &definition,
                delta,
                detached.as_deref_mut(),
            )?,
            3 => {
                Self::update_conveyor_ref(
                    world,
                    units,
                    combat,
                    frame,
                    receiver,
                    &definition,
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
            4 => {}
            5 => Self::update_producer_ref(
                world,
                units,
                combat,
                frame,
                receiver,
                &definition,
                delta,
                detached.as_deref_mut(),
            )?,
            6 => Self::update_producer_ref(
                world,
                units,
                combat,
                frame,
                receiver,
                &definition,
                delta,
                detached.as_deref_mut(),
            )?,
            7 => {
                let building = resolve_payload_build(world, units, receiver, detached.as_deref());
                let PayloadState::Loader(state) =
                    payload_state(world, units, receiver, detached.as_deref())
                else {
                    unreachable!()
                };
                if state.should_export(building, world, units, detached.as_deref()) {
                    Self::move_out_ref(
                        world,
                        units,
                        combat,
                        frame,
                        receiver,
                        &definition,
                        delta,
                        detached.as_deref_mut(),
                    )?;
                } else {
                    load_contents_ref(
                        world,
                        units,
                        combat,
                        receiver,
                        &definition,
                        delta,
                        frame,
                        detached.as_deref_mut(),
                    )?;
                }
            }
            8 => {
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
                if state.should_export(world, units, detached.as_deref()) {
                    let reference = super::payload_loader::build_reference(state.loader.base.payload.as_ref().unwrap()).unwrap();
                    let payload = world.resolve_building_ref_with_detached(units, &reference, &[], detached.as_deref().as_slice(), &[]);
                    let payload_block = world.resolve_block(&payload.block);
                    if payload_block.instant_deconstruct {
                        let base =
                            resolve_payload_build(world, units, receiver, detached.as_deref());
                        frame.emit_plain_effect(
                            &world.timers,
                            &payload_block.break_effect,
                            base.x,
                            base.y,
                            payload_block.size as f32,
                            Color::WHITE,
                        );
                        let payload = with_payload_state(
                            world,
                            units,
                            receiver,
                            detached.as_deref_mut(),
                            |_, state| state.take().unwrap(),
                        );
                        drop(payload);
                    } else {
                        Self::move_out_ref(
                            world,
                            units,
                            combat,
                            frame,
                            receiver,
                            &definition,
                            delta,
                            detached.as_deref_mut(),
                        )?;
                    }
                } else {
                    unload_contents_ref(
                        world,
                        units,
                        receiver,
                        &definition,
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
                    &definition,
                    delta,
                    detached.as_deref_mut(),
                )?;
            }
            _ => {
                let arrived = Self::move_in_payload_ref(world, units, receiver, &definition, delta, false, detached.as_deref_mut());
                let removed = with_payload_state(world, units, receiver, detached.as_deref_mut(), |building, state| {
                    if arrived && building.efficiency > 0.0 {
                        Some((state.take().unwrap(), building.id, building.x, building.y))
                    } else { None }
                });
                if let Some((payload, _building, x, y)) = removed {
                    drop(payload);
                    let effect = void_config(&definition).incinerate_effect.clone();
                    frame.emit_plain_effect(&world.timers, &effect, x, y, 0.0, Color::WHITE);
                    let sound = void_config(&definition).incinerate_sound.clone();
                    frame.services.sound_at(&mut world.rng, &sound, x, y, 1.0, 1.0);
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
        definition: &Definition<PayloadDefinition>,
        delta: f32,
        mut detached: Option<&mut Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let PayloadState::Producer(state) =
            payload_state(world, units, receiver, detached.as_deref())
        else {
            unreachable!()
        };
        let recipe = match &*definition.borrow() {
            PayloadDefinition::Constructor(_) => state.recipe.clone(),
            PayloadDefinition::SingleBlockProducer(config) => Some(config.result.clone()),
            _ => unreachable!(),
        };
        let producing =
            recipe.is_some() && building.efficiency > 0.0 && state.payload.payload.is_none();
        let edelta = building.edelta(delta);
        let scaled_delta = building.delta(delta);
        if producing {
            let recipe = recipe.unwrap();
            let build_time = world.resolve_block(&recipe).build_time;
            let complete = with_payload_state(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |_, state| {
                    let PayloadState::Producer(state) = state else {
                        unreachable!()
                    };
                    state.progress += producer_config(definition).build_speed * edelta;
                    state.progress >= build_time
                },
            );
            if complete {
                with_building_ref_detached(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |target, world, _, _| {
                        let (building, state) = match target {
                            BuildingRefTarget::Live(id) => (world.buildings.get_mut(&id).unwrap(), &world.payloads.states[&id]),
                            BuildingRefTarget::Payload(payload) => (&mut payload.build, payload.payloads.as_deref().unwrap()),
                        };
                        building.consume_inputs(
                            world.blocks.resolve(&building.block),
                            ConsumerContext {
                                items: &world.items,
                                liquids: &world.liquids,
                            },
                            ConsumptionInputs::for_payload(definition, state, &world.blocks, &frame.state.rules),
                        );
                    },
                );
                let building = resolve_payload_build(world, units, receiver, detached.as_deref());
                let (team, x, y) = (building.team, building.x, building.y);
                let graph_id = if world.resolve_block(&recipe).has_power {
                    let graph = crate::world::blocks::power::PowerGraph::new();
                    let id = graph.id();
                    world.logistics.graphs.insert(id, graph);
                    id
                } else {
                    // Building.create constructs no PowerModule for this recipe.
                    0
                };
                let mut owned = BuildingOwnedState::new(
                    world.resolve_block(&recipe),
                    team,
                    (world.item_count, world.liquid_count),
                    graph_id,
                    world.empty_tile_ref(),
                    &world.liquids,
                );
                owned.initialize_state(world, units);
                let reference = owned.build.object_ref();
                world.retain_removed_building(owned);
                let payload = PayloadRef::new(Payload::Build(BuildPayload::new(reference)));
                let size = payload.size(world, units) / TILE_SIZE;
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
                    },
                );
                frame.emit_plain_effect(
                    &world.timers,
                    &world.resolve_block(&recipe).place_effect,
                    x,
                    y,
                    size,
                    Color::WHITE,
                );
                with_payload_state(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |_, state| {
                        let PayloadState::Producer(state) = state else {
                            unreachable!()
                        };
                        state.payload.pay_vector = Vec2::new(0.0, 0.0);
                        state.progress %= 1.0;
                    },
                );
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
            world, units, combat, frame, receiver, definition, delta, detached,
        )
    }
}

fn load_contents_ref(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    receiver: &BuildingRef,
    definition: &Definition<PayloadDefinition>,
    delta: f32,
    frame: &mut UnitFrameContext<'_, '_>,
    mut detached: Option<&mut Unit>,
) -> Result<(), PayloadRuntimeError> {
    if PayloadRuntime::move_in_payload_ref(world, units, receiver, definition, delta, true, detached.as_deref_mut()) {
        PayloadLoader::load_contents(definition, world, combat,
            &mut crate::entities::UnitCombatAccess::new(units), frame, receiver, delta, detached)
            .map_err(|error| PayloadRuntimeError::Event {
                block: definition.content_ref().id(), error: error.to_string(),
            })?;
    }
    Ok(())
}

fn unload_contents_ref(
    world: &mut World,
    units: &mut UnitWorld,
    receiver: &BuildingRef,
    definition: &Definition<PayloadDefinition>,
    delta: f32,
    mut detached: Option<&mut Unit>,
) {
    if PayloadRuntime::move_in_payload_ref(world, units, receiver, definition, delta, true, detached.as_deref_mut()) {
        PayloadUnloader::unload_contents(definition, world, units, receiver, delta, detached);
    }
}

fn dump_contents_ref(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    definition: &Definition<PayloadDefinition>,
    delta: f32,
    detached: Option<&mut Unit>,
) -> Result<(), PayloadRuntimeError> {
    let mut access = crate::entities::UnitCombatAccess::new(units);
    PayloadUnloader::dump_contents(
        definition,
        world,
        combat,
        &mut access,
        frame,
        receiver,
        delta,
        detached,
    )
    .map_err(|error| PayloadRuntimeError::Event {
        block: definition.content_ref().id(),
        error: error.to_string(),
    })
}

fn loader_config(definition: &Definition<PayloadDefinition>) -> std::cell::Ref<'_, PayloadLoader> {
    std::cell::Ref::map(definition.borrow(), |definition| {
        let PayloadDefinition::Loader(config) = definition else {
            unreachable!("loader operation uses its original definition")
        };
        config
    })
}

fn unloader_config(
    definition: &Definition<PayloadDefinition>,
) -> std::cell::Ref<'_, PayloadUnloader> {
    std::cell::Ref::map(definition.borrow(), |definition| {
        let PayloadDefinition::Unloader(config) = definition else {
            unreachable!("unloader operation uses its original definition")
        };
        config
    })
}

fn producer_config(
    definition: &Definition<PayloadDefinition>,
) -> std::cell::Ref<'_, BlockProducer> {
    std::cell::Ref::map(definition.borrow(), |definition| match definition {
        PayloadDefinition::Constructor(config) => &config.producer,
        PayloadDefinition::SingleBlockProducer(config) => &config.producer,
        _ => unreachable!("producer operation uses its original definition"),
    })
}

fn void_config(
    definition: &Definition<PayloadDefinition>,
) -> std::cell::Ref<'_, super::PayloadVoid> {
    std::cell::Ref::map(definition.borrow(), |definition| {
        let PayloadDefinition::Void(config) = definition else {
            unreachable!("void operation uses its original definition")
        };
        config
    })
}
