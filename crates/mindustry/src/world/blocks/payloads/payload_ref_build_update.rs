// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use super::{BuildingOwnedState, Payload, PayloadRef, PayloadRuntime, runtime::PayloadRuntimeError};
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitRef, UnitWorld},
    world::BuildingRef,
};

impl PayloadRef {
    pub fn update(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut Unit>,
        unit_holder: Option<UnitRef>,
        _building_holder: Option<BuildingRef>,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let receiver = {
            let payload = self.borrow();
            match &*payload {
                // UnitType.updatePayload has no built-in overrides.
                Payload::Unit(_) => return Ok(()),
                Payload::Build(payload) => payload.build.clone(),
            }
        };
        let block_ref = {
            let building = world.resolve_building_ref_with_detached(
                units,
                &receiver,
                &[],
                detached_unit.as_deref().as_slice(),
                &[],
            );
            let block = world.resolve_block(&building.block);
            if unit_holder.is_some()
                && (!block.update_in_units
                    || (!frame.state.rules.borrow().unit_payload_update && !block.always_update_in_units))
            {
                return Ok(());
            }
            building.block.clone()
        };
        let empty_tile = world.empty_tile_ref();
        world.resolve_building_ref_mut(units, &receiver, None).bind_tile_ref(empty_tile);
        if world.payloads.definitions.contains_key(&block_ref.object_id()) {
            // A carried payload block updates its own contents through the same
            // receiver. Restore its full state before any nested updateTile call.
            let update_tile = world.with_building_owned_state_mut(units, &receiver, |owned, world, units| {
                use crate::world::consumers::{ConsumerContext, ConsumptionInputs, ConsumptionState};
                let building = &mut owned.build;
                let state = owned.payloads.as_deref().unwrap();
                let block = world.resolve_block(&building.block);
                let definition = &world.payloads.definitions[&building.block.object_id()];
                building.update_time_scale(delta);
                let mut consumption = ConsumptionState::base(building);
                consumption.cheating = frame.state.rules.borrow().teams.get(building.team).cheat;
                consumption.should_consume = world.payloads.payload_should_consume(
                    world, building, state, units, frame.state,
                );
                building.update_consumption_inputs(
                    block, delta, consumption,
                    ConsumerContext { items: &world.items, liquids: &world.liquids },
                    ConsumptionInputs::for_payload(definition, state, &world.blocks, &frame.state.rules),
                    None,
                );
                building.enabled || !block.no_update_disabled
            });
            if update_tile {
                return PayloadRuntime::update_one_ref(
                    world, units, combat, frame, &receiver, delta, detached_unit,
                );
            }
            return Ok(());
        }
        if world.logistics.definitions.get(&block_ref.object_id()).is_some_and(|definition| {
            super::reference_update::needs_reference_update(definition.borrow().kind())
        }) {
            // These families execute synchronous lifecycle callbacks and must
            // keep the receiver's canonical state visible throughout the call.
            let result = super::reference_update::update_payload_ref(
                world,
                combat,
                &mut UnitCombatAccess::new(units),
                frame,
                &receiver,
                delta,
                detached_unit,
            );
            return result.map_err(|error| PayloadRuntimeError::Event {
                block: block_ref.id(),
                error: error.to_string(),
            });
        }
        world.with_building_owned_state(units, &receiver, |state, world, units| {
            match update_owned_building_payload(
                state,
                world,
                units,
                combat,
                frame,
                detached_unit,
                delta,
            ) {
                Ok(state) => (state, Ok(())),
                Err((error, state)) => (state, Err(error)),
            }
        })
    }
}

/// The old BuildPayload update body, operating on the single canonical owned
/// state. Every success and error returns those same mutated component objects.
fn update_owned_building_payload(
    mut payload: BuildingOwnedState,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    detached_unit: Option<&mut Unit>,
    delta: f32,
) -> Result<BuildingOwnedState, (PayloadRuntimeError, BuildingOwnedState)> {
    if world
        .production
        .blocks
        .contains_key(&payload.build.block.object_id())
    {
        let (building, state, result) =
            crate::world::blocks::production::runtime::ProductionRuntime::update_payload(
                world,
                combat,
                &mut crate::entities::UnitCombatAccess::new(units),
                frame,
                payload.build,
                payload.production.map(|state| *state),
                delta,
                detached_unit,
            );
        payload.build = building;
        payload.production = Some(Box::new(state));
        match result {
            Ok(()) => Ok(payload),
            Err(error) => Err((
                PayloadRuntimeError::Event {
                    block: payload.build.block.id(),
                    error: error.to_string(),
                },
                payload,
            )),
        }
    } else if world
        .defense
        .blocks
        .get(&payload.build.block.object_id())
        .is_some_and(|definition| {
            matches!(
                &*definition.borrow(),
                crate::world::blocks::defense::runtime::DefenseBlock::Wall(_)
            )
        })
    {
        // WallBuild inherits Building.updatePayload and the empty updateTile.
        use crate::world::consumers::{ConsumerContext, ConsumptionState};
        payload.build.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&payload.build);
        consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
        payload.build.update_consumption(
            world.resolve_block(&payload.build.block),
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        Ok(payload)
    } else if world
        .defense
        .blocks
        .get(&payload.build.block.object_id())
        .is_some_and(|definition| {
            matches!(
                &*definition.borrow(),
                crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(_)
            )
        })
    {
        let crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state) =
            payload.defense.as_mut().unwrap().defense.as_mut().unwrap()
        else {
            unreachable!()
        };
        let result =
            crate::world::blocks::defense::runtime::DefenseRuntime::update_build_turret_payload(
                world,
                combat,
                units,
                frame,
                &mut payload.build,
                state,
                delta,
                detached_unit,
            );
        match result {
            Ok(()) => Ok(payload),
            Err(error) => Err((
                PayloadRuntimeError::Event {
                    block: payload.build.block.id(),
                    error: error.to_string(),
                },
                payload,
            )),
        }
    } else if world
        .defense
        .blocks
        .get(&payload.build.block.object_id())
        .is_some_and(|definition| {
            matches!(
                &*definition.borrow(),
                crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(_)
            )
        })
    {
        use crate::world::consumers::{ConsumerContext, ConsumptionState};
        let crate::world::blocks::defense::runtime::DefenseState::RepairTurret(state) =
            payload.defense.as_mut().unwrap().defense.as_mut().unwrap()
        else {
            unreachable!()
        };
        payload.build.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&payload.build);
        consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
        consumption.should_consume = state.should_consume(&payload.build);
        payload.build.update_consumption(
            world.resolve_block(&payload.build.block),
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        if payload.build.enabled || !world.resolve_block(&payload.build.block).no_update_disabled {
            state.update_tile(
                &mut payload.build,
                world,
                &mut crate::entities::UnitCombatAccess::new(units),
                delta,
                detached_unit,
            );
        }
        Ok(payload)
    } else if world
        .defense
        .blocks
        .get(&payload.build.block.object_id())
        .is_some_and(|definition| {
            matches!(
                &*definition.borrow(),
                crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(_)
            )
        })
    {
        use crate::world::consumers::{ConsumerContext, ConsumptionState};
        let crate::world::blocks::defense::runtime::DefenseState::RepairTower(state) =
            payload.defense.as_mut().unwrap().defense.as_mut().unwrap()
        else {
            unreachable!()
        };
        payload.build.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&payload.build);
        consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
        consumption.should_consume = state.should_consume();
        payload.build.update_consumption(
            world.resolve_block(&payload.build.block),
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        if payload.build.enabled || !world.resolve_block(&payload.build.block).no_update_disabled {
            state.update_tile(
                &payload.build,
                world,
                &mut crate::entities::UnitCombatAccess::new(units),
                frame,
                delta,
                detached_unit,
            );
        }
        Ok(payload)
    } else if world
        .cargo
        .definitions
        .contains_key(&payload.build.block.object_id())
    {
        let result = crate::world::blocks::units::CargoRuntime::update_payload(
            world,
            units,
            combat,
            frame,
            &mut payload.build,
            payload.cargo.as_ref().unwrap(),
            delta,
            detached_unit,
        );
        match result {
            Ok(()) => Ok(payload),
            Err(error) => Err((
                PayloadRuntimeError::Event {
                    block: payload.build.block.id(),
                    error: error.to_string(),
                },
                payload,
            )),
        }
    } else if world
        .logistics
        .definitions
        .get(&payload.build.block.object_id())
        .is_some_and(|definition| {
            matches!(
                &*definition.borrow(),
                crate::world::blocks::distribution::runtime::LogisticsBlock::BeamNode(_)
            )
        })
    {
        use crate::world::consumers::{ConsumerContext, ConsumptionState};
        payload.build.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&payload.build);
        consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
        payload.build.update_consumption(
            world.resolve_block(&payload.build.block),
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        if payload.build.enabled || !world.resolve_block(&payload.build.block).no_update_disabled {
            let crate::world::blocks::distribution::runtime::LogisticsState::BeamNode(state) =
                payload.logistics.as_deref_mut().unwrap()
            else {
                unreachable!()
            };
            crate::world::blocks::power::beam_node::update_payload(
                world,
                &mut crate::entities::UnitCombatAccess::new(units),
                &mut payload.build,
                state,
                detached_unit,
            );
        }
        Ok(payload)
    } else if world
        .logistics
        .definitions
        .contains_key(&payload.build.block.object_id())
    {
        if matches!(
            payload.logistics.as_deref(),
            Some(
                crate::world::blocks::distribution::runtime::LogisticsState::ItemSource(_)
                    | crate::world::blocks::distribution::runtime::LogisticsState::ItemVoid(_)
            )
        ) {
            use crate::world::blocks::distribution::runtime::LogisticsState;
            use crate::world::consumers::{ConsumerContext, ConsumptionState};
            payload.build.update_time_scale(delta);
            let mut consumption = ConsumptionState::base(&payload.build);
            consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
            payload.build.update_consumption(
                world.resolve_block(&payload.build.block),
                delta,
                consumption,
                ConsumerContext {
                    items: &world.items,
                    liquids: &world.liquids,
                },
            );
            if payload.build.enabled
                || !world.resolve_block(&payload.build.block).no_update_disabled
            {
                if let LogisticsState::ItemSource(state) = payload.logistics.as_deref_mut().unwrap()
                {
                    let result = crate::world::blocks::sandbox::item_runtime::update_payload(
                        world,
                        combat,
                        &mut crate::entities::UnitCombatAccess::new(units),
                        frame,
                        &mut payload.build,
                        state,
                        delta,
                        detached_unit,
                    );
                    if let Err(error) = result {
                        return Err((
                            PayloadRuntimeError::Event {
                                block: payload.build.block.id(),
                                error: error.to_string(),
                            },
                            payload,
                        ));
                    }
                }
            }
            return Ok(payload);
        }
        if matches!(
            payload.logistics.as_deref(),
            Some(
                crate::world::blocks::distribution::runtime::LogisticsState::LiquidSource(_)
                    | crate::world::blocks::distribution::runtime::LogisticsState::LiquidVoid
            )
        ) {
            use crate::world::blocks::distribution::runtime::LogisticsState;
            use crate::world::consumers::{ConsumerContext, ConsumptionState};
            payload.build.update_time_scale(delta);
            let mut consumption = ConsumptionState::base(&payload.build);
            consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
            payload.build.update_consumption(
                world.resolve_block(&payload.build.block),
                delta,
                consumption,
                ConsumerContext {
                    items: &world.items,
                    liquids: &world.liquids,
                },
            );
            if payload.build.enabled
                || !world.resolve_block(&payload.build.block).no_update_disabled
            {
                if let LogisticsState::LiquidSource(state) = payload.logistics.as_deref().unwrap() {
                    let reference = payload.build.object_ref();
                    let result = crate::world::blocks::sandbox::LiquidSource::update(
                        world,
                        combat,
                        &mut crate::entities::UnitCombatAccess::new(units),
                        frame,
                        &reference,
                        state.source.clone(),
                        detached_unit,
                        Some(&mut payload.build),
                    );
                    if let Err(error) = result {
                        return Err((
                            PayloadRuntimeError::Event {
                                block: payload.build.block.id(),
                                error: error.to_string(),
                            },
                            payload,
                        ));
                    }
                }
            }
            return Ok(payload);
        }
        if matches!(
            payload.logistics.as_deref(),
            Some(
                crate::world::blocks::distribution::runtime::LogisticsState::LiquidBlock
                    | crate::world::blocks::distribution::runtime::LogisticsState::LiquidJunction
                    | crate::world::blocks::distribution::runtime::LogisticsState::PowerGenerator(_)
                    | crate::world::blocks::distribution::runtime::LogisticsState::Storage { .. }
            )
        ) {
            // LiquidBuild, LiquidJunctionBuild, GeneratorBuild and StorageBuild
            // inherit Building.updatePayload and the empty updateTile.
            use crate::world::consumers::{ConsumerContext, ConsumptionState};
            payload.build.update_time_scale(delta);
            let mut consumption = ConsumptionState::base(&payload.build);
            consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
            payload.build.update_consumption(
                world.resolve_block(&payload.build.block),
                delta,
                consumption,
                ConsumerContext {
                    items: &world.items,
                    liquids: &world.liquids,
                },
            );
            return Ok(payload);
        }
        if crate::world::blocks::distribution::runtime::LogisticsRuntime::update_power_payload(
            world,
            frame,
            &mut payload.build,
            payload.logistics.as_mut().unwrap(),
            delta,
        ) {
            Ok(payload)
        } else {
            Err((
                PayloadRuntimeError::RuntimeUnavailable(payload.build.block.id()),
                payload,
            ))
        }
    } else if world.blocks.class(&payload.build.block) == crate::world::BlockClass::PowerBlock
        || world.resolve_block(&payload.build.block).legacy.is_some()
    {
        // PowerBlock and all four legacy classes inherit Building.updatePayload
        // and the empty Building.updateTile without a local state.
        use crate::world::consumers::{ConsumerContext, ConsumptionState};
        payload.build.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&payload.build);
        consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
        payload.build.update_consumption(
            world.resolve_block(&payload.build.block),
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        Ok(payload)
    } else if world
        .processors
        .definitions
        .get(&payload.build.block.object_id())
        .is_some_and(|definition| {
            matches!(
                &*definition.borrow(),
                crate::world::blocks::logic::runtime::LogicDefinition::Memory(_)
                    | crate::world::blocks::logic::runtime::LogicDefinition::Message(_)
                    | crate::world::blocks::logic::runtime::LogicDefinition::Display(_)
                    | crate::world::blocks::logic::runtime::LogicDefinition::Canvas(_)
                    | crate::world::blocks::logic::runtime::LogicDefinition::Light(_)
            )
        })
    {
        // These classes inherit updatePayload. Light additionally
        // advances its source smoothTime in updateTile.
        use crate::world::consumers::{ConsumerContext, ConsumptionState};
        payload.build.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&payload.build);
        consumption.cheating = frame.state.rules.borrow().teams.get(payload.build.team).cheat;
        payload.build.update_consumption(
            world.resolve_block(&payload.build.block),
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        if payload.build.enabled || !world.resolve_block(&payload.build.block).no_update_disabled {
            if world
                .processors
                .definitions
                .get(&payload.build.block.object_id())
                .is_some_and(|definition| {
                    matches!(
                        &*definition.borrow(),
                        crate::world::blocks::logic::runtime::LogicDefinition::Light(_)
                    )
                })
            {
                let crate::world::blocks::logic::runtime::LogicState::Light(state) =
                    payload.logic.as_mut().unwrap().as_mut()
                else {
                    unreachable!("Light payload retains its original LightBuild")
                };
                state.update(&payload.build, delta);
            }
        }
        Ok(payload)
    } else {
        Err((
            PayloadRuntimeError::RuntimeUnavailable(payload.build.block.id()),
            payload,
        ))
    }
}
