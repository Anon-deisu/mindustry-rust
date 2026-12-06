// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use super::unit_comp::{Unit, UnitEvent};
use crate::ai::types::ControllerState;
use crate::core::runtime_context::{RuntimeServices, UnitFrameContext};
use crate::world::blocks::payloads::{BuildPayload, BuildingOwnedState, PayloadRef, runtime::PayloadRuntimeError};
use crate::world::blocks::power::{PowerGraph, PowerWorld};
use crate::world::BuildingRef;
use crate::world::build::Build;
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Rect, Vec2},
    },
    core::World,
    entities::{entity_group, unit_world::UnitWorld},
    game::{GameState, Rules, Team},
    type_::UnitType,
    world::blocks::payloads::{Payload, UnitPayload},
};
use std::collections::BTreeMap;

struct CarriedPowerValues {
    produced: Option<f32>,
    requested: Option<f32>,
}
struct CarriedPowerWorld<'a> {
    world: &'a mut World,
    units: &'a mut UnitWorld,
    rules: &'a Rules,
    values: BTreeMap<u64, CarriedPowerValues>,
}
impl PowerWorld for CarriedPowerWorld<'_> {
    fn building(&self, reference: &BuildingRef) -> &crate::world::Building {
        self.world.resolve_building_ref(self.units, reference, None)
    }
    fn building_mut(&mut self, reference: &BuildingRef) -> &mut crate::world::Building {
        self.world.resolve_building_ref_mut(self.units, reference, None)
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &crate::world::Block {
        self.world.resolve_block(reference)
    }
    fn power_production(&self, reference: &BuildingRef) -> f32 {
        self.values[&reference.object_id()].produced.unwrap()
    }
    fn requested_power(&self, reference: &BuildingRef) -> f32 {
        self.values[&reference.object_id()].requested.unwrap()
    }
    fn cheating(&self, reference: &BuildingRef) -> bool {
        self.rules.teams.get(self.building(reference).team).cheat
    }
    fn power_connections(&self, _reference: &BuildingRef) -> Vec<BuildingRef> {
        unreachable!("PayloadComp populates its isolated graph with add, never a tile flood fill")
    }
}

impl World {
    pub fn building_can_pickup(&self, id: EntityId) -> Result<bool, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        self.building_can_pickup_fields(building, self.logistics.states.get_ref(&building.object_ref()))
    }
    pub fn building_can_pickup_ref(
        &self, units: &UnitWorld, reference: &BuildingRef, detached: Option<&Unit>,
    ) -> Result<bool, PayloadRuntimeError> {
        let building = self.resolve_building_ref_with_detached(units, reference, &[], detached.as_slice(), &[]);
        let state = self.building_owned_state(reference).and_then(|owned| owned.logistics.as_deref())
            .or_else(|| self.logistics.states.get_ref(reference));
        self.building_can_pickup_fields(building, state)
    }
    fn building_can_pickup_fields(
        &self, building: &crate::world::Building,
        logistics: Option<&crate::world::blocks::distribution::runtime::LogisticsState>,
    ) -> Result<bool, PayloadRuntimeError> {
        let block = self.resolve_block(&building.block);
        if let Some(definition) = self.processors.definitions.get(&building.block.object_id()) {
            use crate::world::blocks::logic::runtime::LogicDefinition;
            return Ok(block.allowed_in_payloads && matches!(&*definition.borrow(),
                LogicDefinition::Display(_) | LogicDefinition::Canvas(_)
                    | LogicDefinition::TileableDisplay(_) | LogicDefinition::Light(_)));
        }
        Ok(match block.subclass.as_deref() {
            Some("LogicBlock" | "MemoryBlock" | "MessageBlock" | "TargetDummy" | "Radar") => false,
            Some("SwitchBlock") => !block.privileged,
            _ => match logistics {
                Some(crate::world::blocks::distribution::runtime::LogisticsState::Storage { linked_core }) => linked_core.is_none(),
                _ => block.allowed_in_payloads,
            },
        })
    }
}

#[derive(Clone, Debug)]
pub enum PayloadEvent {
    PickedUnit {
        carrier: EntityId,
        unit: EntityId,
    },
    PickedBuilding {
        carrier: EntityId,
        building: EntityId,
    },
    DroppedUnit {
        carrier: EntityId,
        unit: EntityId,
    },
    DroppedBuilding {
        carrier: EntityId,
        building: EntityId,
    },
    ClearRemovedEntity(EntityId),
    NotifyUnitSpawn(EntityId),
}

#[derive(Clone, Debug)]
pub struct PayloadUnitIdTask {
    pub unit: crate::entities::unit_ref::UnitRef,
}
pub enum UnitPayloadEnterError {
    BeforeRemoval {
        error: PayloadRuntimeError,
        unit: Unit,
        controller: Box<ControllerState>,
    },
    AfterRemoval(PayloadRuntimeError),
}

impl Unit {
    /// PowerGraph(false) resolves all carried powered buildings together before
    /// their updates. Graph membership retains each original building reference.
    pub fn update_payload_power(
        &mut self, world: &mut World, units: &mut UnitWorld,
        game: &GameState, delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        if let Some(graph) = &mut self.payload_power { graph.clear(); }
        let mut values = BTreeMap::new();
        let mut references = Vec::new();
        for payload in self.payloads.iter() {
            let Some(reference) = payload.building_ref() else { continue; };
            if world.resolve_building_ref(units, &reference, None).power.is_none() { continue; }
            let value = world.with_building_owned_state_mut(units, &reference, |state, world, units| {
                state.initialize_transfer_state(world);
                let block = world.resolve_block(&state.build.block);
                let should_consume = if block.cons_power.is_some() {
                    Some(state.power_should_consume(world, units, game)?)
                } else { None };
                let producer = block.outputs_power && !(block.consumes_power
                    && block.cons_power.as_ref().is_some_and(|power| power.power().buffered));
                let produced = if producer {
                    Some(state.logistics.as_ref().and_then(|logistics| {
                        world.logistics.definitions.get(&state.build.block.object_id()).and_then(|config| {
                            logistics.generated_power(&config.borrow(), &state.build)
                        })
                    }).or_else(|| state.payloads.as_ref().and_then(|payloads| {
                        world.payloads.payload_power_production(&state.build, payloads)
                    })).ok_or(PayloadRuntimeError::RuntimeUnavailable(state.build.block.id()))?)
                } else { None };
                let requested = if let Some(power) = &block.cons_power {
                    Some(if let Some(requested) = state.payloads.as_ref().and_then(|payloads| {
                        world.payloads.payload_requested_power(&state.build, payloads, world)
                    }) { requested } else if let Some(crate::world::blocks::defense::runtime::DefenseState::RepairTurret(turret)) =
                        state.defense.as_deref().and_then(|defense| defense.defense.as_ref()) {
                        power.requested_power_with_inputs(&state.build, should_consume.unwrap(),
                            &crate::world::consumers::consume_power_condition::PowerConditionInputs::Condition(&|| turret.target.is_some()))
                    } else { power.requested_power(&state.build, should_consume.unwrap()) })
                } else { None };
                Ok::<_, PayloadRuntimeError>(CarriedPowerValues { produced, requested })
            })?;
            values.insert(reference.object_id(), value);
            references.push(reference);
        }
        if !values.is_empty() && self.payload_power.is_none() {
            self.payload_power = Some(PowerGraph::without_updater());
        }
        if let Some(graph) = &mut self.payload_power {
            let rules = game.rules.borrow();
            let mut adapter = CarriedPowerWorld { world, units, rules: &rules, values };
            for reference in references {
                adapter.building_mut(&reference).power.as_mut().unwrap().init = false;
                graph.add(&mut adapter, &reference);
            }
            graph.update(&mut adapter, delta);
        }
        Ok(())
    }
    pub fn update_carried_payloads(
        &mut self, world: &mut World, units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>, delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        self.update_payload_power(world, units, frame.state, delta)?;
        for payload in self.payloads.iter() {
            payload.set(world, units, self.x, self.y, self.rotation, Some(self), None);
            let holder = self.unit_ref();
            payload.update(world, units, combat, frame, Some(self), Some(holder), None, delta)?;
        }
        let sequence = self.payloads.clone();
        let mut index = 0;
        while index < sequence.len() {
            if sequence.index(index).is_dead_with_detached(world, units, Some(self), None) {
                sequence.remove(index);
            } else { index += 1; }
        }
        Ok(())
    }
    pub fn can_pickup_unit_payload(
        &self, definition: &UnitType, target: &Unit, target_definition: &UnitType,
        world: &World, units: &UnitWorld,
    ) -> bool {
        definition.pickup_units
            && self.payload_used(world, units) + target.hit_size * target.hit_size
                <= definition.payload_capacity + 0.001
            && target.team == self.team && target.is_ai() && target_definition.allowed_in_payloads
    }
    pub fn can_pickup_payload(
        &self, payload: &PayloadRef, definition: &UnitType, world: &World, units: &UnitWorld,
    ) -> bool {
        self.payload_used(world, units) + payload.size_with_detached(world, units, Some(self), None).powi(2)
            <= definition.payload_capacity + 0.001
            && (definition.pickup_units || payload.unit_ref().is_none())
    }
    pub fn add_payload(&mut self, payload: PayloadRef) {
        self.payloads.push(payload);
    }
}

impl UnitWorld {
    /// Teams.destroyPayload retains the taken UnitPayload object even when dump
    /// fails, then invokes killed on that same Unit in its current owning slot.
    pub fn destroy_building_unit_payload(
        &mut self, world: &mut World, combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>, building: &BuildingRef,
    ) -> std::io::Result<()> {
        let payload = world.building_payload_ref(self, building, None).map_err(std::io::Error::other)?;
        if !payload.is_some_and(|payload| payload.unit_ref().is_some()) { return Ok(()); }
        let payload = world.take_payload_ref(self, building, None).map_err(std::io::Error::other)?;
        let Some(payload) = payload.filter(|payload| payload.unit_ref().is_some()) else { return Ok(()); };
        self.dump_unit_payload(world, combat, frame, &payload)?;
        let reference = payload.unit_ref().unwrap();
        self.with_unit_ref_mut_access(world, &reference, |unit, world, units| {
            let definition = units.resolve_unit_type(unit.type_ref());
            unit.killed_frame(definition, &mut world.rng, frame.services);
        });
        Ok(())
    }
    pub fn remove_carried_payloads(&mut self, world: &mut World, unit: &mut Unit) {
        for payload in unit.payloads.iter() {
            payload.remove(world, self, Some(unit), None, None).unwrap();
        }
        unit.payloads.clear();
    }
    /// Core.app.post captures an object, not its changing network identity.
    pub fn run_payload_unit_id_task(&mut self, world: &mut World, task: PayloadUnitIdTask) {
        let next = entity_group::next_id();
        let object_id = task.unit.object_id();
        let controller = self
            .controller_ref(world, &task.unit)
            .is_some_and(|controller| controller.bound_unit_object() == Some(object_id))
            .then(|| self.take_controller_ref(world, &task.unit).unwrap());
        if let Some(key) = self
            .units
            .iter()
            .find_map(|(&key, unit)| (unit.object_id == object_id).then_some(key))
        {
            let mut unit = self.units.remove(&key).unwrap();
            unit.set_id(next);
            // Entityc.id(int) changes the original object, not existing group
            // IntMap keys. Only this canonical owning slot follows its new ID.
            self.store_group_unit(unit);
            if let Some(mut controller) = controller {
                controller.set_unit(next);
                self.put_controller_ref(world, &task.unit, controller);
            }
            return;
        }
        self.resolve_ref_mut(world, &task.unit, None).set_id(next);
        if let Some(mut controller) = controller {
            controller.set_unit(next);
            self.put_controller_ref(world, &task.unit, controller);
        }
    }
    /// The AI control-select branch of BuildingComp.handleUnitPayload. Player
    /// callers clear their canonical Player controller before entering here.
    /// The returned server task must be posted to the application queue.
    pub fn control_select_unit_payload(
        &mut self,
        world: &mut World,
        combat: &mut crate::entities::CombatWorld,
        mut unit: Unit,
        building: EntityId,
        mut controller: Box<ControllerState>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> Result<Option<PayloadUnitIdTask>, (PayloadRuntimeError, Unit, Box<ControllerState>)> {
        let block = world.buildings[&building].block.clone();
        if unit.dead || unit.team != world.buildings[&building].team {
            return Err((
                PayloadRuntimeError::InvalidPayloadKind(block.id()),
                unit,
                controller,
            ));
        }
        if !self.network_client {
            match world.can_enter_unit_payload(
                building,
                &unit,
                self.resolve_unit_type(unit.type_ref()),
                self,
                frame.state,
            ) {
                Ok(true) => {}
                Ok(false) => {
                    return Err((
                        PayloadRuntimeError::InvalidPayloadKind(block.id()),
                        unit,
                        controller,
                    ));
                }
                Err(error) => return Err((error, unit, controller)),
            }
        } else if !world.payloads.definitions.contains_key(&block.object_id()) {
            return Err((
                PayloadRuntimeError::RuntimeUnavailable(block.id()),
                unit,
                controller,
            ));
        }
        let source_position = (unit.x, unit.y);
        frame.emit_plain_effect(&world.timers, "spawn", unit.x, unit.y, 0.0, Color::WHITE);
        if unit.added {
            self.unit_group.remove(&unit.unit_ref());
            self.sync_entities
                .remove(&crate::entities::sync_group::SyncEntity::Unit(
                    unit.unit_ref(),
                ));
            self.draw_entities
                .remove(&crate::entities::draw_group::DrawEntity::Unit(unit.unit_ref()));
            unit.added = false;
            self.remove_carried_payloads(world, &mut unit);
            if frame.services.net.client() {
                frame.services.net_client.as_deref_mut().unwrap().add_removed_entity(unit.id);
            }
            self.update_count(unit.team, unit.type_id(), -1);
            self.events.push(UnitEvent::Removed(unit.id));
            controller.removed();
            unit.remove_weapons(combat, &mut self.weapon_events);
        }
        let posted = if self.network_client {
            unit.set_id(entity_group::next_id());
            controller.set_unit(unit.id);
            None
        } else {
            Some(PayloadUnitIdTask {
                unit: unit.unit_ref(),
            })
        };
        let reference = unit.unit_ref();
        self.retired_units.insert(reference.object_id(), unit);
        self.retired_controllers.insert(reference.object_id(), controller);
        let payload = PayloadRef::new(Payload::Unit(UnitPayload::new(reference)));
        world.handle_unit_payload(building, payload, source_position, self, frame).unwrap();
        Ok(posted)
    }
    pub fn pickup_build_payload(
        &mut self, world: &mut World, carrier: &mut Unit, building: EntityId,
        whole_building: bool, combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> Result<(), PayloadRuntimeError> {
        let reference = world.buildings[&building].object_ref();
        self.pickup_build_payload_ref(world, carrier, &reference, whole_building, combat, frame)
    }
    pub fn pickup_build_payload_ref(
        &mut self, world: &mut World, carrier: &mut Unit, reference: &BuildingRef,
        whole_building: bool, combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> Result<(), PayloadRuntimeError> {
        let payload = if whole_building {
            let building = world.resolve_building_ref_with_detached(self, reference, &[], &[carrier], &[]);
            let block = building.block.id();
            BuildingOwnedState::capture_ref(
                world, reference, combat, &mut crate::entities::UnitCombatAccess::new(self), frame, Some(carrier),
            ).map_err(|error| PayloadRuntimeError::Event { block, error: error.to_string() })?;
            PayloadRef::new(Payload::Build(BuildPayload::new(reference.clone())))
        } else {
            let Some(payload) = world.take_payload_ref(self, reference, Some(carrier))? else { return Ok(()); };
            let pitch = world.rng.random(0.9, 1.1);
            frame.services.sound_at(&mut world.rng, "payloadPickup", carrier.x, carrier.y, pitch, 1.0);
            payload
        };
        carrier.payloads.push(payload);
        let build = world.resolve_building_ref_with_detached(self, reference, &[], &[carrier], &[]);
        let (block, building) = (build.block.id(), build.id);
        frame.emit_plain_effect(&world.timers, "unitPickup", build.x, build.y, 0.0, Color::WHITE);
        if whole_building {
            frame.services.sound_at(&mut world.rng, "payloadPickup", carrier.x, carrier.y, 1.0, 1.0);
            self.events.push(UnitEvent::Payload(PayloadEvent::PickedBuilding { carrier: carrier.id, building }));
            frame.fire_event(world, self, combat, &mut crate::game::event_type::PickupEvent::new(
                carrier.unit_ref(), None, Some(reference.clone()),
            ), Some(carrier), None).map_err(|error| PayloadRuntimeError::Event { block, error: error.to_string() })?;
        }
        Ok(())
    }
    pub fn drop_last_carried_payload(
        &mut self, world: &mut World, combat: &mut crate::entities::CombatWorld,
        carrier: &mut Unit, frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<bool> {
        let Some(payload) = carrier.payloads.last() else { return Ok(false); };
        if frame.services.net.client() {
            if let Some(reference) = payload.unit_ref() {
                let id = self.resolve_ref(world, &reference, Some(carrier)).id;
                frame.services.net_client.as_deref_mut().unwrap().clear_removed_entity(id);
            }
        }
        let receiver = world.build_world(carrier.x, carrier.y)
            .filter(|building| building.team == carrier.team).map(|building| building.object_ref());
        if let Some(receiver) = receiver {
            let index = carrier.payloads.len() - 1;
            if world.accept_carrier_payload_ref(&receiver, &receiver, carrier, index, self, combat, frame)
                .map_err(std::io::Error::other)? {
                let building = world.resolve_building_ref_with_detached(self, &receiver, &[], &[carrier], &[]);
                frame.emit_plain_effect(&world.timers, "unitDrop", building.x, building.y, 0.0, Color::WHITE);
                world.handle_payload_ref(&receiver, &receiver, payload.clone(), self, Some(carrier))
                    .map_err(std::io::Error::other)?;
                let delta = self.last_delta;
                crate::world::blocks::payloads::runtime::PayloadRuntime::after_handle_payload_ref(
                    world, self, combat, frame, &receiver, delta, Some(carrier),
                ).map_err(std::io::Error::other)?;
                let size = payload.size_with_detached(world, self, Some(carrier), None);
                self.payload_drop_sound(world, carrier, size, frame);
                carrier.payloads.pop();
                return Ok(true);
            }
        }
        if payload.unit_ref().is_some() {
            if !self.drop_carried_unit_payload(world, combat, carrier, &payload, frame)? { return Ok(false); }
            carrier.payloads.pop();
            return Ok(true);
        }
        let reference = payload.building_ref().unwrap();
        let visibility = crate::core::logic::frame_build_visibility(world, frame);
        let environment = crate::core::logic::frame_build_environment(world, frame, &visibility);
        let building = world.resolve_building_ref_with_detached(self, &reference, &[], &[carrier], &[]);
        let block = world.resolve_block(&building.block);
        let x = World::to_tile(carrier.x - block.offset);
        let y = World::to_tile(carrier.y - block.offset);
        if world.tile(x, y).is_none() || !Build::valid_place(
            &environment.context(world, self), &building.block, building.team, x, y, building.rotation, false, true,
        ) { return Ok(false); }
        let rotation = building.rotation;
        payload.place(world, x, y, rotation, combat, &mut crate::entities::UnitCombatAccess::new(self), frame, Some(carrier))?;
        let id = world.resolve_building_ref(self, &reference, None).id;
        self.events.push(UnitEvent::Payload(PayloadEvent::DroppedBuilding { carrier: carrier.id, building: id }));
        frame.fire_event(world, self, combat, &mut crate::game::event_type::PayloadDropEvent::new(carrier.unit_ref(), None, Some(reference.clone())), Some(carrier), None)?;
        let name = match &carrier.controller {
            crate::entities::units::unit_controller::UnitControllerKind::Player(player) =>
                Some(frame.players.resolve_handle(player).colored_name()),
            crate::entities::units::unit_controller::UnitControllerKind::Logic(Some(controller)) =>
                world.resolve_building_ref_with_detached(self, controller, &[], &[&*carrier], &[]).last_accessed.clone(),
            _ => None,
        };
        if let Some(name) = name {
            // BuildPayload.build is mutable; the source rereads it after the event.
            let current = payload.building_ref().unwrap();
            world.resolve_building_ref_mut_with_detached(self, &current, None, Some(carrier), None).last_accessed = Some(name);
        }
        let building = world.resolve_building_ref_with_detached(self, &reference, &[], &[carrier], &[]);
        frame.emit_plain_effect(&world.timers, "unitDrop", building.x, building.y, 0.0, Color::WHITE);
        let on = world.tiles.getn(x, y);
        let block = world.resolve_block(&on.block);
        frame.emit_plain_effect(&world.timers, &block.place_effect, on.drawx(block), on.drawy(block), block.size as f32, Color::WHITE);
        let on = world.tiles.getn(x, y);
        let block = world.resolve_block(&on.block);
        let building = world.resolve_building_ref_with_detached(self, &reference, &[], &[carrier], &[]);
        let sound = block.place_sound.clone();
        let (x, y) = (building.x, building.y);
        frame.services.sound_at(&mut world.rng, &sound, x, y, 1.0, 1.0);
        carrier.payloads.pop();
        Ok(true)
    }
    pub fn enter_unit_payload(
        &mut self,
        world: &mut World,
        combat: &mut crate::entities::CombatWorld,
        mut unit: Unit,
        building: crate::world::BuildingRef,
        mut controller: Box<ControllerState>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> Result<(), UnitPayloadEnterError> {
        let receiver =
            world.resolve_building_ref_with_detached(self, &building, &[], &[&unit], &[]);
        if unit.team != receiver.team {
            return Err(UnitPayloadEnterError::BeforeRemoval {
                error: PayloadRuntimeError::InvalidPayloadKind(receiver.block.id()),
                unit,
                controller,
            });
        }
        if unit.added {
            self.unit_group.remove(&unit.unit_ref());
            self.sync_entities
                .remove(&crate::entities::sync_group::SyncEntity::Unit(
                    unit.unit_ref(),
                ));
            self.draw_entities
                .remove(&crate::entities::draw_group::DrawEntity::Unit(unit.unit_ref()));
            unit.added = false;
            self.remove_carried_payloads(world, &mut unit);
            if frame.services.net.client() {
                frame.services.net_client.as_deref_mut().unwrap().add_removed_entity(unit.id);
            }
            self.update_count(unit.team, unit.type_id(), -1);
            self.events.push(UnitEvent::Removed(unit.id));
            controller.removed();
            unit.remove_weapons(combat, &mut self.weapon_events);
        }
        if let ControllerState::Command(command) = controller.as_mut() {
            if command.command == Some(crate::ai::unit_command::UnitCommand::ENTER_PAYLOAD) {
                command.clear_commands();
                command.command = Some(crate::ai::unit_command::UnitCommand::MOVE);
            }
        }
        if frame.services.net.client() {
            frame
                .services
                .net_client
                .as_deref_mut()
                .unwrap()
                .clear_removed_entity(unit.id);
        }
        let reference = unit.unit_ref();
        self.retired_units.insert(reference.object_id(), unit);
        self.retired_controllers.insert(reference.object_id(), controller);
        let payload = PayloadRef::new(Payload::Unit(UnitPayload::new(reference)));
        match world.accept_payload_ref(&building, &building, &payload, self, combat, frame) {
            Ok(true) => {}
            Ok(false) => {
                return Ok(());
            }
            Err(error) => {
                return Err(UnitPayloadEnterError::AfterRemoval(error));
            }
        }
        let building_data = world.resolve_building_ref(self, &building, None);
        frame.emit_plain_effect(
            &world.timers, "unitDrop", building_data.x, building_data.y, 0.0, Color::WHITE,
        );
        world
            .handle_payload_ref(&building, &building, payload, self, None)
            .map_err(UnitPayloadEnterError::AfterRemoval)?;
        let delta = self.last_delta;
        let handled =
            crate::world::blocks::payloads::runtime::PayloadRuntime::after_handle_payload_ref(
                world, self, combat, frame, &building, delta, None,
            );
        handled.map_err(UnitPayloadEnterError::AfterRemoval)?;
        Ok(())
    }
    pub fn can_pickup_unit_payload(
        &self,
        world: &World,
        carrier: &Unit,
        definition: &UnitType,
        target: &Unit,
    ) -> bool {
        carrier.can_pickup_unit_payload(definition, target, self.resolve_unit_type(target.type_ref()), world, self)
    }
    /// Moves the selected object, not the current object at its reusable ID.
    pub fn pickup_unit_payload_ref(
        &mut self,
        world: &mut World,
        combat: &mut crate::entities::CombatWorld,
        carrier: &mut Unit,
        target: &crate::entities::UnitRef,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let target_unit = self.resolve_ref(world, target, Some(carrier));
        let added = target_unit.added;
        if added {
            self.update_count(target_unit.team, target_unit.type_id(), 1);
        }
        let mut controller = self.take_controller_ref(world, target);
        let mut unit = self.remove_group_unit(world, target, frame.services);
        if added {
            // The generated remove guard covers component removal hooks only.
            if let Some(controller) = &mut controller {
                controller.removed();
            }
            unit.remove_weapons(combat, &mut self.weapon_events);
        }
        let id = unit.id;
        self.retired_units.insert(target.object_id(), unit);
        if let Some(controller) = controller {
            self.retired_controllers.insert(target.object_id(), controller);
        }
        carrier.payloads.push(PayloadRef::new(Payload::Unit(UnitPayload::new(target.clone()))));
        let unit = self.resolve_ref(world, target, Some(carrier));
        frame.emit_plain_effect(&world.timers, "unitPickup", unit.x, unit.y, 0.0, Color::WHITE);
        if frame.services.net.client() {
            frame
                .services
                .net_client
                .as_deref_mut()
                .unwrap()
                .clear_removed_entity(id);
            self.events
                .push(UnitEvent::Payload(PayloadEvent::ClearRemovedEntity(id)));
        }
        let pitch = world.rng.random(0.9, 1.1);
        frame.services.sound_at(
            &mut world.rng, "payloadPickup", carrier.x, carrier.y, pitch, 1.0,
        );
        self.events
            .push(UnitEvent::Payload(PayloadEvent::PickedUnit {
                carrier: carrier.id,
                unit: id,
            }));
        frame.fire_event(
            world,
            self,
            combat,
            &mut crate::game::event_type::PickupEvent::new(
                carrier.unit_ref(), Some(target.clone()), None,
            ),
            Some(carrier),
            None,
        )
    }
    /// PayloadComp.dropUnit retains its original Unit while callbacks may alter the wrapper.
    pub fn drop_carried_unit_payload(
        &mut self, world: &mut World, combat: &mut crate::entities::CombatWorld, carrier: &mut Unit,
        payload: &PayloadRef, frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<bool> {
        let original = payload.unit_ref().unwrap();
        let reference = &original;
        let length = world.rng.random_max(2.0);
        let mut offset = Vec2::ZERO;
        offset.rnd(&mut world.rng, length);
        let unit = self.resolve_ref(world, reference, Some(carrier));
        let definition = self.resolve_unit_type(unit.type_ref());
        if !unit.can_pass(World::to_tile(carrier.x + offset.x), World::to_tile(carrier.y + offset.y), definition, world)
            || self.count_units_in_square(world, carrier.x, carrier.y, unit.physic_size(), &[carrier],
                |unit| unit.is_grounded() && unit.hit_size > 14.0) > 1 { return Ok(false); }
        frame.emit_plain_effect(&world.timers, "unitDrop", carrier.x, carrier.y, 0.0, Color::WHITE);
        if frame.services.net.client() { return Ok(true); }
        let (x, y, rotation) = (carrier.x + offset.x, carrier.y + offset.y, carrier.rotation);
        let unit = self.resolve_ref_mut(world, reference, Some(carrier));
        unit.x = x; unit.y = y; unit.rotation = rotation;
        unit.set_id(entity_group::next_id());
        let (team, kind, added, id) = (unit.team, unit.type_id(), unit.added, unit.id);
        if !added { self.update_count(team, kind, -1); }
        if let Some(controller) = self.controller_ref_mut(world, reference, Some(carrier)) {
            controller.set_unit(id);
        }
        let id = self.add_ref(reference, &mut crate::entities::unit_creation::UnitCreateContext { world, frame }, Some(carrier))?;
        let type_ref = self.resolve_ref(world, reference, Some(carrier)).type_ref().clone();
        let definition = self.unit_types.resolve(&type_ref);
        let unit = crate::entities::unit_ref::resolve_parts_mut(
            &mut self.units, &mut self.block_units, &mut self.retired_units,
            &mut world.payloads.states, &mut world.retired_buildings, reference, Some(carrier),
        );
        unit.unloaded(definition, &mut world.rng);
        self.events.push(UnitEvent::Payload(PayloadEvent::DroppedUnit { carrier: carrier.id, unit: id }));
        frame.fire_event(world, self, combat, &mut crate::game::event_type::PayloadDropEvent::new(carrier.unit_ref(), Some(reference.clone()), None), Some(carrier), None)?;
        let size = payload.size_with_detached(world, self, Some(carrier), None);
        self.payload_drop_sound(world, carrier, size, frame);
        Ok(true)
    }
    pub fn payload_drop_sound(
        &mut self,
        world: &mut World,
        carrier: &Unit,
        size: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let sound = if size <= 12.0 {
            "payloadDrop1"
        } else if size <= 20.0 {
            "payloadDrop2"
        } else {
            "payloadDrop3"
        };
        let pitch = world.rng.random(0.9, 1.1);
        frame.services.sound_at(
            &mut world.rng, sound, carrier.x, carrier.y, pitch, 1.0,
        );
    }
    fn count_units_in_square(
        &self,
        world: &World,
        x: f32,
        y: f32,
        size: f32,
        detached: &[&Unit],
        predicate: impl Fn(&Unit) -> bool,
    ) -> usize {
        let area = Rect::new(x - size / 2.0, y - size / 2.0, size, size);
        self.units_in_rect_with_detached(world, None, area, detached)
            .iter()
            .filter(|reference| {
                predicate(self.resolve_ref_with_detached(world, reference, detached))
            })
            .count()
    }
    pub fn unit_payload_cap(&self, state: &GameState, team: TeamId) -> i32 {
        if (team == state.rules.borrow().wave_team && !state.rules.borrow().pvp)
            || (state.is_campaign() && team == state.rules.borrow().wave_team)
            || state.rules.borrow().disable_unit_cap
            || Team::get(team.into()).ignore_unit_cap
        {
            i32::MAX
        } else {
            (state.rules.borrow().unit_cap
                + if state.rules.borrow().unit_cap_variable {
                    state.teams.get(team).map_or(0, |data| data.unit_cap())
                } else {
                    0
                })
            .max(0)
        }
    }
    pub fn can_create_payload_unit(
        &self,
        state: &GameState,
        team: TeamId,
        type_id: ContentId,
    ) -> bool {
        let type_ref = self.unit_type_ref(type_id);
        self.can_create_payload_unit_ref(state, team, &type_ref)
    }
    pub fn can_create_payload_unit_ref(
        &self,
        state: &GameState,
        team: TeamId,
        type_ref: &crate::ctype::ContentRef,
    ) -> bool {
        let definition = self.resolve_unit_type(type_ref);
        let type_id = type_ref.id();
        !definition.use_unit_cap
            || (state
                .teams
                .get(team)
                .map_or(0, |data| data.count_type(type_id))
                < self.unit_payload_cap(state, team)
                && !state.rules.borrow().is_unit_banned(type_ref))
    }
    /// The distinct UnitPayload.dump path used by payload blocks. Unlike carrier
    /// dropping this checks the unit cap and retains the unit's current ID.
    pub fn dump_unit_payload(
        &mut self, world: &mut World, combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>, payload: &PayloadRef,
    ) -> std::io::Result<bool> {
        payload.dump_unit(world, combat, &mut crate::entities::UnitCombatAccess::new(self), frame, None)
    }
}
