// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
// Source: core/src/mindustry/world/blocks/units/UnitBlock.java
use super::{UnitDefinition, UnitProductionEvent, UnitState, unit_assembler::payload_key};
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Angles, Vec2},
    },
    core::World,
    entities::{CombatWorld, Unit, UnitWorld},
    world::blocks::payloads::{
        Payload, PayloadContent, PayloadDefinition, PayloadRuntimeError, PayloadState,
        update::PayloadEvent,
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
        combat: &mut CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        tile: Option<crate::TilePosition>,
        delta: f32,
        detached: Option<&mut Unit>,
    ) -> Result<Option<UnitProductionEvent>, PayloadRuntimeError> {
        let Some(building) = tile.and_then(|tile| world.build_at(tile)) else {
            return Ok(None);
        };
        if !world
            .payloads
            .definitions
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    PayloadDefinition::Units(Self::Assembler(_))
                )
            })
        {
            return Ok(None);
        }
        let receiver = building.object_ref();
        super::update_ref::spawn_assembler_ref(
            world, units, combat, frame, &receiver, delta, detached,
        )
        .map(Some)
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
        let Some(PayloadState::Units(
            state @ (UnitState::Block(_) | UnitState::Factory(_) | UnitState::Reconstructor(_)),
        )) = world.payloads.states.get_mut(&id)
        else {
            return;
        };
        let payload = state.base_mut().payload.take();
        state.spawned();
        if let Some(payload) = payload {
            units.retire_payload(world, payload);
        }
    }
}
pub(super) fn add_assembled(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    payload: Payload,
) -> std::io::Result<()> {
    if frame.services.net.client() {
        units.retire_payload(world, payload);
        return Ok(());
    }
    let Payload::Unit(mut payload) = payload else {
        unreachable!("assembler produces a unit");
    };
    let reference = payload.unit.unit_ref();
    let controller = payload.controller_state.take();
    units.add(
        *payload.unit,
        controller,
        &mut crate::entities::unit_creation::UnitCreateContext { world, frame },
    )?;
    if frame.services.net.server() {
        crate::net::call::unit_spawn_parts(
            frame.services.net,
            world,
            units,
            frame.state.rules.fog,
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
    building: EntityId,
    payload_owner: &crate::world::BuildingRef,
    target: Vec2,
    sound_position: Vec2,
    detached: Option<&crate::entities::Unit>,
) {
    // yeetPayload leaves the payload in its original owner until both effects
    // and the sound call finish; only the caller then clears that payload slot.
    let payload = crate::world::blocks::payloads::update::payload_state(
        world,
        units,
        payload_owner,
        detached,
    )
    .payload()
    .unwrap();
    let x = payload.x();
    let y = payload.y();
    let rotation = Angles::angle(target.x - x, target.y - y);
    frame.emit_plain_effect(
        &world.timers,
        "shootPayloadDriver",
        x,
        y,
        rotation,
        Color::WHITE,
    );
    let content = payload_key(payload);
    let item = match payload {
        Payload::Build(payload) => {
            crate::entities::effect::PayloadEffectContent::Block(payload.build.block.clone())
        }
        Payload::Unit(payload) => crate::entities::effect::PayloadEffectContent::UnitType(
            units.unit_types[&payload.unit.type_id].clone(),
        ),
    };
    frame.emit_effect_data(
        &world.timers,
        "payloadDeposit",
        payload.x(),
        payload.y(),
        rotation,
        Color::WHITE,
        Some(std::rc::Rc::new(
            crate::entities::effect::PayloadDepositData { target, item },
        )),
        None,
        None,
    );
    world
        .payloads
        .events
        .push(PayloadEvent::UnitAux(UnitAuxEvent::PayloadDeposited {
            building,
            content,
            x,
            y,
            rotation,
            target,
            pitch: 1.0 + world.rng.range(0.1),
            sound_x: sound_position.x,
            sound_y: sound_position.y,
        }));
}
