// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use super::unit_comp::{Unit, UnitEvent};
use crate::ai::types::ControllerState;
use crate::world::blocks::payloads::{BuildPayload, runtime::PayloadRuntimeError};
use crate::world::blocks::power::{PowerGraph, PowerWorld};
use crate::world::build::{Build, BuildEnvironment};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::{
        graphics::Color,
        math::{Rect, Vec2},
    },
    core::World,
    entities::{entity_group, unit_world::UnitWorld, units::weapon_mount::WeaponEvent},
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
    values: BTreeMap<TilePosition, CarriedPowerValues>,
}
impl PowerWorld for CarriedPowerWorld<'_> {
    fn building(&self, index: TilePosition) -> &crate::world::Building {
        let Payload::Build(payload) = &self.payloads[index as usize] else {
            unreachable!("the isolated graph contains building payloads")
        };
        &payload.build
    }
    fn building_mut(&mut self, index: TilePosition) -> &mut crate::world::Building {
        let Payload::Build(payload) = &mut self.payloads[index as usize] else {
            unreachable!("the isolated graph contains building payloads")
        };
        &mut payload.build
    }
    fn block(&self, id: ContentId) -> &crate::world::Block {
        self.world.block(id)
    }
    fn power_production(&self, index: TilePosition) -> f32 {
        self.values[&index].produced.unwrap()
    }
    fn requested_power(&self, index: TilePosition) -> f32 {
        if let Some(requested) = self.values[&index].requested {
            return requested;
        }
        let building = self.building(index);
        self.block(building.block)
            .cons_power
            .as_ref()
            .unwrap()
            .requested_power(building, self.values[&index].should_consume.unwrap())
    }
    fn cheating(&self, index: TilePosition) -> bool {
        self.rules.teams.get(self.building(index).team).cheat
    }
    fn power_connections(&self, _index: TilePosition) -> Vec<TilePosition> {
        unreachable!("PayloadComp populates its isolated graph with add, never a tile flood fill")
    }
}

impl World {
    pub fn building_can_pickup(&self, id: EntityId) -> Result<bool, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        let block = self.block(building.block);
        if let Some(definition) = self.processors.definitions.get(&building.block) {
            use crate::world::blocks::logic::runtime::LogicDefinition;
            return Ok(matches!(definition, LogicDefinition::Display(_)));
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

#[derive(Clone, Copy, Debug)]
pub struct PayloadUnitIdTask {
    pub object_id: u64,
}

fn renumber_payload_unit(payload: &mut Payload, object_id: u64, id: EntityId) -> Option<EntityId> {
    match payload {
        Payload::Unit(payload) => {
            if payload.unit.object_id == object_id {
                let previous = payload.unit.id;
                payload.unit.id = id;
                if let Some(controller) = &mut payload.controller_state {
                    controller.set_unit(id);
                }
                return Some(previous);
            }
            payload
                .unit
                .payloads
                .iter_mut()
                .find_map(|payload| renumber_payload_unit(payload, object_id, id))
        }
        Payload::Build(payload) => payload
            .payloads
            .as_mut()
            .and_then(|state| state.payload_mut())
            .and_then(|payload| renumber_payload_unit(payload, object_id, id)),
    }
}

impl Unit {
    /// PowerGraph(false) resolves all carried powered buildings together before
    /// their updates. Local graph keys are payload slots, not emptyTile aliases.
    pub fn update_payload_power(
        &mut self,
        world: &World,
        rules: &Rules,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        let mut values = BTreeMap::new();
        for (index, payload) in self.payloads.iter_mut().enumerate() {
            let Payload::Build(payload) = payload else {
                continue;
            };
            if payload.build.power.is_none() {
                continue;
            }
            payload.initialize_transfer_state(world);
            let block = world.block(payload.build.block);
            let should_consume = if block.cons_power.is_some() {
                Some(payload.power_should_consume(world)?)
            } else {
                None
            };
            let producer = block.outputs_power
                && !(block.consumes_power
                    && block
                        .cons_power
                        .as_ref()
                        .is_some_and(|power| power.buffered));
            let produced = if producer {
                Some(
                    payload
                        .logistics
                        .as_ref()
                        .and_then(|state| {
                            world
                                .logistics
                                .definitions
                                .get(&payload.build.block)
                                .and_then(|config| state.generated_power(config, &payload.build))
                        })
                        .or_else(|| {
                            payload.payloads.as_ref().and_then(|state| {
                                world
                                    .payloads
                                    .payload_power_production(&payload.build, state)
                            })
                        })
                        .ok_or(PayloadRuntimeError::RuntimeUnavailable(payload.build.block))?,
                )
            } else {
                None
            };
            let requested = payload.payloads.as_ref().and_then(|state| {
                world
                    .payloads
                    .payload_requested_power(&payload.build, state, &world.blocks)
            });
            values.insert(
                index as TilePosition,
                CarriedPowerValues {
                    produced,
                    should_consume,
                    requested,
                },
            );
        }
        if let Some(graph) = &mut self.payload_power {
            graph.clear();
        }
        if !values.is_empty() && self.payload_power.is_none() {
            self.payload_power = Some(PowerGraph::without_updater());
        }
        if let Some(graph) = &mut self.payload_power {
            let indices: Vec<_> = values.keys().copied().collect();
            let mut adapter = CarriedPowerWorld {
                world,
                rules,
                payloads: &mut self.payloads,
                values,
            };
            for index in indices {
                // Java assigns power.graph = null before every add. init marks
                // that same lack of an attached graph in the Rust power module.
                adapter.building_mut(index).power.as_mut().unwrap().init = false;
                graph.add(&mut adapter, index);
            }
            graph.update(&mut adapter, delta);
        }
        Ok(())
    }
    pub fn update_carried_payloads(
        &mut self,
        world: &mut World,
        rules: &Rules,
        delta: f32,
    ) -> Result<(), PayloadRuntimeError> {
        self.update_payload_power(world, rules, delta)?;
        let mut pending = std::mem::take(&mut self.payloads).into_iter();
        while let Some(mut payload) = pending.next() {
            payload.set(self.x, self.y, self.rotation);
            match payload.update(world, rules, Some(self.id), None, delta) {
                Ok(payload) => self.payloads.push(payload),
                Err((error, payload)) => {
                    self.payloads.push(payload);
                    self.payloads.extend(pending);
                    return Err(error);
                }
            }
        }
        self.payloads.retain(|payload| !payload.is_dead());
        Ok(())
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
    /// Core.app.post captures an object, not its changing network identity.
    pub fn run_payload_unit_id_task(
        &mut self,
        world: &mut World,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
        task: PayloadUnitIdTask,
    ) {
        let next = entity_group::next_id();
        if let Some(key) = self
            .units
            .iter()
            .find_map(|(&key, unit)| (unit.object_id == task.object_id).then_some(key))
        {
            let mut unit = self.units.remove(&key).unwrap();
            let previous = unit.id;
            unit.id = next;
            self.unit_group.rename_id(key, next);
            self.units.insert(next, unit);
            if let Some(mut controller) = controllers.remove(&previous) {
                controller.set_unit(next);
                controllers.insert(next, controller);
            }
            self.mining.remap_unit(previous, next);
            return;
        }
        let previous = self
            .units
            .values_mut()
            .find_map(|unit| {
                unit.payloads
                    .iter_mut()
                    .find_map(|payload| renumber_payload_unit(payload, task.object_id, next))
            })
            .or_else(|| {
                world.payloads.states.values_mut().find_map(|state| {
                    state
                        .payload_mut()
                        .and_then(|payload| renumber_payload_unit(payload, task.object_id, next))
                })
            });
        if let Some(previous) = previous {
            self.mining.remap_unit(previous, next);
        }
    }
    /// The AI control-select branch of BuildingComp.handleUnitPayload. Player
    /// callers clear their canonical Player controller before entering here.
    /// The returned server task must be posted to the application queue.
    pub fn control_select_unit_payload(
        &mut self,
        world: &mut World,
        mut unit: Unit,
        building: EntityId,
        mut controller: Box<ControllerState>,
    ) -> Result<Option<PayloadUnitIdTask>, (PayloadRuntimeError, Unit, Box<ControllerState>)> {
        let block = world.buildings[&building].block;
        if unit.dead || unit.team != world.buildings[&building].team {
            return Err((
                PayloadRuntimeError::InvalidPayloadKind(block),
                unit,
                controller,
            ));
        }
        if !self.network_client {
            match world.can_enter_unit_payload(building, &unit, self.unit_type(unit.type_id)) {
                Ok(true) => {}
                Ok(false) => {
                    return Err((
                        PayloadRuntimeError::InvalidPayloadKind(block),
                        unit,
                        controller,
                    ));
                }
                Err(error) => return Err((error, unit, controller)),
            }
        } else if !world.payloads.definitions.contains_key(&block) {
            return Err((
                PayloadRuntimeError::RuntimeUnavailable(block),
                unit,
                controller,
            ));
        }
        self.events.push(UnitEvent::Effect {
            unit: unit.id,
            name: "spawn".into(),
            x: unit.x,
            y: unit.y,
            rotation: 0.0,
            color: Color::WHITE,
            parentize: false,
        });
        unit.added = false;
        self.events.push(UnitEvent::Removed(unit.id));
        for payload in &mut unit.payloads {
            payload.remove(world);
        }
        unit.payloads.clear();
        controller.removed();
        let posted = if self.network_client {
            let previous = unit.id;
            unit.id = entity_group::next_id();
            controller.set_unit(unit.id);
            self.mining.remap_unit(previous, unit.id);
            None
        } else {
            Some(PayloadUnitIdTask {
                object_id: unit.object_id,
            })
        };
        let (id, x, y) = (unit.id, unit.x, unit.y);
        let mut payload = UnitPayload::new(unit);
        payload.controller_state = Some(controller);
        world
            .handle_unit_payload(building, Payload::Unit(payload))
            .unwrap();
        self.events.push(UnitEvent::Effect {
            unit: id,
            name: "unitDrop".into(),
            x,
            y,
            rotation: 0.0,
            color: Color::WHITE,
            parentize: false,
        });
        Ok(posted)
    }
    pub fn pickup_build_payload(
        &mut self,
        world: &mut World,
        carrier: &mut Unit,
        building: EntityId,
        whole_building: bool,
    ) -> Result<(), PayloadRuntimeError> {
        let (x, y, rotation) = {
            let build = &world.buildings[&building];
            (build.x, build.y, build.rotation as f32)
        };
        let payload = if whole_building {
            Payload::Build(BuildPayload::capture(world, building))
        } else {
            let Some(payload) = world.take_payload(building)? else {
                return Ok(());
            };
            payload
        };
        carrier.payloads.push(payload);
        self.events.push(UnitEvent::Effect {
            unit: building,
            name: "unitPickup".into(),
            x,
            y,
            rotation,
            color: Color::WHITE,
            parentize: false,
        });
        self.weapon_events.push(WeaponEvent::Sound {
            name: "payloadPickup".into(),
            x: carrier.x,
            y: carrier.y,
            pitch: 1.0,
            volume: 1.0,
        });
        self.events
            .push(UnitEvent::Payload(PayloadEvent::PickedBuilding {
                carrier: carrier.id,
                building,
            }));
        Ok(())
    }
    pub fn drop_last_carried_payload(
        &mut self,
        world: &mut World,
        carrier: &mut Unit,
        _definition: &UnitType,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
        environment: &BuildEnvironment<'_>,
    ) -> Result<bool, PayloadRuntimeError> {
        let Some(payload) = carrier.payloads.last() else {
            return Ok(false);
        };
        if self.network_client {
            if let Payload::Unit(payload) = payload {
                self.events
                    .push(UnitEvent::Payload(PayloadEvent::ClearRemovedEntity(
                        payload.unit.id,
                    )));
            }
        }
        let receiver = world
            .build_world(carrier.x, carrier.y)
            .filter(|building| building.team == carrier.team)
            .map(|building| building.id);
        if let Some(receiver) = receiver {
            if world.accept_payload(receiver, receiver, payload)? {
                let size = payload.size(&world.blocks);
                let building = &world.buildings[&receiver];
                self.events.push(UnitEvent::Effect {
                    unit: receiver,
                    name: "unitDrop".into(),
                    x: building.x,
                    y: building.y,
                    rotation: 0.0,
                    color: Color::WHITE,
                    parentize: false,
                });
                world.handle_payload(receiver, receiver, carrier.payloads.pop().unwrap())?;
                let delta = self.last_delta;
                crate::world::blocks::payloads::runtime::PayloadRuntime::after_handle_payload(
                    world,
                    self,
                    environment.state,
                    controllers,
                    receiver,
                    delta,
                )?;
                self.payload_drop_sound(world, carrier, size);
                return Ok(true);
            }
        }
        let payload = carrier.payloads.pop().unwrap();
        match payload {
            Payload::Unit(payload) => {
                match self.drop_carried_unit_payload(world, carrier, payload, controllers) {
                    Ok(()) => Ok(true),
                    Err(payload) => {
                        carrier.payloads.push(Payload::Unit(payload));
                        Ok(false)
                    }
                }
            }
            Payload::Build(payload) => {
                let block = world.block(payload.build.block);
                let x = World::to_tile(carrier.x - block.offset);
                let y = World::to_tile(carrier.y - block.offset);
                if world.tile(x, y).is_none()
                    || !Build::valid_place(
                        &environment.context(world, self),
                        payload.build.block,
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
                let rotation = payload.build.rotation;
                let block_id = payload.build.block;
                let id = payload.place(world, x, y, rotation);
                self.events
                    .push(UnitEvent::Payload(PayloadEvent::DroppedBuilding {
                        carrier: carrier.id,
                        building: id,
                    }));
                let building = &world.buildings[&id];
                let block = world.block(block_id);
                self.events.push(UnitEvent::Effect {
                    unit: id,
                    name: "unitDrop".into(),
                    x: building.x,
                    y: building.y,
                    rotation: 0.0,
                    color: Color::WHITE,
                    parentize: false,
                });
                self.events.push(UnitEvent::Effect {
                    unit: id,
                    name: "placeBlock".into(),
                    x: building.x,
                    y: building.y,
                    rotation: block.size as f32,
                    color: Color::WHITE,
                    parentize: false,
                });
                self.weapon_events.push(WeaponEvent::Sound {
                    name: block.place_sound.clone(),
                    x: building.x,
                    y: building.y,
                    pitch: 1.0,
                    volume: 1.0,
                });
                Ok(true)
            }
        }
    }
    pub fn enter_unit_payload(
        &mut self,
        world: &mut World,
        mut unit: Unit,
        building: EntityId,
        mut controller: Box<ControllerState>,
    ) -> Result<(), (PayloadRuntimeError, Unit, Box<ControllerState>)> {
        let definition = self.unit_type_ref(unit.type_id);
        match world.can_enter_unit_payload(building, &unit, &definition) {
            Err(error) => return Err((error, unit, controller)),
            Ok(false) => {
                return Err((
                    PayloadRuntimeError::InvalidPayloadKind(world.buildings[&building].block),
                    unit,
                    controller,
                ));
            }
            Ok(true) => {}
        }
        unit.added = false;
        self.events.push(UnitEvent::Removed(unit.id));
        for payload in &mut unit.payloads {
            payload.remove(world);
        }
        unit.payloads.clear();
        controller.removed();
        if let ControllerState::Command(command) = controller.as_mut() {
            if command.command == Some(crate::ai::unit_command::UnitCommand::ENTER_PAYLOAD) {
                command.clear_commands();
                command.command = Some(crate::ai::unit_command::UnitCommand::MOVE);
            }
        }
        if self.network_client {
            self.events
                .push(UnitEvent::Payload(PayloadEvent::ClearRemovedEntity(
                    unit.id,
                )));
        }
        let mut payload = UnitPayload::new(unit);
        payload.controller_state = Some(controller);
        let building_data = &world.buildings[&building];
        self.events.push(UnitEvent::Effect {
            unit: building,
            name: "unitDrop".into(),
            x: building_data.x,
            y: building_data.y,
            rotation: 0.0,
            color: Color::WHITE,
            parentize: false,
        });
        // can_enter_unit_payload checked the same concrete receiver above; no other
        // world mutation occurs between validation and ownership transfer.
        world
            .handle_payload(building, building, Payload::Unit(payload))
            .unwrap();
        Ok(())
    }
    pub fn can_pickup_unit_payload(
        &self,
        world: &World,
        carrier: &Unit,
        definition: &UnitType,
        target: &Unit,
    ) -> bool {
        carrier.can_pickup_unit_payload(definition, target, self.unit_type(target.type_id), world)
    }
    /// Moves the exact Unit, its weapons, status components and carried payloads.
    pub fn pickup_unit_payload(
        &mut self,
        world: &mut World,
        carrier: &mut Unit,
        target: EntityId,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
    ) {
        let mut unit = self.remove(target).unwrap();
        // PayloadComp.remove runs when the picked-up unit leaves Groups.unit.
        for payload in &mut unit.payloads {
            payload.remove(world);
        }
        unit.payloads.clear();
        self.events.push(UnitEvent::Effect {
            unit: target,
            name: "unitPickup".into(),
            x: unit.x,
            y: unit.y,
            rotation: unit.rotation,
            color: Color::WHITE,
            parentize: false,
        });
        let mut payload = UnitPayload::new(unit);
        payload.controller_state = controllers.remove(&target).map(|mut state| {
            state.removed();
            Box::new(state)
        });
        carrier.payloads.push(Payload::Unit(payload));
        if self.network_client {
            self.events
                .push(UnitEvent::Payload(PayloadEvent::ClearRemovedEntity(target)));
        }
        self.weapon_events.push(WeaponEvent::Sound {
            name: "payloadPickup".into(),
            x: carrier.x,
            y: carrier.y,
            pitch: world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
        self.events
            .push(UnitEvent::Payload(PayloadEvent::PickedUnit {
                carrier: carrier.id,
                unit: target,
            }));
    }
    /// The source PayloadComp.dropUnit operation. Failure returns the same owned
    /// payload so its caller leaves the last carried payload untouched.
    pub fn drop_carried_unit_payload(
        &mut self,
        world: &mut World,
        carrier: &Unit,
        mut payload: UnitPayload,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
    ) -> Result<(), UnitPayload> {
        let definition = self.unit_type_ref(payload.unit.type_id);
        let length = world.rng.random_max(2.0);
        let mut offset = Vec2::ZERO;
        offset.rnd(&mut world.rng, length);
        if !payload.unit.can_pass(
            World::to_tile(carrier.x + offset.x),
            World::to_tile(carrier.y + offset.y),
            &definition,
            world,
        ) || self.count_units_in_square(
            carrier.x,
            carrier.y,
            payload.unit.physic_size(),
            |unit| unit.is_grounded() && unit.hit_size > 14.0,
        ) + usize::from(carrier.added && carrier.is_grounded() && carrier.hit_size > 14.0)
            > 1
        {
            return Err(payload);
        }
        self.events.push(UnitEvent::Effect {
            unit: carrier.id,
            name: "unitDrop".into(),
            x: carrier.x,
            y: carrier.y,
            rotation: carrier.rotation,
            color: Color::WHITE,
            parentize: false,
        });
        if self.network_client {
            return Ok(());
        }
        payload.unit.x = carrier.x + offset.x;
        payload.unit.y = carrier.y + offset.y;
        payload.unit.rotation = carrier.rotation;
        let old_id = payload.unit.id;
        payload.unit.id = entity_group::next_id();
        self.mining.remap_unit(old_id, payload.unit.id);
        let size = payload.unit.hit_size;
        let controller = payload.controller_state.take();
        let id = self.add_with_rng(*payload.unit, &mut world.rng);
        if let Some(mut controller) = controller {
            controller.set_unit(id);
            controllers.insert(id, *controller);
        }
        self.unloaded(id, &mut world.rng);
        self.events
            .push(UnitEvent::Payload(PayloadEvent::DroppedUnit {
                carrier: carrier.id,
                unit: id,
            }));
        self.payload_drop_sound(world, carrier, size);
        Ok(())
    }
    pub fn payload_drop_sound(&mut self, world: &mut World, carrier: &Unit, size: f32) {
        let sound = if size <= 12.0 {
            "payloadDrop1"
        } else if size <= 20.0 {
            "payloadDrop2"
        } else {
            "payloadDrop3"
        };
        self.weapon_events.push(WeaponEvent::Sound {
            name: sound.into(),
            x: carrier.x,
            y: carrier.y,
            pitch: world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
    }
    fn count_units_in_square(
        &self,
        x: f32,
        y: f32,
        size: f32,
        predicate: impl Fn(&Unit) -> bool,
    ) -> usize {
        let area = Rect::new(x - size / 2.0, y - size / 2.0, size, size);
        self.units
            .values()
            .filter(|unit| {
                unit.added && unit.hitbox.hitbox(unit.x, unit.y).overlaps(area) && predicate(unit)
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
        let definition = self.unit_type(type_id);
        !definition.use_unit_cap
            || (state
                .teams
                .get(team)
                .map_or(0, |data| data.count_type(type_id))
                < self.unit_payload_cap(state, team)
                && !state.rules.is_unit_banned(type_id))
    }
    /// The distinct UnitPayload.dump path used by payload blocks. Unlike carrier
    /// dropping this checks the unit cap and retains the unit's current ID.
    pub fn dump_unit_payload(
        &mut self,
        world: &mut World,
        state: &GameState,
        mut payload: UnitPayload,
        controllers: &mut BTreeMap<EntityId, ControllerState>,
    ) -> Result<(), UnitPayload> {
        let definition = self.unit_type_ref(payload.unit.type_id);
        if !self.can_create_payload_unit(state, payload.unit.team, payload.unit.type_id) {
            payload.overlay_time = 1.0;
            payload.overlay_region = None;
            return Err(payload);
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
            return Err(payload);
        }
        if !definition.flying
            && self.count_units_in_square(
                payload.unit.x,
                payload.unit.y,
                payload.unit.physic_size() * 1.05,
                |unit| {
                    unit.is_grounded()
                        && self.unit_type(unit.type_id).allow_leg_step == definition.allow_leg_step
                },
            ) > 0
        {
            return Err(payload);
        }
        if self.network_client {
            return Ok(());
        }
        payload
            .unit
            .vel
            .add_xy(world.rng.range(0.5), world.rng.range(0.5));
        let controller = payload.controller_state.take();
        let id = self.add_with_rng(*payload.unit, &mut world.rng);
        if let Some(mut controller) = controller {
            controller.set_unit(id);
            controllers.insert(id, *controller);
        }
        self.unloaded(id, &mut world.rng);
        self.events
            .push(UnitEvent::Payload(PayloadEvent::NotifyUnitSpawn(id)));
        Ok(())
    }
}
