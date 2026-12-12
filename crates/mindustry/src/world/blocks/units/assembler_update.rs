// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
use super::{UnitDefinition, UnitProductionEvent, UnitState};
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Angles, Vec2},
    },
    core::World,
    entities::unit_world::UnitWorld,
    world::blocks::payloads::{
        Payload, PayloadRef, PayloadContent, PayloadDefinition, PayloadRuntimeError, PayloadState,
    },
};
#[derive(Clone, Debug)]
pub enum UnitAuxEvent {
    PayloadDeposited {
        building: EntityId,
        content: PayloadContent,
        x: f32,
        y: f32,
        rotation: f32,
        target: Vec2,
        pitch: f32,
        sound_x: f32,
        sound_y: f32,
    },
}
impl UnitDefinition {
    pub fn assembler_unit_spawned(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        tile: Option<crate::TilePosition>,
    ) -> Result<Option<UnitProductionEvent>, PayloadRuntimeError> {
        let Some(building) = tile.and_then(|tile| world.build_at(tile)) else {
            return Ok(None);
        };
        if !world.payloads.definitions.get(&building.block.object_id()).is_some_and(|definition| {
            matches!(&*definition.borrow(), PayloadDefinition::Units(Self::Assembler(_)))
        }) {
            return Ok(None);
        }
        let receiver = building.object_ref();
        super::update_ref::spawn_assembler_ref(world, units, combat, frame, &receiver, None).map(Some)
    }
    pub fn assembler_drone_spawned(
        world: &mut World,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        tile: Option<crate::TilePosition>,
        drone: EntityId,
    ) {
        let Some(building) = tile.and_then(|tile| world.build_at(tile)) else {
            return;
        };
        let (id, x, y) = (building.id, building.x, building.y);
        let Some(PayloadState::Units(UnitState::Assembler(state))) =
            world.payloads.states.get_mut(&id)
        else {
            return;
        };
        // droneSpawned creates its effect before resetting progress or queuing the ID.
        frame.emit_plain_effect(&world.timers, "spawn", x, y, 0.0, Color::WHITE);
        state.drone_spawned(drone, frame.services.net.client());
    }
    pub fn unit_block_spawned(
        world: &mut World,
        units: &mut UnitWorld,
        tile: Option<crate::TilePosition>,
    ) {
        let Some(id) = tile
            .and_then(|tile| world.build_at(tile))
            .map(|building| building.id)
        else {
            return;
        };
        if let Some(PayloadState::UnitBlock(state)) = world.payloads.states.get_mut(&id) {
            state.spawned();
            return;
        }
        let Some(PayloadState::Units(
            state @ (UnitState::Factory(_) | UnitState::Reconstructor(_)),
        )) = world.payloads.states.get_mut(&id)
        else {
            return;
        };
        state.base_mut().payload = None;
        state.spawned();
    }
}
pub(super) fn add_assembled(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    payload: PayloadRef,
) -> std::io::Result<()> {
    if frame.services.net.client() {
        return Ok(());
    }
    let reference = {
        let payload = payload.borrow();
        let Payload::Unit(payload) = &*payload else {
            unreachable!("assembler produces a unit");
        };
        payload.unit.clone()
    };
    units.add_retained(
        &reference,
        &mut crate::entities::unit_creation::UnitCreateContext { world, frame },
    )?;
    if frame.services.net.server() {
        crate::net::call::unit_spawn_parts(
            frame.services.net,
            world,
            units,
            frame.state.rules.borrow().fog,
            &reference,
            frame.services.registry,
        )?;
    }
    Ok(())
}
pub(super) fn record_deposit(
    world: &mut World,
    units: &UnitWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    _building: EntityId,
    payload_owner: &crate::world::BuildingRef,
    target: Vec2,
    sound_position: Vec2,
    detached: Option<&crate::entities::Unit>,
) {
    // yeetPayload leaves the payload in its original owner until both effects
    // and the sound call finish; only the caller then clears that payload slot.
    let payload = crate::world::blocks::payloads::update::payload_state(
        world, units, payload_owner, detached,
    )
    .payload()
    .unwrap()
    .clone();
    let x = payload.x(world, units);
    let y = payload.y(world, units);
    let rotation = Angles::angle(target.x - x, target.y - y);
    frame.emit_plain_effect(
        &world.timers,
        "shootPayloadDriver",
        x,
        y,
        rotation,
        Color::WHITE,
    );
    let item = match &*payload.borrow() {
        Payload::Build(payload) => {
            crate::entities::effect::PayloadEffectContent::Block(
                world.resolve_building_ref(units, &payload.build, None).block.clone(),
            )
        }
        Payload::Unit(payload) => {
            crate::entities::effect::PayloadEffectContent::UnitType(
                units.resolve_ref(world, &payload.unit, None).type_ref().clone(),
            )
        }
    };
    frame.emit_effect_data(
        &world.timers,
        "payloadDeposit",
        payload.x(world, units),
        payload.y(world, units),
        rotation,
        Color::WHITE,
        Some(std::rc::Rc::new(crate::entities::effect::PayloadDepositData {
            target,
            item,
        })),
        None,
        None,
    );
    let pitch = 1.0 + world.rng.range(0.1);
    frame.services.sound_at(
        &mut world.rng, "shootPayload", sound_position.x, sound_position.y, pitch, 1.0,
    );
}
