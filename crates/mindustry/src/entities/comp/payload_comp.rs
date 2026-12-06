// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use super::unit_comp::{Unit, UnitEvent};
use crate::ai::types::ControllerState;
use crate::core::runtime_context::{RuntimeServices, UnitFrameContext};
use crate::world::blocks::payloads::{BuildPayload, runtime::PayloadRuntimeError};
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
    should_consume: Option<bool>,
    requested: Option<f32>,
}
struct CarriedPowerWorld<'a> {
    world: &'a World,
    rules: &'a Rules,
    payloads: &'a mut [Payload],
    values: BTreeMap<u64, CarriedPowerValues>,
}
impl PowerWorld for CarriedPowerWorld<'_> {
    fn building(&self, reference: &BuildingRef) -> &crate::world::Building {
        self.payloads
            .iter()
            .find_map(|payload| match payload {
                Payload::Build(payload) if payload.build.reference == *reference => {
                    Some(&payload.build)
                }
                _ => None,
            })
            .unwrap()
    }
    fn building_mut(&mut self, reference: &BuildingRef) -> &mut crate::world::Building {
        self.payloads
            .iter_mut()
            .find_map(|payload| match payload {
                Payload::Build(payload) if payload.build.reference == *reference => {
                    Some(&mut payload.build)
                }
                _ => None,
            })
            .unwrap()
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &crate::world::Block {
        self.world.resolve_block(reference)
    }
    fn power_production(&self, reference: &BuildingRef) -> f32 {
        self.values[&reference.object_id()].produced.unwrap()
    }
    fn requested_power(&self, reference: &BuildingRef) -> f32 {
        let values = &self.values[&reference.object_id()];
        if let Some(requested) = values.requested {
            return requested;
        }
        let building = self.building(reference);
        let payload = self.payloads.iter().find_map(|payload| match payload {
            Payload::Build(payload) if payload.build.reference == *reference => Some(payload),
            _ => None,
        }).unwrap();
        if let Some(crate::world::blocks::defense::runtime::DefenseState::RepairTurret(state)) = payload.defense.as_deref().and_then(|state| state.defense.as_ref()) {
            return self.block(&building.block).cons_power.as_ref().unwrap().requested_power_with_inputs(
                building, values.should_consume.unwrap(),
                &crate::world::consumers::consume_power_condition::PowerConditionInputs::Condition(&|| state.target.is_some()),
            );
        }
        self.block(&building.block)
            .cons_power
            .as_ref()
            .unwrap()
            .requested_power(building, values.should_consume.unwrap())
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
        let block = self.resolve_block(&building.block);
        if let Some(definition) = self.processors.definitions.get(&building.block.object_id()) {
            use crate::world::blocks::logic::runtime::LogicDefinition;
            return Ok(block.allowed_in_payloads
                && matches!(
                    &*definition.borrow(),
                    LogicDefinition::Display(_)
                        | LogicDefinition::Canvas(_)
                        | LogicDefinition::TileableDisplay(_)
                        | LogicDefinition::Light(_)
                ));
        }
        match block.subclass.as_deref() {
            Some("LogicBlock" | "MemoryBlock" | "MessageBlock" | "TargetDummy" | "Radar") => {
                Ok(false)
            }
            Some("SwitchBlock") => Ok(!block.privileged),
            _ => Ok(self.can_pickup_logistics(building.tile)),
        }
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
        &mut self,
        world: &World,
        units: &UnitWorld,
        game: &GameState,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        if let Some(graph) = &mut self.payload_power {
            graph.clear();
        }
        let rules = &game.rules;
        let mut values = BTreeMap::new();
        let mut references = Vec::new();
        for payload in &mut self.payloads {
            let Payload::Build(payload) = payload else {
                continue;
            };
            if payload.build.power.is_none() {
                continue;
            }
            payload.initialize_transfer_state(world);
            let block = world.resolve_block(&payload.build.block);
            let should_consume = if block.cons_power.is_some() {
                Some(payload.power_should_consume(world, units, game)?)
            } else {
                None
            };
            let producer = block.outputs_power
                && !(block.consumes_power
                    && block
                        .cons_power
                        .as_ref()
                        .is_some_and(|power| power.power().buffered));
            let produced = if producer {
                Some(
                    payload
                        .logistics
                        .as_ref()
                        .and_then(|state| {
                            world
                                .logistics
                                .definitions
                                .get(&payload.build.block.object_id())
                                .and_then(|config| state.generated_power(&config.borrow(), &payload.build))
                        })
                        .or_else(|| {
                            payload.payloads.as_ref().and_then(|state| {
                                world
                                    .payloads
                                    .payload_power_production(&payload.build, state)
                            })
                        })
                        .ok_or(PayloadRuntimeError::RuntimeUnavailable(payload.build.block.id()))?,
                )
            } else {
                None
            };
            let requested = payload.payloads.as_ref().and_then(|state| {
                world
                    .payloads
                    .payload_requested_power(&payload.build, state, &world.blocks)
            });
            references.push(payload.build.object_ref());
            values.insert(
                payload.build.reference.object_id(),
                CarriedPowerValues {
                    produced,
                    should_consume,
                    requested,
                },
            );
        }
        if !values.is_empty() && self.payload_power.is_none() {
            self.payload_power = Some(PowerGraph::without_updater());
        }
        if let Some(graph) = &mut self.payload_power {
            let mut adapter = CarriedPowerWorld {
                world,
                rules,
                payloads: &mut self.payloads,
                values,
            };
            for reference in references {
                // Java assigns power.graph = null before every add. init marks
                // that same lack of an attached graph in the Rust power module.
                adapter.building_mut(&reference).power.as_mut().unwrap().init = false;
                graph.add(&mut adapter, &reference);
            }
            graph.update(&mut adapter, delta);
        }
        Ok(())
    }
    pub fn update_carried_payloads(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> Result<Vec<Payload>, PayloadRuntimeError> {
        self.update_payload_power(world, units, frame.state, delta)?;
        let mut index = 0;
        while index < self.payloads.len() {
            self.payloads[index].set(self.x, self.y, self.rotation);
            if let Some(reference) = crate::world::blocks::payloads::reference_update::needs_reference_update(
                &self.payloads[index], world,
            ) {
                let block = self.payloads[index].content_id();
                crate::world::blocks::payloads::reference_update::update_power_payload_ref(
                    world,
                    combat,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    frame,
                    &reference,
                    delta,
                    true,
                    Some(self),
                ).map_err(|error| PayloadRuntimeError::Event { block, error: error.to_string() })?;
            } else {
                let payload = self.payloads.remove(index);
                let holder = self.id;
                match payload.update(world, units, combat, frame, Some(self), Some(holder), None, delta) {
                    Ok(payload) => self.payloads.insert(index, payload),
                    Err((error, payload)) => {
                        self.payloads.insert(index, payload);
                        return Err(error);
                    }
                }
            }
            index += 1;
        }
        let mut retired = Vec::new();
        for payload in std::mem::take(&mut self.payloads) {
            if payload.is_dead() {
                retired.push(payload);
            } else {
                self.payloads.push(payload);
            }
        }
        Ok(retired)
    }
    pub fn can_pickup_unit_payload(
        &self,
        definition: &UnitType,
        target: &Unit,
        target_definition: &UnitType,
        world: &World,
    ) -> bool {
        definition.pickup_units
            && self.payload_used(&world.blocks) + target.hit_size * target.hit_size
                <= definition.payload_capacity + 0.001
            && target.team == self.team
            && target.is_ai()
            && target_definition.allowed_in_payloads
    }
    pub fn can_pickup_payload(
        &self,
        definition: &UnitType,
        payload: &Payload,
        world: &World,
    ) -> bool {
        self.payload_used(&world.blocks) + payload.size(&world.blocks).powi(2)
            <= definition.payload_capacity + 0.001
            && (definition.pickup_units || !matches!(payload, Payload::Unit(_)))
    }
    pub fn add_payload(&mut self, payload: Payload) {
        self.payloads.push(payload);
    }
}

impl UnitWorld {
    /// Teams.destroyPayload retains the taken UnitPayload object even when dump
    /// fails, then invokes killed on that same Unit in its current owning slot.
    pub fn destroy_building_unit_payload(
        &mut self,
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        building: &crate::world::building_ref::BuildingRef,
    ) -> std::io::Result<()> {
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
        let payload = with_building_ref(
            world,
            self,
            building,
            |target, world, _units| match target {
                BuildingRefTarget::Live(id) => {
                    if !matches!(world.building_payload(id)?, Some(Payload::Unit(_))) {
                        return Ok(None);
                    }
                    world.take_payload(id)
                }
                BuildingRefTarget::Payload(payload) => {
                    if !matches!(payload.payload(world)?, Some(Payload::Unit(_))) {
                        return Ok(None);
                    }
                    payload.take_payload(world)
                }
            },
        )
        .map_err(std::io::Error::other)?;
        let Some(Payload::Unit(payload)) = payload else {
            return Ok(());
        };
        let reference = payload.unit.unit_ref();
        match self.dump_unit_payload(world, frame, payload)? {
            Ok(()) => self.with_unit_ref_mut_access(world, &reference, |unit, world, units| {
                let definition = units.resolve_unit_type(unit.type_ref());
                unit.killed_frame(definition, &mut world.rng, frame.services);
            }),
            Err(mut payload) => {
                let definition = self.resolve_unit_type(payload.unit.type_ref());
                payload.unit.killed_frame(definition, &mut world.rng, frame.services);
                self.retire_payload(world, Payload::Unit(payload));
            }
        }
        Ok(())
    }
    pub fn remove_carried_payloads(&mut self, world: &mut World, unit: &mut Unit) {
        for mut payload in std::mem::take(&mut unit.payloads) {
            payload.remove(world);
            self.retire_payload(world, payload);
        }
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
        let mut payload = UnitPayload::new(unit);
        payload.controller_state = Some(controller);
        world
            .handle_unit_payload(building, Payload::Unit(payload), source_position, frame)
            .unwrap();
        Ok(posted)
    }
    pub fn pickup_build_payload(
        &mut self,
        world: &mut World,
        carrier: &mut Unit,
        building: EntityId,
        whole_building: bool,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> Result<(), PayloadRuntimeError> {
        let reference = world.buildings[&building].object_ref();
        let payload = if whole_building {
            let block = world.buildings[&building].block.clone();
            let mut access = crate::entities::UnitCombatAccess::new(self);
            Payload::Build(BuildPayload::capture(world, building, combat, &mut access, frame, Some(carrier))
                .map_err(|error| PayloadRuntimeError::Event { block: block.id(), error: error.to_string() })?)
        } else {
            let Some(payload) = world.take_payload(building)? else {
                return Ok(());
            };
            let pitch = world.rng.random(0.9, 1.1);
            frame.services.sound_at(
                &mut world.rng, "payloadPickup", carrier.x, carrier.y, pitch, 1.0,
            );
            payload
        };
        carrier.payloads.push(payload);
        let build = world.resolve_building_ref_with_detached(self, &reference, &[], &[carrier], &[]);
        let block = build.block.id();
        frame.emit_plain_effect(&world.timers, "unitPickup", build.x, build.y, 0.0, Color::WHITE);
        if whole_building {
            frame.services.sound_at(
                &mut world.rng, "payloadPickup", carrier.x, carrier.y, 1.0, 1.0,
            );
            self.events
                .push(UnitEvent::Payload(PayloadEvent::PickedBuilding {
                    carrier: carrier.id,
                    building,
                }));
            frame.fire_event(
                world,
                self,
                &mut crate::game::event_type::PickupEvent::new(
                    carrier.unit_ref(), None, Some(reference),
                ),
                Some(carrier),
                None,
            ).map_err(|error| PayloadRuntimeError::Event {
                block,
                error: error.to_string(),
            })?;
        }
        Ok(())
    }
    pub fn drop_last_carried_payload(
        &mut self,
        world: &mut World,
        combat: &mut crate::entities::CombatWorld,
        carrier: &mut Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<bool> {
        let Some(payload) = carrier.payloads.last() else {
            return Ok(false);
        };
        if frame.services.net.client() {
            if let Payload::Unit(payload) = payload {
                frame
                    .services
                    .net_client
                    .as_deref_mut()
                    .unwrap()
                    .clear_removed_entity(payload.unit.id);
            }
        }
        let receiver = world
            .build_world(carrier.x, carrier.y)
            .filter(|building| building.team == carrier.team)
            .map(|building| building.object_ref());
        if let Some(receiver) = receiver {
            let index = carrier.payloads.len() - 1;
            if world
                .accept_carrier_payload_ref(&receiver, &receiver, carrier, index, self, frame)
                .map_err(std::io::Error::other)?
            {
                let payload = &carrier.payloads[index];
                let size = payload.size(&world.blocks);
                let building =
                    world.resolve_building_ref_with_detached(self, &receiver, &[], &[carrier], &[]);
                frame.emit_plain_effect(
                    &world.timers, "unitDrop", building.x, building.y, 0.0, Color::WHITE,
                );
                let payload = carrier.payloads.pop().unwrap();
                world
                    .handle_payload_ref(&receiver, &receiver, payload, self, Some(carrier))
                    .map_err(std::io::Error::other)?;
                let delta = self.last_delta;
                crate::world::blocks::payloads::runtime::PayloadRuntime::after_handle_payload_ref(
                    world,
                    self,
                    combat,
                    frame,
                    &receiver,
                    delta,
                    Some(carrier),
                )
                .map_err(std::io::Error::other)?;
                self.payload_drop_sound(world, carrier, size, frame);
                return Ok(true);
            }
        }
        let payload = carrier.payloads.pop().unwrap();
        match payload {
            Payload::Unit(payload) => {
                match self.drop_carried_unit_payload(world, carrier, payload, frame)? {
                    Ok(()) => Ok(true),
                    Err(payload) => {
                        carrier.payloads.push(Payload::Unit(payload));
                        Ok(false)
                    }
                }
            }
            Payload::Build(payload) => {
                let visibility = crate::core::logic::frame_build_visibility(world, frame);
                let environment =
                    crate::core::logic::frame_build_environment(world, frame, &visibility);
                let block = world.resolve_block(&payload.build.block);
                let x = World::to_tile(carrier.x - block.offset);
                let y = World::to_tile(carrier.y - block.offset);
                if world.tile(x, y).is_none()
                    || !Build::valid_place(
                        &environment.context(world, self),
                        &payload.build.block,
                        payload.build.team,
                        x,
                        y,
                        payload.build.rotation,
                        false,
                        true,
                    )
                {
                    carrier.payloads.push(Payload::Build(payload));
                    return Ok(false);
                }
                let reference = payload.build.object_ref();
                let rotation = payload.build.rotation;
                let id = payload
                    .place(
                        world,
                        x,
                        y,
                        rotation,
                        combat,
                        &mut crate::entities::UnitCombatAccess::new(self),
                        frame,
                    )
                    .map_err(std::io::Error::other)?;
                self.events
                    .push(UnitEvent::Payload(PayloadEvent::DroppedBuilding {
                        carrier: carrier.id,
                        building: id,
                    }));
                frame.fire_event(
                    world,
                    self,
                    &mut crate::game::event_type::PayloadDropEvent {
                        carrier: carrier.unit_ref(),
                        unit: None,
                        build: Some(reference.clone()),
                    },
                    Some(carrier),
                    None,
                )?;
                let name = match &carrier.controller {
                    crate::entities::units::unit_controller::UnitControllerKind::Player(player) => {
                        Some(frame.players.resolve_handle(player).colored_name())
                    }
                    crate::entities::units::unit_controller::UnitControllerKind::Logic(Some(controller)) => {
                        world.resolve_building_ref_with_detached(
                            self, controller, &[], &[&*carrier], &[],
                        ).last_accessed.clone()
                    }
                    _ => None,
                };
                if let Some(name) = name {
                    world.resolve_building_ref_mut_with_detached(
                        self, &reference, None, Some(&mut *carrier), None,
                    ).last_accessed = Some(name);
                }
                let building = world.resolve_building_ref_with_detached(
                    self,
                    &reference,
                    &[],
                    &[carrier],
                    &[],
                );
                frame.emit_plain_effect(
                    &world.timers, "unitDrop", building.x, building.y, 0.0, Color::WHITE,
                );
                let on = world.tiles.getn(x, y);
                let block = world.resolve_block(&on.block);
                frame.emit_plain_effect(
                    &world.timers, &block.place_effect, on.drawx(block), on.drawy(block),
                    block.size as f32, Color::WHITE,
                );
                let on = world.tiles.getn(x, y);
                let block = world.resolve_block(&on.block);
                let building = world.resolve_building_ref_with_detached(
                    self, &reference, &[], &[carrier], &[],
                );
                let sound = block.place_sound.clone();
                let (x, y) = (building.x, building.y);
                frame.services.sound_at(&mut world.rng, &sound, x, y, 1.0, 1.0);
                Ok(true)
            }
        }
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
        let mut payload = UnitPayload::new(unit);
        payload.controller_state = Some(controller);
        let mut payload = Payload::Unit(payload);
        match world.accept_payload_ref(&building, &building, &mut payload, self, frame) {
            Ok(true) => {}
            Ok(false) => {
                self.retire_payload(world, payload);
                return Ok(());
            }
            Err(error) => {
                self.retire_payload(world, payload);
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
        carrier.can_pickup_unit_payload(definition, target, self.resolve_unit_type(target.type_ref()), world)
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
        let mut payload = UnitPayload::new(unit);
        payload.controller_state = controller;
        carrier.payloads.push(Payload::Unit(payload));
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
            &mut crate::game::event_type::PickupEvent::new(
                carrier.unit_ref(), Some(target.clone()), None,
            ),
            Some(carrier),
            None,
        )
    }
    /// The source PayloadComp.dropUnit operation. Failure returns the same owned
    /// payload so its caller leaves the last carried payload untouched.
    pub fn drop_carried_unit_payload(
        &mut self,
        world: &mut World,
        carrier: &mut Unit,
        mut payload: UnitPayload,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<Result<(), UnitPayload>> {
        let definition = self.resolve_unit_type(payload.unit.type_ref());
        let length = world.rng.random_max(2.0);
        let mut offset = Vec2::ZERO;
        offset.rnd(&mut world.rng, length);
        if !payload.unit.can_pass(
            World::to_tile(carrier.x + offset.x),
            World::to_tile(carrier.y + offset.y),
            &definition,
            world,
        ) || self.count_units_in_square(
            world,
            carrier.x,
            carrier.y,
            payload.unit.physic_size(),
            &[carrier, &payload.unit],
            |unit| unit.is_grounded() && unit.hit_size > 14.0,
        ) > 1
        {
            return Ok(Err(payload));
        }
        frame.emit_plain_effect(
            &world.timers, "unitDrop", carrier.x, carrier.y, 0.0, Color::WHITE,
        );
        if frame.services.net.client() {
            self.retire_payload(world, Payload::Unit(payload));
            return Ok(Ok(()));
        }
        payload.unit.x = carrier.x + offset.x;
        payload.unit.y = carrier.y + offset.y;
        payload.unit.rotation = carrier.rotation;
        payload.unit.set_id(entity_group::next_id());
        if !payload.unit.added {
            self.update_count(payload.unit.team, payload.unit.type_id(), -1);
        }
        let reference = payload.unit.unit_ref();
        let mut controller = payload.controller_state.take();
        if let Some(controller) = &mut controller {
            controller.set_unit(payload.unit.id);
        }
        let id = self.add(
            *payload.unit,
            controller,
            &mut crate::entities::unit_creation::UnitCreateContext { world, frame },
        )?;
        self.with_unit_ref_mut_access(world, &reference, |unit, world, units| {
            let definition = units.resolve_unit_type(unit.type_ref());
            unit.unloaded(definition, &mut world.rng);
        });
        self.events
            .push(UnitEvent::Payload(PayloadEvent::DroppedUnit {
                carrier: carrier.id,
                unit: id,
            }));
        frame.fire_event(
            world,
            self,
            &mut crate::game::event_type::PayloadDropEvent {
                carrier: carrier.unit_ref(),
                unit: Some(reference.clone()),
                build: None,
            },
            Some(carrier),
            None,
        )?;
        let size = self.resolve_ref(world, &reference, Some(carrier)).hit_size;
        self.payload_drop_sound(world, carrier, size, frame);
        Ok(Ok(()))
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
        if (team == state.rules.wave_team && !state.rules.pvp)
            || (state.is_campaign() && team == state.rules.wave_team)
            || state.rules.disable_unit_cap
            || Team::get(team.into()).ignore_unit_cap
        {
            i32::MAX
        } else {
            (state.rules.unit_cap
                + if state.rules.unit_cap_variable {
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
                && !state.rules.is_unit_banned(type_ref))
    }
    /// The source dump checks, including the cap overlay, without consuming the
    /// wrapper. UnitBlock clients keep that wrapper until unitBlockSpawn arrives.
    pub fn check_unit_payload_dump(
        &self,
        world: &World,
        state: &GameState,
        payload: &mut UnitPayload,
    ) -> bool {
        let definition = self.resolve_unit_type(payload.unit.type_ref());
        if !self.can_create_payload_unit_ref(state, payload.unit.team, payload.unit.type_ref()) {
            let mut overlay = payload.overlay.borrow_mut();
            overlay.time = 1.0;
            overlay.region = None;
            return false;
        }
        let next = Vec2::new(
            crate::arc::math::Angles::trnsx(payload.unit.rotation, 1.0),
            crate::arc::math::Angles::trnsy(payload.unit.rotation, 1.0),
        );
        if !payload.unit.can_pass(
            World::to_tile(payload.unit.x + next.x),
            World::to_tile(payload.unit.y + next.y),
            &definition,
            world,
        ) {
            return false;
        }
        if !definition.flying
            && self.count_units_in_square(
                world,
                payload.unit.x,
                payload.unit.y,
                payload.unit.physic_size() * 1.05,
                &[&payload.unit],
                |unit| {
                    unit.is_grounded()
                        && self.resolve_unit_type(unit.type_ref()).allow_leg_step == definition.allow_leg_step
                },
            ) > 0
        {
            return false;
        }
        true
    }
    /// The distinct UnitPayload.dump path used by payload blocks. Unlike carrier
    /// dropping this checks the unit cap and retains the unit's current ID.
    pub fn dump_unit_payload(
        &mut self,
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        mut payload: UnitPayload,
    ) -> std::io::Result<Result<(), UnitPayload>> {
        if !self.check_unit_payload_dump(world, frame.state, &mut payload) {
            return Ok(Err(payload));
        }
        if frame.services.net.client() {
            self.retire_payload(world, Payload::Unit(payload));
            return Ok(Ok(()));
        }
        payload
            .unit
            .vel
            .add_xy(world.rng.range(0.5), world.rng.range(0.5));
        let mut controller = payload.controller_state.take();
        if let Some(controller) = &mut controller {
            controller.set_unit(payload.unit.id);
        }
        let reference = payload.unit.unit_ref();
        self.add(
            *payload.unit,
            controller,
            &mut crate::entities::unit_creation::UnitCreateContext { world, frame },
        )?;
        self.with_unit_ref_mut_access(world, &reference, |unit, world, units| {
            let definition = units.resolve_unit_type(unit.type_ref());
            unit.unloaded(definition, &mut world.rng);
        });
        frame.fire_event(
            world,
            self,
            &mut crate::game::event_type::UnitUnloadEvent {
                unit: reference.clone(),
            },
            None,
            None,
        )?;
        crate::net::call::unit_spawn_parts(
            frame.services.net,
            world,
            self,
            frame.state.rules.fog,
            &reference,
            frame.services.registry,
        )?;
        Ok(Ok(()))
    }
}
