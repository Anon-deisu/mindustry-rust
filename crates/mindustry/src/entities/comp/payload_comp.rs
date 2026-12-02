// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use super::unit_comp::{Unit, UnitEvent};
use crate::ai::types::ControllerState;
use crate::world::blocks::payloads::{BuildPayload, runtime::PayloadRuntimeError};
use crate::world::build::{Build, BuildEnvironment};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Rect, Vec2},
    },
    core::World,
    entities::{entity_group, unit_world::UnitWorld, units::weapon_mount::WeaponEvent},
    game::{GameState, Team},
    type_::UnitType,
    world::blocks::payloads::{Payload, UnitPayload},
};
use std::collections::BTreeMap;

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

impl Unit {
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
                    state.teams.get(team).map_or(0, |data| data.unit_cap)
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
