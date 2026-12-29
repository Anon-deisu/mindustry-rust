// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
use super::unit_comp::Unit;
use crate::ai::types::ControllerState;
use crate::core::runtime_context::UnitFrameContext;
use crate::world::BuildingRef;
use crate::world::blocks::payloads::{BuildPayload, runtime::PayloadRuntimeError};
use crate::world::blocks::power::{PowerGraph, PowerWorld};
use crate::world::build::Build;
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

struct CarriedPowerWorld<'a> {
    world: &'a World,
    game: &'a GameState,
    units: &'a UnitWorld,
    payloads: &'a mut [Payload],
}
impl CarriedPowerWorld<'_> {
    fn payload(&self, reference: &BuildingRef) -> &BuildPayload {
        self.payloads
            .iter()
            .find_map(|payload| match payload {
                Payload::Build(payload) if payload.build.reference == *reference => Some(payload),
                _ => None,
            })
            .unwrap()
    }
}
impl PowerWorld for CarriedPowerWorld<'_> {
    fn power_graph_group(&self) -> &crate::entities::entity_group::EntityIdGroup {
        &self.world.logistics.power_graph_group
    }
    fn building(&self, reference: &BuildingRef) -> &crate::world::Building {
        &self.payload(reference).build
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
        let payload = self.payload(reference);
        if let Some(state) = &payload.payloads
            && let Some(value) = self.world.payloads.payload_power_production(&payload.build, state)
        {
            return value;
        }
        if let Some(state) = &payload.logistics
            && let Some(config) = self.world.logistics.definition(&payload.build.block)
            && let Some(value) = state.generated_power(&config, &payload.build)
        {
            return value;
        }
        // BuildingComp.getPowerProduction for blocks that do not override it.
        0.0
    }
    fn requested_power(&self, reference: &BuildingRef) -> f32 {
        use crate::world::blocks::power::demand::{DemandContext, requested_power_from_state};
        let payload = self.payload(reference);
        requested_power_from_state(
            self.world,
            &payload.build,
            Some(payload),
            Some(DemandContext {
                units: self.units,
                game: self.game,
                detached_unit: None,
            }),
        )
    }
    fn cheating(&self, reference: &BuildingRef) -> bool {
        self.game.rules.teams.get(self.building(reference).team).cheat
    }
    fn power_connections(&self, _reference: &BuildingRef) -> Vec<BuildingRef> {
        unreachable!("PayloadComp populates its isolated graph with add, never a tile flood fill")
    }
}

impl World {
    pub fn building_can_pickup(&self, id: EntityId) -> Result<bool, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        Ok(self.building_can_pickup_state(building, self.logistics.states.get(&building.tile)))
    }
    fn building_can_pickup_state(
        &self,
        building: &crate::world::Building,
        logistics: Option<&crate::world::blocks::distribution::runtime::LogisticsState>,
    ) -> bool {
        let block = self.resolve_block(&building.block);
        if let Some(definition) = self.processors.definitions.get(&building.block.object_id()) {
            use crate::world::blocks::logic::runtime::LogicDefinition;
            return block.allowed_in_payloads
                && matches!(
                    &*definition.borrow(),
                    LogicDefinition::Display(_)
                        | LogicDefinition::Canvas(_)
                        | LogicDefinition::TileableDisplay(_)
                        | LogicDefinition::Light(_)
                );
        }
        if let Some(allowed) = self.defense.can_pickup(building) {
            return allowed;
        }
        if block.switch.is_some() {
            return !block.privileged;
        }
        self.can_pickup_logistics_state(building, logistics)
    }
}

#[derive(Clone, Debug)]
pub struct PayloadUnitIdTask {
    pub unit: crate::entities::unit_ref::UnitRef,
}
impl Unit {
    pub fn is_payload_carrier(&self) -> bool {
        matches!(
            self.entity_kind,
            crate::type_::UnitEntityKind::Payload
                | crate::type_::UnitEntityKind::BuildingTetherPayload
        )
    }

    /// PowerGraph(false) resolves all carried powered buildings together before
    /// their updates. Graph membership retains each original building reference.
    pub fn update_payload_power(
        &mut self,
        world: &mut World,
        units: &UnitWorld,
        game: &GameState,
        delta: f32,
    ) {
        let mut graph = self.payload_power.map(|id| world.take_power_graph(id));
        if let Some(graph) = &mut graph {
            graph.clear();
        }
        for payload in &mut self.payloads {
            let Payload::Build(payload) = payload else {
                continue;
            };
            if payload.build.power.is_none() {
                continue;
            }
            payload.initialize_transfer_state(world);
            let graph = graph.get_or_insert_with(PowerGraph::without_updater);
            let block = world.resolve_block(&payload.build.block);
            // PayloadComp sets power.graph = null before adding each member.
            payload.build.power.as_mut().unwrap().init = false;
            graph.add_building(&mut payload.build, block);
        }
        if let Some(mut graph) = graph {
            self.payload_power = Some(graph.id());
            let mut adapter = CarriedPowerWorld {
                world,
                game,
                units,
                payloads: &mut self.payloads,
            };
            graph.update(&mut adapter, delta);
            world.logistics.graphs.insert(graph.id(), graph);
        }
    }
    pub fn update_carried_payloads(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> Result<Vec<Payload>, PayloadRuntimeError> {
        self.update_payload_power(world, units, frame.state, delta);
        let mut index = 0;
        while index < self.payloads.len() {
            self.payloads[index].set(self.x, self.y, self.rotation);
            if let Some(reference) =
                crate::world::blocks::payloads::reference_update::needs_reference_update(
                    &self.payloads[index],
                    world,
                )
            {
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
                )
                .map_err(|error| PayloadRuntimeError::Event {
                    block,
                    error: error.to_string(),
                })?;
            } else {
                let payload = self.payloads.remove(index);
                let holder = self.id;
                match payload.update(
                    world,
                    units,
                    combat,
                    frame,
                    Some(self),
                    Some(holder),
                    None,
                    delta,
                ) {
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
    pub fn can_pickup_building(
        &self,
        definition: &UnitType,
        world: &World,
        building: EntityId,
    ) -> Result<bool, PayloadRuntimeError> {
        let build = &world.buildings[&building];
        Ok(self.can_pickup_building_state(
            definition,
            world,
            build,
            world.logistics.states.get(&build.tile),
        ))
    }
    pub(crate) fn can_pickup_building_state(
        &self,
        definition: &UnitType,
        world: &World,
        build: &crate::world::Building,
        logistics: Option<&crate::world::blocks::distribution::runtime::LogisticsState>,
    ) -> bool {
        let size = world.resolve_block(&build.block).size;
        self.payload_used(&world.blocks)
            + (size * size) as f32 * crate::world::TILE_SIZE * crate::world::TILE_SIZE
            <= definition.payload_capacity + 0.001
            && world.building_can_pickup_state(build, logistics)
            && build.team == self.team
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
        combat: &mut crate::entities::CombatWorld,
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
        if let Err(payload) = self.dump_unit_payload(world, frame, payload)? {
            self.retire_payload(world, Payload::Unit(payload));
        }
        self.killed_ref(world, combat, frame, &reference, None)
    }
    pub(crate) fn destroy_carried_payloads(
        &mut self,
        world: &mut World,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::entities::UnitRef,
        mut detached: Option<&mut Unit>,
    ) -> std::io::Result<()> {
        if frame.state.rules.unit_payloads_explode {
            let mut access = crate::entities::UnitCombatAccess::new(self);
            // Seq.each rereads size and items after each callback. UnitPayload
            // inherits the empty Payload.destroyed method.
            let mut index = 0;
            while let Some(payload) = access
                .resolve_ref(world, reference, detached.as_deref())
                .payloads
                .get(index)
            {
                if let Payload::Build(payload) = payload {
                    let child = payload.build.object_ref();
                    crate::world::blocks::payloads::payload_lifecycle::destroy_build_payload(
                        world,
                        combat,
                        &mut access,
                        frame,
                        &child,
                        detached.as_deref_mut(),
                        None,
                    )?;
                }
                index += 1;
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
    fn remove_as_payload(
        &mut self,
        world: &mut World,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::entities::UnitRef,
    ) -> UnitPayload {
        self.remove_ref_with_frame(world, combat, frame, reference, None);
        let controller = self.take_controller_ref(world, reference);
        let (unit, _) = self.take_group_unit(reference);
        let mut payload = UnitPayload::new(unit);
        payload.controller_state = controller;
        payload
    }
    /// BuildingComp.handleUnitPayload. Unlike CommandAI.unitEnteredPayload, this
    /// releases the player and assigns a new ID rather than resetting commands.
    pub(crate) fn control_select_unit_payload(
        &mut self,
        world: &mut World,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::entities::UnitRef,
        building: &BuildingRef,
    ) -> std::io::Result<()> {
        let unit = self.resolve_ref(world, reference, None);
        let source_position = (unit.x, unit.y);
        frame.emit_position_effect(world, "spawn", unit.x, unit.y, 0.0, Color::WHITE);
        if let crate::entities::units::UnitControllerKind::Player(player) = &unit.controller {
            let player = player.clone();
            frame.set_player_unit(world, self, &player, None)?;
        }
        let mut payload = self.remove_as_payload(world, combat, frame, reference);
        if frame.services.net.client() {
            payload.unit.set_id(entity_group::next_id());
            if let Some(controller) = &mut payload.controller_state {
                controller.set_unit(payload.unit.id);
            }
        } else {
            // The generated Call must still write the old ID after the local body.
            world.app_tasks.post(
                crate::entities::application_tasks::ApplicationTask::PayloadUnitId(
                    PayloadUnitIdTask {
                        unit: reference.clone(),
                    },
                ),
            );
        }
        world.handle_unit_payload_ref(building, payload, source_position, self, frame);
        Ok(())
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
            Payload::Build(
                BuildPayload::capture(world, building, combat, &mut access, frame, Some(carrier))
                    .map_err(|error| PayloadRuntimeError::Event {
                    block: block.id(),
                    error: error.to_string(),
                })?,
            )
        } else {
            let Some(payload) = world.take_payload(building)? else {
                return Ok(());
            };
            self.weapon_events.push(WeaponEvent::Sound {
                name: "payloadPickup".into(),
                x: carrier.x,
                y: carrier.y,
                pitch: world.rng.random(0.9, 1.1),
                volume: 1.0,
            });
            payload
        };
        carrier.payloads.push(payload);
        let build =
            world.resolve_building_ref_with_detached(self, &reference, &[], &[carrier], &[]);
        let block = build.block.id();
        frame.emit_plain_effect(
            &world.timers,
            "unitPickup",
            build.x,
            build.y,
            0.0,
            Color::WHITE,
        );
        if whole_building {
            self.weapon_events.push(WeaponEvent::Sound {
                name: "payloadPickup".into(),
                x: carrier.x,
                y: carrier.y,
                pitch: 1.0,
                volume: 1.0,
            });
            frame
                .fire_event(
                    world,
                    self,
                    &mut crate::game::event_type::PickupEvent::new(
                        carrier.unit_ref(),
                        None,
                        Some(reference),
                    ),
                    Some(carrier),
                    None,
                )
                .map_err(|error| PayloadRuntimeError::Event {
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
        _definition: &UnitType,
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
        let receiver = carrier
            .build_on(world)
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
                    &world.timers,
                    "unitDrop",
                    building.x,
                    building.y,
                    0.0,
                    Color::WHITE,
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
                self.payload_drop_sound(world, carrier, size);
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
                    || !Build::valid_place_with_detached(
                        &environment.context(world, self),
                        &payload.build.block,
                        payload.build.team,
                        x,
                        y,
                        payload.build.rotation,
                        false,
                        true,
                        Some(carrier),
                    )
                {
                    carrier.payloads.push(Payload::Build(payload));
                    return Ok(false);
                }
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
                let reference = world.buildings[&id].object_ref();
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
                let building = world.resolve_building_ref_with_detached(
                    self,
                    &reference,
                    &[],
                    &[carrier],
                    &[],
                );
                frame.emit_plain_effect(
                    &world.timers,
                    "unitDrop",
                    building.x,
                    building.y,
                    0.0,
                    Color::WHITE,
                );
                let on = world.tiles.getn(x, y);
                let block = world.resolve_block(&on.block);
                frame.emit_plain_effect(
                    &world.timers,
                    &block.place_effect,
                    on.drawx(block),
                    on.drawy(block),
                    block.size as f32,
                    Color::WHITE,
                );
                let on = world.tiles.getn(x, y);
                let block = world.resolve_block(&on.block);
                let building = world.resolve_building_ref_with_detached(
                    self,
                    &reference,
                    &[],
                    &[carrier],
                    &[],
                );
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
        combat: &mut crate::entities::CombatWorld,
        reference: &crate::entities::UnitRef,
        building: &BuildingRef,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> Result<(), PayloadRuntimeError> {
        if self.resolve_ref(world, reference, None).team
            != world.resolve_building_ref(self, building, None).team
        {
            return Ok(());
        }
        let mut payload = self.remove_as_payload(world, combat, frame, reference);
        if let Some(ControllerState::Command(command)) = payload.controller_state.as_deref_mut() {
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
                .clear_removed_entity(payload.unit.id);
        }
        let mut payload = Payload::Unit(payload);
        match world.accept_payload_ref(building, building, &mut payload, self, frame) {
            Ok(true) => {}
            Ok(false) => {
                self.retire_payload(world, payload);
                return Ok(());
            }
            Err(error) => {
                self.retire_payload(world, payload);
                return Err(error);
            }
        }
        let building_data = world.resolve_building_ref(self, building, None);
        frame.emit_plain_effect(
            &world.timers,
            "unitDrop",
            building_data.x,
            building_data.y,
            0.0,
            Color::WHITE,
        );
        world.handle_payload_ref(building, building, payload, self, None)?;
        let delta = self.last_delta;
        crate::world::blocks::payloads::runtime::PayloadRuntime::after_handle_payload_ref(
            world, self, combat, frame, building, delta, None,
        )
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
        if target_unit.added {
            self.update_count(target_unit.team, target_unit.type_id, 1);
        }
        let payload = self.remove_as_payload(world, combat, frame, target);
        let id = payload.unit.id;
        carrier.payloads.push(Payload::Unit(payload));
        let unit = self.resolve_ref(world, target, Some(carrier));
        frame.emit_plain_effect(
            &world.timers,
            "unitPickup",
            unit.x,
            unit.y,
            0.0,
            Color::WHITE,
        );
        if frame.services.net.client() {
            frame
                .services
                .net_client
                .as_deref_mut()
                .unwrap()
                .clear_removed_entity(id);
        }
        self.weapon_events.push(WeaponEvent::Sound {
            name: "payloadPickup".into(),
            x: carrier.x,
            y: carrier.y,
            pitch: world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
        frame.fire_event(
            world,
            self,
            &mut crate::game::event_type::PickupEvent::new(
                carrier.unit_ref(),
                Some(target.clone()),
                None,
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
            &world.timers,
            "unitDrop",
            carrier.x,
            carrier.y,
            0.0,
            Color::WHITE,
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
            self.update_count(payload.unit.team, payload.unit.type_id, -1);
        }
        let reference = payload.unit.unit_ref();
        let mut controller = payload.controller_state.take();
        if let Some(controller) = &mut controller {
            controller.set_unit(payload.unit.id);
        }
        self.add(
            *payload.unit,
            controller,
            &mut crate::entities::unit_creation::UnitCreateContext { world, frame },
        )?;
        let definition = self.unit_type_ref(self.resolve_ref(world, &reference, None).type_id);
        self.with_unit_ref_mut(world, &reference, |unit, world| {
            unit.unloaded(&definition, &mut world.rng);
        });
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
        self.payload_drop_sound(world, carrier, size);
        Ok(Ok(()))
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
    pub(crate) fn count_units_in_square(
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
        let definition = self.unit_type(type_id);
        !definition.use_unit_cap
            || (state
                .teams
                .get(team)
                .map_or(0, |data| data.count_type(type_id))
                < self.unit_payload_cap(state, team)
                && !state.rules.is_unit_banned(type_id))
    }
    /// The source dump checks, including the cap overlay, without consuming the
    /// wrapper. UnitBlock clients keep that wrapper until unitBlockSpawn arrives.
    pub fn check_unit_payload_dump(
        &self,
        world: &World,
        state: &GameState,
        payload: &UnitPayload,
        detached: Option<&Unit>,
    ) -> bool {
        let definition = self.unit_type(payload.unit.type_id);
        if !self.can_create_payload_unit(state, payload.unit.team, payload.unit.type_id) {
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
                detached.as_slice(),
                |unit| {
                    unit.is_grounded()
                        && self.unit_type(unit.type_id).allow_leg_step == definition.allow_leg_step
                },
            ) > 0
        {
            return false;
        }
        true
    }
    /// Teams.destroyPayload has already taken the payload out of the building.
    pub fn dump_unit_payload(
        &mut self,
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        payload: UnitPayload,
    ) -> std::io::Result<Result<(), UnitPayload>> {
        if !self.check_unit_payload_dump(world, frame.state, &payload, Some(&payload.unit)) {
            return Ok(Err(payload));
        }
        if frame.services.net.client() {
            self.retire_payload(world, Payload::Unit(payload));
            return Ok(Ok(()));
        }
        let reference = payload.unit.unit_ref();
        self.install_group_unit(*payload.unit, payload.controller_state);
        self.add_dumped_unit(world, frame, &reference, None)?;
        Ok(Ok(()))
    }
    /// UnitPayload.dump adds the original object, then fires its synchronous
    /// event and serializes it before returning control to the parent building.
    pub(crate) fn add_dumped_unit(
        &mut self,
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::entities::UnitRef,
        detached: Option<&mut Unit>,
    ) -> std::io::Result<()> {
        let (vx, vy) = (world.rng.range(0.5), world.rng.range(0.5));
        let unit = self.resolve_ref_mut(world, reference, None);
        unit.vel.add_xy(vx, vy);
        let id = unit.id;
        if let Some(controller) = self.controller_ref_mut(world, reference, None) {
            controller.set_unit(id);
        }
        self.add_group_ref(
            reference,
            &mut crate::entities::unit_creation::UnitCreateContext { world, frame },
        )?;
        let unit = crate::entities::unit_ref::resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            None,
        );
        unit.unloaded(&self.unit_types[&unit.type_id], &mut world.rng);
        frame.fire_event(
            world,
            self,
            &mut crate::game::event_type::UnitUnloadEvent {
                unit: reference.clone(),
            },
            detached,
            None,
        )?;
        crate::net::call::unit_spawn_parts(
            frame.services.net,
            world,
            self,
            frame.state.rules.fog,
            reference,
            frame.services.registry,
        )
    }
    /// A client has not added the payload. A listener may also have removed
    /// the unit or replaced its ID mapping during UnitUnloadEvent.
    pub(crate) fn release_dumped_payload(&mut self, world: &mut World, payload: Payload) {
        match payload {
            Payload::Unit(payload)
                if payload.unit.added
                    && self.unit_group.get_by_id(payload.unit.id).as_ref()
                        == Some(&payload.unit.reference) =>
            {
                self.install_group_unit(*payload.unit, payload.controller_state);
            }
            other => self.retire_payload(world, other),
        }
    }
}
