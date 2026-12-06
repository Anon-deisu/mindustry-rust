// Source: core/src/mindustry/world/blocks/payloads/PayloadDeconstructor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadSource.java
//! Subclass dispatch for the additional payload blocks. Entity ownership stays
//! in PayloadState's real slots and all synchronous calls resolve BuildingRef.
use super::{
    BuildPayload, Payload, PayloadBlock, PayloadBlockState, PayloadContent, PayloadDefinition, PayloadRuntime, PayloadRuntimeError,
    PayloadState,
    payload_deconstructor::{PayloadDeconstructor, PayloadDeconstructorState},
    payload_mass_driver::{
        PayloadDriverEvent, PayloadDriverReference, PayloadDriverState, PayloadDriverStateData,
        PayloadMassDriver, PayloadMassDriverData,
    },
    payload_source::{PayloadSource, PayloadSourceSelection, PayloadSourceState},
    runtime::PayloadSlot,
    update::{payload_state, resolve_payload_build, with_payload_state, with_payload_state_base},
};
use crate::{
    ContentId, TilePosition,
    ai::types::ControllerState,
    arc::graphics::Color,
    arc::math::{Angles, Mathf, Vec2},
    content::runtime_context::RuntimeUnitRequirements,
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentRef, ContentType},
    entities::{
        CombatWorld, Unit, UnitCombatAccess, UnitWorld,
        puddles::{PuddleContext, Puddles},
    },
    game::{Rules, event_type::UnitCreateEvent},
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    type_::{UnitRequirementSource, UnitType},
    world::{Block, Building, BuildingRef, Definition, TILE_SIZE, command_building::CommandPositionRef, meta::Stats},
};
use std::{cell::Ref, io::{self, Read, Write}};

#[derive(Clone, Debug)]
pub enum PayloadExtraDefinition {
    Deconstructor(PayloadDeconstructor),
    MassDriver(PayloadMassDriver),
    Source(PayloadSource),
}
pub enum PayloadExtraState {
    Deconstructor(PayloadDeconstructorState),
    MassDriver(PayloadDriverStateData),
    Source(PayloadSourceState),
}
#[derive(Clone, Debug)]
pub enum PayloadExtraEvent {
    Driver(PayloadDriverEvent),
}
#[derive(Clone, Debug, PartialEq)]
pub enum PayloadExtraConfig {
    Content(Option<PayloadContent>),
    Relative(i32, i32),
    Packed(TilePosition),
    Clear,
}

impl PayloadExtraDefinition {
    pub fn visit_block_refs(&self, _visitor: &mut dyn FnMut(&ContentRef)) {}
    pub fn payload_block(&self) -> &PayloadBlock {
        match self {
            Self::Deconstructor(value) => &value.payload,
            Self::MassDriver(value) => &value.payload,
            Self::Source(value) => &value.payload,
        }
    }
    pub fn create_state(&self) -> PayloadExtraState {
        match self {
            Self::Deconstructor(_) => {
                PayloadExtraState::Deconstructor(PayloadDeconstructorState::default())
            }
            Self::MassDriver(value) => {
                PayloadExtraState::MassDriver(PayloadDriverStateData::new(value))
            }
            Self::Source(_) => PayloadExtraState::Source(PayloadSourceState::default()),
        }
    }
    pub fn revision(&self) -> u8 {
        match self {
            Self::Deconstructor(_) => 0,
            Self::MassDriver(_) => PayloadDriverStateData::VERSION,
            Self::Source(_) => PayloadSourceState::VERSION,
        }
    }
    pub fn should_consume(&self, state: &PayloadExtraState, building: &Building) -> bool {
        match (self, state) {
            (Self::Deconstructor(_), PayloadExtraState::Deconstructor(state)) => {
                state.should_consume(building)
            }
            _ => building.should_consume(),
        }
    }
    pub fn accept_unit_payload(
        &self,
        state: &PayloadExtraState,
        unit: &Unit,
        definition: &UnitType,
        source: &dyn UnitRequirementSource,
    ) -> bool {
        match (self, state) {
            (Self::Deconstructor(block), PayloadExtraState::Deconstructor(state)) => {
                state.accept_unit_payload(block, unit, definition, source)
            }
            (Self::MassDriver(block), PayloadExtraState::MassDriver(_)) => {
                block.accept_unit_payload(unit)
            }
            (Self::Source(_), PayloadExtraState::Source(_)) => false,
            _ => unreachable!("payload definition owns its concrete subclass state"),
        }
    }
    /// Source is compared by allocation identity, not by a reusable entity ID.
    pub fn check_payload_accept(
        &self,
        state: &PayloadExtraState,
        building: &Building,
        source: &BuildingRef,
        payload: &Payload,
        world: &World,
        units: &UnitWorld,
        rules: &Rules,
    ) -> (bool, Option<f32>) {
        match (self, state) {
            (Self::Deconstructor(block), PayloadExtraState::Deconstructor(state)) => {
                let requirement_source = RuntimeUnitRequirements { world, units };
                let requirements = payload.requirements(world, &requirement_source);
                let mut full = false;
                if *source != building.object_ref() {
                    for requirement in requirements.iter() {
                        let multiplier = match payload {
                            Payload::Build(_) => rules.build_cost_multiplier,
                            Payload::Unit(_) => rules.unit_cost(building.team),
                        };
                        let amount = requirement.amount as f32 * multiplier;
                        if building.items.as_ref().unwrap().get(requirement.item) as f32 + amount
                            >= world.resolve_block(&building.block).item_capacity as f32
                        {
                            full = true;
                        }
                        if amount >= block.item_buffer as f32 {
                            full = false;
                            break;
                        }
                    }
                }
                (
                    !full
                        && state.deconstructing.is_none()
                        && state.base.accept_payload()
                        && !requirements.is_empty()
                        && payload.fits(block.max_payload_size, &world.blocks),
                    (full && state.deconstructing.is_none() && *source != building.object_ref())
                        .then_some(2.5),
                )
            }
            (Self::MassDriver(block), PayloadExtraState::MassDriver(state)) => {
                (state.accept_payload(block, payload, world), None)
            }
            (Self::Source(_), PayloadExtraState::Source(_)) => (false, None),
            _ => unreachable!("payload definition owns its concrete subclass state"),
        }
    }
    pub fn handle_payload(
        &self,
        state: &mut PayloadExtraState,
        building: &Building,
        base: &Block,
        source_position: (f32, f32),
        payload: Payload,
    ) {
        match (self, state) {
            (Self::Deconstructor(block), PayloadExtraState::Deconstructor(state)) => {
                state.handle_payload(block, building, base, source_position, payload)
            }
            (Self::MassDriver(block), PayloadExtraState::MassDriver(state)) => {
                state
                    .base
                    .handle_payload(building, base, &block.payload, source_position, payload);
                state.update_payload(building);
            }
            (Self::Source(block), PayloadExtraState::Source(state)) => {
                state
                    .base
                    .handle_payload(building, base, &block.payload, source_position, payload)
            }
            _ => unreachable!("payload definition owns its concrete subclass state"),
        }
    }
    pub fn check_borrowed_unit_payload(
        &self,
        state: &PayloadExtraState,
        building: &Building,
        source: &BuildingRef,
        unit: &Unit,
        world: &World,
        units: &UnitWorld,
        rules: &Rules,
    ) -> (bool, Option<f32>) {
        match (self, state) {
            (Self::Source(_), PayloadExtraState::Source(_)) => (false, None),
            (Self::MassDriver(block), PayloadExtraState::MassDriver(state)) => (
                state.base.accept_payload() && unit.hit_size <= block.max_payload_size * TILE_SIZE,
                None,
            ),
            (Self::Deconstructor(block), PayloadExtraState::Deconstructor(state)) => {
                let requirements = units
                    .resolve_unit_type(unit.type_ref())
                    .get_total_requirements(&RuntimeUnitRequirements { world, units });
                let mut full = false;
                if *source != building.object_ref() {
                    for requirement in requirements.iter() {
                        let amount = requirement.amount as f32 * rules.unit_cost(building.team);
                        if building.items.as_ref().unwrap().get(requirement.item) as f32 + amount
                            >= world.resolve_block(&building.block).item_capacity as f32
                        {
                            full = true;
                        }
                        if amount >= block.item_buffer as f32 {
                            full = false;
                            break;
                        }
                    }
                }
                (
                    !full
                        && state.deconstructing.is_none()
                        && state.base.accept_payload()
                        && !requirements.is_empty()
                        && unit.hit_size / TILE_SIZE <= block.max_payload_size,
                    (full && state.deconstructing.is_none() && *source != building.object_ref())
                        .then_some(2.5),
                )
            }
            _ => unreachable!("payload definition owns its concrete subclass state"),
        }
    }
    pub fn add_stats(&self, stats: &mut Stats) {
        if let Self::MassDriver(block) = self {
            block.add_stats(stats);
        }
    }
    pub fn icons(&self, base: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
        match self {
            Self::Deconstructor(block) => block.icons(base, regions),
            Self::MassDriver(block) => block.icons(base, regions),
            Self::Source(block) => block.icons(base, regions),
        }
    }
    pub fn regions_to_outline(&self, base: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
        match self {
            Self::MassDriver(block) => block.regions_to_outline(base, regions),
            _ => Vec::new(),
        }
    }
    pub fn draw_plan(
        &self,
        base: &Block,
        x: f32,
        y: f32,
        rotation: i32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        match self {
            Self::Source(block) => block.draw_plan(base, x, y, rotation, regions, draw),
            Self::MassDriver(block) => block.draw_plan(base, x, y, rotation, regions, draw),
            Self::Deconstructor(_) => return false,
        }
        true
    }
    pub fn plan_configs(
        &self,
        base: &Block,
        world: &World,
        units: &UnitWorld,
        context: &PayloadSourceSelection<'_>,
    ) -> Vec<PayloadContent> {
        match self {
            Self::Source(block) => block.plan_configs(base, world, units, context),
            _ => Vec::new(),
        }
    }
    pub fn draw(
        &self,
        state: &mut PayloadExtraState,
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        renderer: &mut impl super::render::PayloadDraw,
        delta: f32,
    ) {
        match (self, state) {
            (Self::Deconstructor(block), PayloadExtraState::Deconstructor(state)) => {
                state.draw(block, world, building, regions, draw, renderer, delta)
            }
            (Self::MassDriver(block), PayloadExtraState::MassDriver(state)) => {
                state.draw(block, world, building, regions, draw, renderer)
            }
            (Self::Source(block), PayloadExtraState::Source(state)) => {
                state.draw(block, world.resolve_block(&building.block), building, regions, draw, renderer)
            }
            _ => unreachable!("payload definition owns its concrete subclass state"),
        }
    }
    pub fn update_ref(
        definition: &Definition<PayloadDefinition>,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        detached: Option<&mut Unit>,
    ) -> Result<Vec<PayloadExtraEvent>, PayloadRuntimeError> {
        let kind = {
            let guard = definition.borrow();
            let PayloadDefinition::Extra(config) = &*guard else { unreachable!() };
            match config { Self::Source(_) => 0, Self::Deconstructor(_) => 1, Self::MassDriver(_) => 2 }
        };
        match kind {
            0 => { update_source(definition, world, units, combat, frame, receiver, delta, detached)?; Ok(Vec::new()) }
            1 => update_deconstructor(definition, world, units, combat, frame, receiver, delta, detached),
            _ => update_driver(definition, world, units, combat, frame, receiver, delta, detached),
        }
    }
}

fn driver_config(definition: &Definition<PayloadDefinition>) -> Ref<'_, PayloadMassDriver> {
    Ref::map(definition.borrow(), |definition| {
        let PayloadDefinition::Extra(PayloadExtraDefinition::MassDriver(config)) = definition else { unreachable!() };
        config
    })
}
fn deconstructor_config(definition: &Definition<PayloadDefinition>) -> Ref<'_, PayloadDeconstructor> {
    Ref::map(definition.borrow(), |definition| {
        let PayloadDefinition::Extra(PayloadExtraDefinition::Deconstructor(config)) = definition else { unreachable!() };
        config
    })
}
fn source_config(definition: &Definition<PayloadDefinition>) -> Ref<'_, PayloadSource> {
    Ref::map(definition.borrow(), |definition| {
        let PayloadDefinition::Extra(PayloadExtraDefinition::Source(config)) = definition else { unreachable!() };
        config
    })
}

fn update_driver(
    definition: &Definition<PayloadDefinition>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
    mut detached: Option<&mut Unit>,
) -> Result<Vec<PayloadExtraEvent>, PayloadRuntimeError> {
    let mut events = Vec::new();
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let (x, y, position, block_id, edelta, scaled_delta) = (
        building.x,
        building.y,
        building.tile,
        building.block.clone(),
        building.edelta(delta),
        building.delta(delta),
    );
    let link = driver(world, units, receiver, detached.as_deref())
        .link_valid(world, building, &driver_config(definition))
        .map(|id| world.buildings[&id].object_ref());
    let payload_size = driver(world, units, receiver, detached.as_deref())
        .base
        .payload
        .as_ref()
        .map(|payload| payload.size(&world.blocks));
    let receive_from = with_driver(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            if !state.charging {
                state.charge = (state.charge - delta * 10.0).max(0.0);
            }
            state.current_size =
                Mathf::lerp_delta(state.current_size, state.target_size, 0.05, delta);
            state.target_size = payload_size.unwrap_or(driver_config(definition).grab_width * 2.0);
            let was_positive = state.effect_delay_timer > 0.0;
            state.effect_delay_timer -= delta;
            if state.effect_delay_timer <= 0.0 && was_positive {
                state.last_other.clone()
            } else {
                None
            }
        },
    );
    if let Some(other) = receive_from {
        let rotation = driver(world, units, &other, detached.as_deref()).turret_rotation;
        let (cx, cy) = (
            Angles::trnsx(rotation, driver_config(definition).length),
            Angles::trnsy(rotation, driver_config(definition).length),
        );
        let rotation = driver(world, units, receiver, detached.as_deref()).turret_rotation;
        let effect = driver_config(definition).receive_effect.clone();
        frame.emit_plain_effect(
            &world.timers, &effect, x - cx / 2.0, y - cy / 2.0, rotation, Color::WHITE,
        );
        with_driver(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| state.reload_counter = 1.0,
        );
        events.push(PayloadExtraEvent::Driver(PayloadDriverEvent::Shake {
            x,
            y,
            intensity: driver_config(definition).shake,
            duration: driver_config(definition).shake,
        }));
        let sound = driver_config(definition).receive_sound.clone();
        let pitch = 1.0 + world.rng.range(0.2);
        let volume = driver_config(definition).shoot_sound_volume;
        frame.services.sound_at(&mut world.rng, &sound, x, y, pitch, volume);
    }
    let link_position = link
        .as_ref()
        .map(|reference| resolve_payload_build(world, units, reference, detached.as_deref()).tile);
    with_driver(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            state.charging = false;
            if let Some(position) = link_position {
                state.link = position;
            }
            state.reload_counter = (state.reload_counter - edelta / driver_config(definition).reload).max(0.0);
        },
    );
    if let Some(current) = driver(world, units, receiver, detached.as_deref())
        .current_shooter()
        .cloned()
    {
        let other = resolve_payload_build(world, units, &current, detached.as_deref());
        let valid = !other.dead
            && world
                .build_at(other.tile)
                .is_some_and(|present| present.object_ref() == current)
            && other.efficiency > 0.0
            && other.block == block_id
            && driver(world, units, &current, detached.as_deref()).link == position
            && (other.x - x).powi(2) + (other.y - y).powi(2) <= driver_config(definition).range * driver_config(definition).range;
        if !valid {
            with_driver(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |_, state| {
                    state.waiting_shooters.pop_front();
                },
            );
        }
    }
    let move_out = with_driver(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            if state.state == PayloadDriverState::Idle {
                if !state.waiting_shooters.is_empty() && state.base.payload.is_none() {
                    state.state = PayloadDriverState::Accepting;
                } else if link.is_some() {
                    state.state = PayloadDriverState::Shooting;
                }
            }
            if matches!(
                state.state,
                PayloadDriverState::Idle | PayloadDriverState::Accepting
            ) && state.base.payload.is_some()
            {
                if state.loaded {
                    state.pay_length -= driver_config(definition).payload.payload_speed * scaled_delta;
                    if state.pay_length <= 0.0 {
                        state.loaded = false;
                        state.base.pay_vector = Vec2::ZERO;
                        state.base.pay_rotation = Angles::move_toward(
                            state.base.pay_rotation,
                            state.turret_rotation + 180.0,
                            driver_config(definition).payload.payload_rotate_speed * scaled_delta,
                        );
                    }
                } else if state.effect_delay_timer <= 0.0 {
                    return true;
                }
            }
            false
        },
    );
    if move_out {
        PayloadRuntime::move_out_ref(
            world,
            units,
            combat,
            frame,
            receiver,
            definition,
            delta,
            detached.as_deref_mut(),
        )?;
    }
    // moveOutPayload can synchronously dispatch listeners that relocate or mutate this object.
    let building = resolve_payload_build(world, units, receiver, detached.as_deref());
    let (x, y, efficiency, edelta, scaled_delta) = (
        building.x,
        building.y,
        building.efficiency,
        building.edelta(delta),
        building.delta(delta),
    );
    if efficiency <= 0.0 {
        return Ok(events);
    }
    match driver(world, units, receiver, detached.as_deref()).state {
        PayloadDriverState::Idle => {}
        PayloadDriverState::Accepting => {
            let current = driver(world, units, receiver, detached.as_deref())
                .current_shooter()
                .cloned();
            if current.is_none()
                || driver(world, units, receiver, detached.as_deref())
                    .base
                    .payload
                    .is_some()
            {
                with_driver(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |_, state| state.state = PayloadDriverState::Idle,
                );
                return Ok(events);
            }
            let current = current.unwrap();
            let shooter = resolve_payload_build(world, units, &current, detached.as_deref());
            let target = Angles::angle_between(x, y, shooter.x, shooter.y);
            let size = driver(world, units, &current, detached.as_deref())
                .base
                .payload
                .as_ref()
                .map(|payload| payload.size(&world.blocks));
            let size = if size.is_some() {
                match &driver(world, units, receiver, detached.as_deref()).rec_payload {
                    Some(reference) => {
                        Some(reference_size(reference, world, units, detached.as_deref()))
                    }
                    None => size,
                }
            } else {
                None
            };
            with_driver(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |_, state| {
                    if let Some(size) = size {
                        state.target_size = size;
                    }
                    state.turret_rotation = Angles::move_toward(
                        state.turret_rotation,
                        target,
                        driver_config(definition).rotate_speed * efficiency,
                    );
                },
            );
        }
        PayloadDriverState::Shooting => {
            let state = driver(world, units, receiver, detached.as_deref());
            if link.is_none()
                || (!state.waiting_shooters.is_empty() && state.base.payload.is_none())
            {
                with_driver(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |_, state| state.state = PayloadDriverState::Idle,
                );
                return Ok(events);
            }
            let link = link.unwrap();
            let target = resolve_payload_build(world, units, &link, detached.as_deref());
            let target_rotation = Angles::angle_between(x, y, target.x, target.y);
            let moved_out = with_driver_base(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |base, building, state| {
                    state.base.pay_rotation = Angles::move_toward(
                        state.base.pay_rotation,
                        state.turret_rotation,
                        driver_config(definition).payload.payload_rotate_speed * scaled_delta,
                    );
                    if state.loaded {
                        let length = driver_config(definition).length - state.reload_counter * driver_config(definition).knockback;
                        state.pay_length += driver_config(definition).payload.payload_speed * scaled_delta;
                        if state.pay_length >= length {
                            state.pay_length = length;
                            return true;
                        }
                    } else if state
                        .base
                        .move_in_payload(building, base, &driver_config(definition).payload, delta, true)
                    {
                        state.pay_length = 0.0;
                        state.loaded = true;
                    }
                    false
                },
            );
            if moved_out
                && driver(world, units, receiver, detached.as_deref())
                    .base
                    .payload
                    .is_some()
                && driver(world, units, &link, detached.as_deref())
                    .base
                    .payload
                    .is_none()
            {
                with_driver(world, units, &link, detached.as_deref_mut(), |_, state| {
                    if !state.waiting_shooters.contains(receiver) {
                        state.waiting_shooters.push_back(receiver.clone());
                    }
                });
                if driver(world, units, receiver, detached.as_deref()).reload_counter <= 0.0 {
                    with_driver(
                        world,
                        units,
                        receiver,
                        detached.as_deref_mut(),
                        |_, state| {
                            state.turret_rotation = Angles::move_toward(
                                state.turret_rotation,
                                target_rotation,
                                driver_config(definition).rotate_speed * efficiency,
                            )
                        },
                    );
                    let state = driver(world, units, receiver, detached.as_deref());
                    let other = driver(world, units, &link, detached.as_deref());
                    if other.current_shooter() == Some(receiver)
                        && other.state == PayloadDriverState::Accepting
                        && other.reload_counter <= 0.0
                        && Angles::within(state.turret_rotation, target_rotation, 1.0)
                        && Angles::within(other.turret_rotation, target_rotation + 180.0, 1.0)
                    {
                        let fire = with_driver(
                            world,
                            units,
                            receiver,
                            detached.as_deref_mut(),
                            |_, state| {
                                state.charge += edelta;
                                state.charging = true;
                                state.charge >= driver_config(definition).charge_time
                            },
                        );
                        if fire {
                            fire_driver(
                                definition,
                                world,
                                units,
                                frame,
                                receiver,
                                &link,
                                &mut events,
                                detached.as_deref_mut(),
                            )?;
                        }
                    }
                }
            }
        }
    }
    Ok(events)
}

fn reference_size(
    reference: &PayloadDriverReference,
    world: &World,
    units: &UnitWorld,
    detached: Option<&Unit>,
) -> f32 {
    match reference {
        PayloadDriverReference::Build(reference) => {
            let build = resolve_payload_build(world, units, reference, detached);
            world.resolve_block(&build.block).size as f32 * TILE_SIZE
        }
        PayloadDriverReference::Unit(reference) => {
            crate::entities::unit_ref::resolve_parts(
                &units.units,
                &units.block_units,
                &units.retired_units,
                &world.payloads.states,
                &world.retired_buildings,
                reference,
                detached,
            )
            .hit_size
        }
    }
}
fn fire_driver(
    definition: &Definition<PayloadDefinition>,
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    target: &BuildingRef,
    events: &mut Vec<PayloadExtraEvent>,
    mut detached: Option<&mut Unit>,
) -> Result<(), PayloadRuntimeError> {
    let source = resolve_payload_build(world, units, receiver, detached.as_deref());
    let (x, y) = (source.x, source.y);
    let rotation = driver(world, units, receiver, detached.as_deref()).turret_rotation;
    let (cx, cy) = (
        Angles::trnsx(rotation, driver_config(definition).length),
        Angles::trnsy(rotation, driver_config(definition).length),
    );
    let effect = driver_config(definition).shoot_effect.clone();
    frame.emit_plain_effect(
        &world.timers, &effect, x + cx, y + cy, rotation, Color::WHITE,
    );
    let effect = driver_config(definition).smoke_effect.clone();
    frame.emit_plain_effect(&world.timers, &effect, x, y, rotation, Color::WHITE);
    events.push(PayloadExtraEvent::Driver(PayloadDriverEvent::Shake {
        x,
        y,
        intensity: driver_config(definition).shake,
        duration: driver_config(definition).shake,
    }));
    let sound = driver_config(definition).shoot_sound.clone();
    let pitch = world.rng.random(0.9, 1.1);
    let volume = driver_config(definition).shoot_sound_volume;
    frame.services.sound_at(&mut world.rng, &sound, x, y, pitch, volume);
    let (reference, unit_overlay) = match driver(world, units, receiver, detached.as_deref())
        .base
        .payload
        .as_ref()
        .unwrap()
    {
        Payload::Unit(payload) => (
            PayloadDriverReference::Unit(payload.unit.unit_ref()),
            Some(payload.overlay.clone()),
        ),
        Payload::Build(payload) => (
            PayloadDriverReference::Build(payload.build.object_ref()),
            None,
        ),
    };
    let other = resolve_payload_build(world, units, target, detached.as_deref());
    let data = std::rc::Rc::new(PayloadMassDriverData {
        x: x + cx,
        y: y + cy,
        ox: other.x - cx,
        oy: other.y - cy,
        payload: reference.clone(),
        unit_overlay,
    });
    let effect = driver_config(definition).transfer_effect.clone();
    frame.emit_effect_data(
        &world.timers,
        &effect,
        x + cx,
        y + cy,
        rotation,
        Color::WHITE,
        Some(data),
        None,
        None,
    );
    let transfer_lifetime = frame.effects.find(&effect).unwrap().lifetime;
    with_driver(world, units, target, detached.as_deref_mut(), |_, state| {
        state.rec_payload = Some(reference);
        state.effect_delay_timer = transfer_lifetime;
    });
    let payload = with_driver(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| state.base.payload.take().unwrap(),
    );
    world.handle_payload_ref(target, receiver, payload, units, detached.as_deref_mut())?;
    with_driver(
        world,
        units,
        target,
        detached.as_deref_mut(),
        |building, state| {
            state.last_other = Some(receiver.clone());
            state.base.pay_vector = Vec2::new(-cx, -cy);
            state.base.pay_rotation = rotation;
            state.pay_length = driver_config(definition).length;
            state.loaded = true;
            state.update_payload(building);
            state.rec_payload = None;
            if state.current_shooter() == Some(receiver) {
                state.waiting_shooters.pop_front();
            }
            state.state = PayloadDriverState::Idle;
        },
    );
    with_driver(world, units, receiver, detached, |_, state| {
        state.pay_length = 0.0;
        state.loaded = false;
        state.state = PayloadDriverState::Idle;
        state.reload_counter = 1.0;
    });
    Ok(())
}

impl PayloadExtraState {
    pub fn base(&self) -> &PayloadBlockState {
        match self {
            Self::Deconstructor(state) => &state.base,
            Self::MassDriver(state) => &state.base,
            Self::Source(state) => &state.base,
        }
    }
    pub fn base_mut(&mut self) -> &mut PayloadBlockState {
        match self {
            Self::Deconstructor(state) => &mut state.base,
            Self::MassDriver(state) => &mut state.base,
            Self::Source(state) => &mut state.base,
        }
    }
    pub fn payload_in_slot(&self, slot: PayloadSlot) -> Option<&Payload> {
        match slot {
            PayloadSlot::Main => self.base().payload.as_ref(),
            PayloadSlot::Deconstructing => match self {
                Self::Deconstructor(state) => state.deconstructing.as_ref(),
                _ => None,
            },
        }
    }
    pub fn payload_in_slot_mut(&mut self, slot: PayloadSlot) -> Option<&mut Payload> {
        match slot {
            PayloadSlot::Main => self.base_mut().payload.as_mut(),
            PayloadSlot::Deconstructing => match self {
                Self::Deconstructor(state) => state.deconstructing.as_mut(),
                _ => None,
            },
        }
    }
    pub fn take_slot(&mut self, slot: PayloadSlot) -> Option<Payload> {
        match slot {
            PayloadSlot::Main => self.base_mut().payload.take(),
            PayloadSlot::Deconstructing => match self {
                Self::Deconstructor(state) => state.deconstructing.take(),
                _ => None,
            },
        }
    }
    pub fn put_slot(&mut self, slot: PayloadSlot, payload: Payload) {
        match slot {
            PayloadSlot::Main => self.base_mut().payload = Some(payload),
            PayloadSlot::Deconstructing => {
                let Self::Deconstructor(state) = self else {
                    unreachable!("only deconstructors own a deconstructing slot")
                };
                state.deconstructing = Some(payload);
            }
        }
    }
    pub fn write_extra(
        &self,
        output: &mut dyn Write,
        write_payload: &mut dyn FnMut(&mut dyn Write, Option<&Payload>) -> io::Result<()>,
    ) -> io::Result<()> {
        match self {
            Self::Deconstructor(state) => state.write_extra(output, write_payload),
            Self::MassDriver(state) => state.write_extra(output),
            Self::Source(state) => state.write_extra(output),
        }
    }
    pub fn read_extra_in_place(
        input: &mut dyn Read,
        revision: i8,
        context: &mut impl super::state_io::PayloadStateReadContext,
    ) -> io::Result<()> {
        use super::state_io::{read_command_position, read_f32, read_i16, read_i32, read_i8};
        enum ReadKind { Deconstructor, MassDriver, Source }
        let kind = context.with_state(|state| match read_extra_state(state) {
            Self::Deconstructor(_) => ReadKind::Deconstructor,
            Self::MassDriver(_) => ReadKind::MassDriver,
            Self::Source(_) => ReadKind::Source,
        });
        match kind {
            ReadKind::Deconstructor => {
                let progress = read_f32(input)?;
                context.with_state(|state| {
                    let Self::Deconstructor(state) = read_extra_state(state) else { unreachable!() };
                    state.progress = progress;
                });
                let length = read_i16(input)?;
                if length > 0 {
                    context.with_state(|state| {
                        let Self::Deconstructor(state) = read_extra_state(state) else { unreachable!() };
                        state.accum = Some(vec![0.0; length as usize]);
                    });
                    for index in 0..length as usize {
                        let amount = read_f32(input)?;
                        context.with_state(|state| {
                            let Self::Deconstructor(state) = read_extra_state(state) else { unreachable!() };
                            state.accum.as_mut().unwrap()[index] = amount;
                        });
                    }
                }
                let payload = context.read_payload(input)?;
                context.with_state(|state| {
                    let Self::Deconstructor(state) = read_extra_state(state) else { unreachable!() };
                    state.deconstructing = payload;
                });
            }
            ReadKind::MassDriver => {
                let link = read_i32(input)?;
                context.with_state(|state| {
                    let Self::MassDriver(state) = read_extra_state(state) else { unreachable!() };
                    state.link = link;
                });
                let rotation = read_f32(input)?;
                context.with_state(|state| {
                    let Self::MassDriver(state) = read_extra_state(state) else { unreachable!() };
                    state.turret_rotation = rotation;
                });
                let driver_state = match read_i8(input)? {
                    0 => PayloadDriverState::Idle,
                    1 => PayloadDriverState::Accepting,
                    2 => PayloadDriverState::Shooting,
                    _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "invalid payload driver state")),
                };
                context.with_state(|state| {
                    let Self::MassDriver(state) = read_extra_state(state) else { unreachable!() };
                    state.state = driver_state;
                });
                if revision >= 1 {
                    let reload = read_f32(input)?;
                    context.with_state(|state| {
                        let Self::MassDriver(state) = read_extra_state(state) else { unreachable!() };
                        state.reload_counter = reload;
                    });
                    let charge = read_f32(input)?;
                    context.with_state(|state| {
                        let Self::MassDriver(state) = read_extra_state(state) else { unreachable!() };
                        state.charge = charge;
                    });
                    let loaded = read_i8(input)? != 0;
                    context.with_state(|state| {
                        let Self::MassDriver(state) = read_extra_state(state) else { unreachable!() };
                        state.loaded = loaded;
                    });
                    let charging = read_i8(input)? != 0;
                    context.with_state(|state| {
                        let Self::MassDriver(state) = read_extra_state(state) else { unreachable!() };
                        state.charging = charging;
                    });
                }
            }
            ReadKind::Source => {
                let id = read_i16(input)?;
                let unit = if id == -1 {
                    None
                } else {
                    context.map_content(ContentType::Unit, id).map(|content| match content {
                        PayloadContent::Unit(id) => id,
                        _ => unreachable!("unit decoder returns its original content kind"),
                    })
                };
                context.with_state(|state| {
                    let Self::Source(state) = read_extra_state(state) else { unreachable!() };
                    state.unit = unit;
                });
                let id = read_i16(input)?;
                let block = if id == -1 {
                    None
                } else {
                    context.map_content(ContentType::Block, id).map(|content| match content {
                        PayloadContent::Block(reference) => reference,
                        _ => unreachable!("block decoder binds a canonical Block reference"),
                    })
                };
                context.with_state(|state| {
                    let Self::Source(state) = read_extra_state(state) else { unreachable!() };
                    state.config_block = block;
                });
                if revision >= 1 {
                    let position = read_command_position(input)?;
                    context.with_state(|state| {
                        let Self::Source(state) = read_extra_state(state) else { unreachable!() };
                        state.command_position = position;
                    });
                }
            }
        }
        Ok(())
    }
    pub fn config(&self, building: &Building) -> Option<PayloadExtraConfig> {
        match self {
            Self::Source(state) => Some(PayloadExtraConfig::Content(state.config())),
            Self::MassDriver(state) => {
                let (x, y) = state.config(building);
                Some(PayloadExtraConfig::Relative(x, y))
            }
            Self::Deconstructor(_) => None,
        }
    }
    pub fn sense_content(&self, content: &PayloadContent) -> Option<f64> {
        match self {
            Self::Deconstructor(state) => state.sense_content(content),
            _ => None,
        }
    }
    pub fn progress(&self, definition: &PayloadExtraDefinition) -> Option<f32> {
        match (self, definition) {
            (Self::Deconstructor(state), _) => Some(state.progress),
            (Self::MassDriver(state), PayloadExtraDefinition::MassDriver(block)) => {
                Some(state.progress(block))
            }
            _ => None,
        }
    }
    pub fn command_position(&self) -> Option<CommandPositionRef> {
        match self {
            Self::Source(state) => state.command_position.clone(),
            _ => None,
        }
    }
    pub fn on_command(&mut self, position: &CommandPositionRef) {
        if let Self::Source(state) = self {
            state.on_command(position);
        }
    }
}

fn read_extra_state(state: &mut PayloadState) -> &mut PayloadExtraState {
    let PayloadState::Extra(state) = state else { unreachable!() };
    state
}
fn extra<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&'a Unit>,
) -> &'a PayloadExtraState {
    let PayloadState::Extra(state) = payload_state(world, units, receiver, detached) else {
        unreachable!("extra payload subclass owns its registered state")
    };
    state
}
fn with_extra<R>(
    world: &mut World,
    units: &mut UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&mut Unit>,
    action: impl FnOnce(&mut Building, &mut PayloadExtraState) -> R,
) -> R {
    with_payload_state(world, units, receiver, detached, |building, state| {
        let PayloadState::Extra(state) = state else {
            unreachable!("extra payload subclass owns its registered state")
        };
        action(building, state)
    })
}
fn with_extra_base<R>(
    world: &mut World, units: &mut UnitWorld, receiver: &BuildingRef, detached: Option<&mut Unit>,
    action: impl FnOnce(&Block, &mut Building, &mut PayloadExtraState) -> R,
) -> R {
    with_payload_state_base(world, units, receiver, detached, |base, building, state| {
        let PayloadState::Extra(state) = state else { unreachable!() };
        action(base, building, state)
    })
}
fn with_driver_base<R>(
    world: &mut World, units: &mut UnitWorld, receiver: &BuildingRef, detached: Option<&mut Unit>,
    action: impl FnOnce(&Block, &mut Building, &mut PayloadDriverStateData) -> R,
) -> R {
    with_extra_base(world, units, receiver, detached, |base, building, state| {
        let PayloadExtraState::MassDriver(state) = state else { unreachable!() };
        action(base, building, state)
    })
}
fn driver<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&'a Unit>,
) -> &'a PayloadDriverStateData {
    let PayloadExtraState::MassDriver(state) = extra(world, units, receiver, detached) else {
        unreachable!("mass driver operation requires mass driver state")
    };
    state
}
fn with_driver<R>(
    world: &mut World,
    units: &mut UnitWorld,
    receiver: &BuildingRef,
    detached: Option<&mut Unit>,
    action: impl FnOnce(&mut Building, &mut PayloadDriverStateData) -> R,
) -> R {
    with_extra(world, units, receiver, detached, |building, state| {
        let PayloadExtraState::MassDriver(state) = state else {
            unreachable!("mass driver operation requires mass driver state")
        };
        action(building, state)
    })
}
fn runtime_error(block: ContentId, error: impl std::fmt::Display) -> PayloadRuntimeError {
    PayloadRuntimeError::Event {
        block,
        error: error.to_string(),
    }
}

fn update_deconstructor(
    definition: &Definition<PayloadDefinition>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
    mut detached: Option<&mut Unit>,
) -> Result<Vec<PayloadExtraEvent>, PayloadRuntimeError> {
    if resolve_payload_build(world, units, receiver, detached.as_deref())
        .items
        .as_ref()
        .unwrap()
        .total()
        > 0
    {
        let mut dumped = 0;
        while dumped < deconstructor_config(definition).dump_rate {
            crate::world::blocks::distribution::transfer_refs::dump_accumulate_ref(
                world,
                combat,
                &mut UnitCombatAccess::new(units),
                frame,
                receiver,
                None,
                delta,
                detached.as_deref_mut(),
                None,
            )
            .map_err(|error| runtime_error(definition.content_ref().id(), error))?;
            dumped += 1;
        }
    }

    let deconstructing = with_extra_base(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |base, building, state| {
            let PayloadExtraState::Deconstructor(state) = state else {
                unreachable!()
            };
            if state.deconstructing.is_none() {
                state.progress = 0.0;
            }
            state.base.pay_rotation = Angles::move_toward(
                state.base.pay_rotation,
                90.0,
                deconstructor_config(definition).payload.payload_rotate_speed * building.edelta(delta),
            );
            state.deconstructing.is_some()
        },
    );
    if !deconstructing {
        let arrived = with_extra_base(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |base, building, state| {
                let PayloadExtraState::Deconstructor(state) = state else {
                    unreachable!()
                };
                state
                    .base
                    .move_in_payload(building, base, &deconstructor_config(definition).payload, delta, false)
                    && state.base.payload.is_some()
            },
        );
        if arrived {
            let requirements = extra(world, units, receiver, detached.as_deref())
                .base()
                .payload
                .as_ref()
                .unwrap()
                .requirements(world, &RuntimeUnitRequirements { world, units })
                .len();
            with_extra_base(world, units, receiver, detached, |_, _, state| {
                let PayloadExtraState::Deconstructor(state) = state else {
                    unreachable!()
                };
                state.accum = Some(vec![0.0; requirements]);
                state.deconstructing = state.base.payload.take();
                state.progress = 0.0;
            });
        }
        return Ok(Vec::new());
    }
    let PayloadExtraState::Deconstructor(state) =
        extra(world, units, receiver, detached.as_deref())
    else {
        unreachable!()
    };
    let payload = state.deconstructing.as_ref().unwrap();
    let source = RuntimeUnitRequirements { world, units };
    let requirements = payload.requirements(world, &source).to_vec();
    let build_time = payload.build_time(world, &source);
    let can_progress = with_extra_base(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |base, building, state| {
            let PayloadExtraState::Deconstructor(state) = state else {
                unreachable!()
            };
            if state
                .accum
                .as_ref()
                .is_none_or(|accum| accum.len() != requirements.len())
            {
                state.accum = Some(vec![0.0; requirements.len()]);
            }
            requirements.iter().all(|item| {
                building.items.as_ref().unwrap().get(item.item) < base.item_capacity
            })
        },
    );
    if can_progress {
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let PayloadExtraState::Deconstructor(state) =
            extra(world, units, receiver, detached.as_deref())
        else {
            unreachable!()
        };
        let base = world.resolve_block(definition.content_ref());
        let shift = building.edelta(delta) * deconstructor_config(definition).deconstruct_speed / build_time;
        let real_shift = shift.min(1.0 - state.progress);
        let deposit = if state.progress == 0.0 && shift > 0.0 {
            match state.deconstructing.as_ref().unwrap() {
                Payload::Build(payload) => payload
                    .build
                    .liquids
                    .as_ref()
                    .filter(|liquids| liquids.current_amount() > 0.0)
                    .map(|liquids| {
                        (
                            liquids.current(),
                            liquids.current_amount()
                                / (base.size * base.size) as f32
                                * 2.0,
                            building.tile_x(),
                            building.tile_y(),
                        )
                    }),
                Payload::Unit(_) => None,
            }
        } else {
            None
        };
        if let Some((liquid, amount, tx, ty)) = deposit {
            for dx in 0..world.resolve_block(definition.content_ref()).size {
                for dy in 0..world.resolve_block(definition.content_ref()).size {
                    if let Some(position) = world
                        .tile(
                            tx + dx + world.resolve_block(definition.content_ref()).size_offset,
                            ty + dy + world.resolve_block(definition.content_ref()).size_offset,
                        )
                        .map(|tile| tile.pos())
                    {
                        let context = PuddleContext::from_state(
                            frame.state,
                            delta,
                            frame.services.net.client(),
                            frame.services.headless,
                        );
                        Puddles::deposit(
                            world,
                            combat,
                            &mut UnitCombatAccess::new(units),
                            frame,
                            position,
                            position,
                            liquid,
                            amount,
                            true,
                            false,
                            context,
                            detached.as_deref_mut(),
                        )
                        .map_err(|error| runtime_error(definition.content_ref().id(), error))?;
                    }
                }
            }
        }
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let PayloadExtraState::Deconstructor(state) =
            extra(world, units, receiver, detached.as_deref())
        else {
            unreachable!()
        };
        let multiplier = match state.deconstructing.as_ref().unwrap() {
            Payload::Build(_) => frame.state.rules.build_cost_multiplier,
            Payload::Unit(_) => frame.state.rules.unit_cost(building.team),
        };
        with_extra_base(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |base, building, state| {
                let PayloadExtraState::Deconstructor(state) = state else {
                    unreachable!()
                };
                state.progress += shift;
                state.time += building.edelta(delta);
                for (value, requirement) in
                    state.accum.as_mut().unwrap().iter_mut().zip(&requirements)
                {
                    *value += requirement.amount as f32 * multiplier * real_shift;
                }
            },
        );
    }
    let completed = with_extra_base(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |base, building, state| {
            let PayloadExtraState::Deconstructor(state) = state else {
                unreachable!()
            };
            state.speed_scale = Mathf::lerp_delta(
                state.speed_scale,
                if can_progress { 1.0 } else { 0.0 },
                0.1,
                delta,
            );
            let items = building.items.as_mut().unwrap();
            for (value, requirement) in state.accum.as_mut().unwrap().iter_mut().zip(&requirements)
            {
                let taken = (*value as i32)
                    .min(base.item_capacity - items.get(requirement.item));
                if taken > 0 {
                    items.add(requirement.item, taken);
                    *value -= taken as f32;
                }
            }
            if state.progress >= 1.0 {
                for (value, requirement) in
                    state.accum.as_mut().unwrap().iter_mut().zip(&requirements)
                {
                    if (*value - 1.0).abs() <= 0.0001 {
                        if items.total() < base.item_capacity {
                            items.add(requirement.item, 1);
                            *value = 0.0;
                        } else {
                            return false;
                        }
                    }
                }
                true
            } else {
                false
            }
        },
    );
    if completed {
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let PayloadExtraState::Deconstructor(state) =
            extra(world, units, receiver, detached.as_deref())
        else {
            unreachable!()
        };
        frame.emit_plain_effect(
            &world.timers,
            "breakBlock",
            building.x,
            building.y,
            state.deconstructing.as_ref().unwrap().size(&world.blocks) / TILE_SIZE,
            Color::WHITE,
        );
        let payload = with_extra_base(world, units, receiver, detached, |_, _, state| {
            let PayloadExtraState::Deconstructor(state) = state else {
                unreachable!()
            };
            state.accum = None;
            state.deconstructing.take().unwrap()
        });
        units.retire_payload(world, payload);
        Ok(Vec::new())
    } else {
        Ok(Vec::new())
    }
}

fn update_source(
    definition: &Definition<PayloadDefinition>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    delta: f32,
    mut detached: Option<&mut Unit>,
) -> Result<(), PayloadRuntimeError> {
    let empty = extra(world, units, receiver, detached.as_deref())
        .base()
        .payload
        .is_none();
    if empty {
        let (unit_type, config_block) = with_extra(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |_, state| {
                let PayloadExtraState::Source(state) = state else {
                    unreachable!()
                };
                state.scale = 0.0;
                (state.unit.clone(), state.config_block.clone())
            },
        );
        let building = resolve_payload_build(world, units, receiver, detached.as_deref());
        let team = building.team;
        if let Some(unit_type) = unit_type {
            let mut payload = crate::world::blocks::units::runtime::create_unit_payload_base(
                world,
                units,
                &frame.state.rules,
                definition.content_ref().id(),
                &unit_type,
                team,
            )?;
            // PayloadSource reads its current commandPos after UnitType.create.
            // The handle remains the same object shared with other commanded buildings.
            let command_position = extra(world, units, receiver, detached.as_deref())
                .command_position();
            if let (Some(position), Some(controller)) =
                (command_position, payload.controller_state.as_mut())
            {
                if let ControllerState::Command(ai) = controller.as_mut() {
                    // CommandAI.commandPosition makes its own Vec2 copy here.
                    let position = *position.borrow();
                    ai.command_position_forwarded_world(
                        position,
                        &payload.unit,
                        world,
                        &world.unit_commands,
                    );
                }
            }
            let reference = payload.unit.unit_ref();
            with_extra(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |_, state| state.base_mut().payload = Some(Payload::Unit(payload)),
            );
            let mut event = UnitCreateEvent::new(reference, Some(receiver.clone()), None);
            frame
                .fire_event(world, units, &mut event, detached.as_deref_mut(), None)
                .map_err(|error| runtime_error(definition.content_ref().id(), error))?;
        } else if let Some(content) = config_block {
            let graph_id = if world.resolve_block(&content).has_power {
                let graph = crate::world::blocks::power::PowerGraph::new();
                let id = graph.id();
                world.logistics.graphs.insert(id, graph);
                id
            } else {
                0
            };
            let mut payload = BuildPayload::new(
                world.resolve_block(&content),
                team,
                (world.item_count, world.liquid_count),
                graph_id,
                world.empty_tile_ref(),
            );
            payload.initialize_state(world, units);
            with_extra(
                world,
                units,
                receiver,
                detached.as_deref_mut(),
                |_, state| state.base_mut().payload = Some(Payload::Build(payload)),
            );
        }
        // The synchronous event may have moved the source into a carried owner.
        with_extra(
            world,
            units,
            receiver,
            detached.as_deref_mut(),
            |building, state| {
                state.base_mut().pay_vector = Vec2::ZERO;
                state.base_mut().pay_rotation = building.rotation as f32 * 90.0;
            },
        );
    }
    with_extra(
        world,
        units,
        receiver,
        detached.as_deref_mut(),
        |_, state| {
            let PayloadExtraState::Source(state) = state else {
                unreachable!()
            };
            state.scale = Mathf::lerp_delta(state.scale, 1.0, 0.1, delta);
        },
    );
    PayloadRuntime::move_out_ref(
        world,
        units,
        combat,
        frame,
        receiver,
        definition,
        delta,
        detached,
    )
}

impl PayloadExtraDefinition {
    pub fn configure_ref(
        definition: &Definition<PayloadDefinition>,
        world: &mut World,
        units: &mut UnitWorld,
        receiver: &BuildingRef,
        config: PayloadExtraConfig,
        selection: &PayloadSourceSelection<'_>,
        mut detached: Option<&mut Unit>,
    ) -> bool {
        let kind = {
            let guard = definition.borrow();
            let PayloadDefinition::Extra(config) = &*guard else { unreachable!() };
            match config { Self::Source(_) => 0, Self::MassDriver(_) => 1, Self::Deconstructor(_) => 2 }
        };
        match kind {
            0 => {
                let accepted = {
                    let guard = source_config(definition);
                    let source = &*guard;
                    let base = world.resolve_block(definition.content_ref());
                    match &config {
                    PayloadExtraConfig::Content(Some(PayloadContent::Block(reference))) => source.can_produce_block(base, world.resolve_block(reference), selection),
                    PayloadExtraConfig::Content(Some(PayloadContent::Unit(id))) => source.can_produce_unit(units.resolve_unit_type(id), selection.rules),
                    PayloadExtraConfig::Content(None) | PayloadExtraConfig::Clear => true,
                    _ => false,
                    }
                };
                if !accepted {
                    return false;
                }
                let discarded = with_extra(
                    world,
                    units,
                    receiver,
                    detached.as_deref_mut(),
                    |_, state| {
                        let PayloadExtraState::Source(state) = state else {
                            unreachable!()
                        };
                        match config {
                            PayloadExtraConfig::Content(Some(PayloadContent::Block(reference))) => {
                                if state.config_block.as_ref() == Some(&reference) {
                                    return None;
                                }
                                state.config_block = Some(reference);
                                state.unit = None;
                            }
                            PayloadExtraConfig::Content(Some(PayloadContent::Unit(id))) => {
                                if state.unit.as_ref() == Some(&id) {
                                    return None;
                                }
                                state.unit = Some(id);
                                state.config_block = None;
                            }
                            _ => {
                                state.unit = None;
                                state.config_block = None;
                            }
                        }
                        state.scale = 0.0;
                        state.base.payload.take()
                    },
                );
                if let Some(payload) = discarded {
                    units.retire_payload(world, payload);
                }
                true
            }
            1 => {
                match config {
                    PayloadExtraConfig::Packed(link) => {
                        with_driver(world, units, receiver, detached, |_, state| {
                            state.link = link
                        })
                    }
                    PayloadExtraConfig::Relative(x, y) => {
                        with_driver(world, units, receiver, detached, |building, state| {
                            state.configure_relative(building, x, y)
                        })
                    }
                    _ => return false,
                };
                true
            }
            _ => false,
        }
    }
    pub fn draw_configure(
        &self,
        state: &PayloadExtraState,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        time: f32,
        draw: &mut DrawList,
    ) {
        if let (Self::MassDriver(block), PayloadExtraState::MassDriver(state)) = (self, state) {
            state.draw_configure(block, world, units, building, time, draw);
        }
    }
    pub fn configure_tapped(
        &self,
        state: &mut PayloadExtraState,
        building: &Building,
        other: &Building,
        other_is_driver: bool,
    ) -> Option<(bool, bool)> {
        if let (Self::MassDriver(block), PayloadExtraState::MassDriver(state)) = (self, state) {
            Some(state.configure_tapped(building, other, other_is_driver, block))
        } else {
            None
        }
    }
}
