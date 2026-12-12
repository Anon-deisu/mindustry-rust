// Source: core/src/mindustry/input/InputHandler.java:request/picked/drop payload
// Source: core/src/mindustry/entities/comp/PayloadComp.java:canPickup,canDropPayload
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    EntityId,
    arc::{graphics::Color, math::{Mathf, Rect, Vec2}},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, UnitRef, UnitWorld, entity_pool::EntityHandle},
    game::Teams,
    io::{data::Writes, player_serialization},
    net::{administration::{ActionType, PlayerAction}, arc_net_provider::ConnectionId,
        rpc::RpcPacket, rpc_schema::RpcId, validate_exception::ValidateException},
    type_::UnitEntityKind,
    world::{BuildingRef, TILE_SIZE, build::Build, meta::BuildVisibility},
};
use std::io;

pub fn is_payload_unit(unit: &Unit) -> bool {
    matches!(unit.entity_kind, UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload)
}

pub(crate) enum PayloadCall {
    RequestUnit { player: Option<EntityHandle>, target: Option<UnitRef> },
    RequestBuild { player: Option<EntityHandle>, build: Option<BuildingRef> },
    RequestDrop { player: Option<EntityHandle>, x: f32, y: f32 },
    PickedUnit { unit: Option<UnitRef>, target: Option<UnitRef> },
    PickedBuild { unit: Option<UnitRef>, build: Option<BuildingRef>, on_ground: bool },
    Dropped { unit: Option<UnitRef>, x: f32, y: f32 },
    Entered { unit: Option<UnitRef>, build: Option<BuildingRef> },
}
impl PayloadCall {
    fn id(&self) -> RpcId {
        match self {
            Self::RequestUnit { .. } => RpcId::RequestUnitPayload,
            Self::RequestBuild { .. } => RpcId::RequestBuildPayload,
            Self::RequestDrop { .. } => RpcId::RequestDropPayload,
            Self::PickedUnit { .. } => RpcId::PickedUnitPayload,
            Self::PickedBuild { .. } => RpcId::PickedBuildPayload,
            Self::Dropped { .. } => RpcId::PayloadDropped,
            Self::Entered { .. } => RpcId::UnitEnteredPayload,
        }
    }
}

pub fn handles(id: RpcId) -> bool {
    matches!(id, RpcId::RequestUnitPayload | RpcId::RequestBuildPayload
        | RpcId::RequestDropPayload | RpcId::PickedUnitPayload
        | RpcId::PickedBuildPayload | RpcId::PayloadDropped | RpcId::UnitEnteredPayload)
}

/// The existing input dispatcher supplies the server connection's Player;
/// callers cannot choose a different player in a client-to-server packet.
pub fn read_call(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, connection: Option<ConnectionId>, packet: &RpcPacket,
) -> io::Result<()> {
    let call = packet.read(|input| {
        let player = if matches!(packet.id, RpcId::RequestUnitPayload
            | RpcId::RequestBuildPayload | RpcId::RequestDropPayload)
        {
            match connection {
                Some(connection) => frame.services.net.connections.get(&connection).unwrap().player
                    .map(|id| frame.players.player(id).reference.clone()),
                None => frame.players.player_group.get_by_id(input.read_i32()?),
            }
        } else { None };
        Ok(match packet.id {
            RpcId::RequestUnitPayload => PayloadCall::RequestUnit { player,
                target: player_serialization::read_unit_reference(input, world, units,
                    &frame.state.rules.borrow(), frame.services.player_units)? },
            RpcId::RequestBuildPayload => PayloadCall::RequestBuild { player,
                build: world.build_at(input.read_i32()?).map(|build| build.object_ref()) },
            RpcId::RequestDropPayload => PayloadCall::RequestDrop {
                player, x: input.read_f32()?, y: input.read_f32()? },
            RpcId::PickedUnitPayload => PayloadCall::PickedUnit {
                unit: player_serialization::read_unit_reference(input, world, units,
                    &frame.state.rules.borrow(), frame.services.player_units)?,
                target: player_serialization::read_unit_reference(input, world, units,
                    &frame.state.rules.borrow(), frame.services.player_units)? },
            RpcId::PickedBuildPayload => PayloadCall::PickedBuild {
                unit: player_serialization::read_unit_reference(input, world, units,
                    &frame.state.rules.borrow(), frame.services.player_units)?,
                build: world.build_at(input.read_i32()?).map(|build| build.object_ref()),
                on_ground: input.read_bool()? },
            RpcId::PayloadDropped => PayloadCall::Dropped {
                unit: player_serialization::read_unit_reference(input, world, units,
                    &frame.state.rules.borrow(), frame.services.player_units)?,
                x: input.read_f32()?, y: input.read_f32()? },
            RpcId::UnitEnteredPayload => PayloadCall::Entered {
                unit: player_serialization::read_unit_reference(input, world, units,
                    &frame.state.rules.borrow(), frame.services.player_units)?,
                build: world.build_at(input.read_i32()?).map(|build| build.object_ref()),
            },
            _ => unreachable!("payload dispatcher accepts its seven generated RPCs"),
        })
    })?;
    // These methods are not forward RPCs. Requests emit their own picked/drop call.
    apply(frame, world, units, combat, &call, None)
}

pub(crate) fn call(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, call: PayloadCall,
) -> io::Result<()> {
    call_detached(frame, world, units, combat, call, None)
}

/// CommandAI already holds the canonical carrier for the duration of its update.
pub(crate) fn call_detached(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, call: PayloadCall, mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(call.id()) {
        apply(frame, world, units, combat, &call, detached.as_deref_mut())?;
    }
    if frame.services.net.transmits(call.id()) {
        let packet = encode(frame, world, units, &call, detached.as_deref())?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

fn encode(
    frame: &UnitFrameContext<'_, '_>, world: &World, units: &UnitWorld, call: &PayloadCall,
    detached: Option<&Unit>,
) -> io::Result<RpcPacket> {
    RpcPacket::new(call.id(), |output| {
        match call {
            PayloadCall::RequestUnit { player, target } => {
                write_player(output, player.as_ref(), frame.services.net.server())?;
                player_serialization::write_unit_reference(output, target.as_ref(), world,
                    units, frame.services.player_units)?;
            }
            PayloadCall::RequestBuild { player, build } => {
                write_player(output, player.as_ref(), frame.services.net.server())?;
                write_building(output, build.as_ref(), world, units)?;
            }
            PayloadCall::RequestDrop { player, x, y } => {
                write_player(output, player.as_ref(), frame.services.net.server())?;
                output.write_f32(*x)?;
                output.write_f32(*y)?;
            }
            PayloadCall::PickedUnit { unit, target } => {
                player_serialization::write_unit_reference_with_detached(output, unit.as_ref(), world,
                    units, frame.services.player_units, detached)?;
                player_serialization::write_unit_reference(output, target.as_ref(), world,
                    units, frame.services.player_units)?;
            }
            PayloadCall::PickedBuild { unit, build, on_ground } => {
                player_serialization::write_unit_reference_with_detached(output, unit.as_ref(), world,
                    units, frame.services.player_units, detached)?;
                write_building(output, build.as_ref(), world, units)?;
                output.write_bool(*on_ground)?;
            }
            PayloadCall::Entered { unit, build } => {
                player_serialization::write_unit_reference(output, unit.as_ref(), world,
                    units, frame.services.player_units)?;
                write_building(output, build.as_ref(), world, units)?;
            }
            PayloadCall::Dropped { unit, x, y } => {
                player_serialization::write_unit_reference_with_detached(output, unit.as_ref(), world,
                    units, frame.services.player_units, detached)?;
                output.write_f32(*x)?;
                output.write_f32(*y)?;
            }
        }
        Ok(())
    })
}
fn write_player(output: &mut Writes<Vec<u8>>, player: Option<&EntityHandle>, server: bool) -> io::Result<()> {
    if server { output.write_i32(player.map_or(-1, EntityHandle::id))?; }
    Ok(())
}
fn write_building(
    output: &mut Writes<Vec<u8>>, build: Option<&BuildingRef>, world: &World, units: &UnitWorld,
) -> io::Result<()> {
    output.write_i32(build.map_or(-1, |build| world.resolve_building_ref(units, build, None).tile))
}

fn player_carrier(
    frame: &UnitFrameContext<'_, '_>, world: &World, units: &UnitWorld, player: Option<&EntityHandle>,
) -> Option<UnitRef> {
    frame.players.resolve_handle(player?).unit(world, units)
        .filter(|unit| is_payload_unit(unit)).map(Unit::unit_ref)
}

fn apply(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, operation: &PayloadCall, detached: Option<&mut Unit>,
) -> io::Result<()> {
    match operation {
        PayloadCall::RequestUnit { player, target } => {
            let (Some(carrier), Some(target)) = (player_carrier(frame, world, units, player.as_ref()), target) else {
                return Ok(());
            };
            let unit = units.resolve_ref(world, &carrier, None);
            let target_unit = units.resolve_ref(world, target, None);
            let definition = units.resolve_unit_type(unit.type_ref());
            if target_unit.is_ai() && target_unit.is_grounded()
                && units.can_pickup_unit_payload(world, unit, definition, target_unit)
                && target_unit.within(unit.x, unit.y,
                    definition.hit_size * 2.0 + units.resolve_unit_type(target_unit.type_ref()).hit_size * 2.0)
            {
                call(frame, world, units, combat, PayloadCall::PickedUnit {
                    unit: Some(carrier), target: Some(target.clone()),
                })?;
            }
        }
        PayloadCall::RequestBuild { player, build } => {
            let (Some(carrier), Some(build)) = (player_carrier(frame, world, units, player.as_ref()), build) else {
                return Ok(());
            };
            let unit = units.resolve_ref(world, &carrier, None);
            let building = world.resolve_building_ref(units, build, None);
            if !unit.within(building.x, building.y,
                TILE_SIZE * world.resolve_block(&building.block).size as f32 * 1.2 + TILE_SIZE * 5.0)
            { return Ok(()); }
            if frame.services.net.server() {
                let player = player.as_ref().unwrap().id();
                let mut action = action(Some(player), ActionType::PickupBlock);
                action.tile = Some(building.tile);
                action.unit = Some(unit.id);
                if !crate::net::input_calls::allow_action(frame, &action)? {
                    return Err(ValidateException::io(player, "Player cannot pick up a block."));
                }
            }
            let unit = units.resolve_ref(world, &carrier, None);
            let building = world.resolve_building_ref(units, build, None);
            if Teams::can_interact(unit.team, building.team) {
                let definition = units.resolve_unit_type(unit.type_ref());
                let on_ground = if world.building_payload_ref(units, build, None).map_err(io::Error::other)?
                    .is_some_and(|payload| unit.can_pickup_payload(&payload, definition, world, units))
                { Some(false) } else if can_pickup_building(world, units, unit, build)? {
                    Some(true)
                } else { None };
                if let Some(on_ground) = on_ground {
                    call(frame, world, units, combat, PayloadCall::PickedBuild {
                        unit: Some(carrier), build: Some(build.clone()), on_ground,
                    })?;
                }
            }
        }
        PayloadCall::RequestDrop { player, x, y } => {
            let Some(player) = player else { return Ok(()); };
            if frame.services.net.client() || frame.players.resolve_handle(player).dead(world, units) {
                return Ok(());
            }
            let carrier = frame.players.resolve_handle(player).unit.as_ref().unwrap().clone();
            let unit = units.resolve_ref(world, &carrier, None);
            if !is_payload_unit(unit) {
                return Err(io::Error::new(io::ErrorKind::InvalidData,
                    "requestDropPayload requires a Payloadc unit"));
            }
            if unit.payloads.is_empty() { return Ok(()); }
            if frame.services.net.server() {
                let mut action = action(Some(player.id()), ActionType::DropPayload);
                action.tile = world.tile_world(unit.x, unit.y).map(|tile| tile.pos());
                action.payload = unit.payloads.last();
                if !crate::net::input_calls::allow_action(frame, &action)? {
                    return Err(ValidateException::io(player.id(), "Player cannot drop a payload."));
                }
            }
            let unit = units.resolve_ref(world, &carrier, None);
            let mut offset = Vec2::new(*x - unit.x, *y - unit.y);
            offset.limit(TILE_SIZE * 4.0);
            let (x, y) = (unit.x + offset.x, unit.y + offset.y);
            let unit = frame.players.resolve_handle(player).unit.clone();
            call(frame, world, units, combat, PayloadCall::Dropped { unit, x, y })?;
        }
        PayloadCall::PickedUnit { unit, target } => {
            let Some(target) = target else { return Ok(()); };
            if let Some(carrier) = unit.as_ref().filter(|reference|
                is_payload_unit(units.resolve_ref(world, reference, detached.as_deref())))
            {
                with_carrier(units, carrier, detached, |units, carrier| {
                    units.pickup_unit_payload_ref(world, combat, carrier, target, frame)
                })?;
            } else {
                units.remove_ref(world, combat, frame.services, target, None);
            }
        }
        PayloadCall::PickedBuild { unit, build, on_ground } => {
            let Some(build) = build else { return Ok(()); };
            if let Some(carrier) = unit.as_ref().filter(|reference|
                is_payload_unit(units.resolve_ref(world, reference, detached.as_deref())))
            {
                let original = units.resolve_ref(world, carrier, detached.as_deref());
                let pick_up = if *on_ground {
                    can_pickup_building(world, units, original, build)?
                } else {
                    world.building_payload_ref(units, build, Some(original)).map_err(io::Error::other)?
                        .is_some_and(|payload| original.can_pickup_payload(&payload, units.resolve_unit_type(original.type_ref()), world, units))
                };
                if pick_up {
                    return with_carrier(units, carrier, detached, |units, carrier| {
                        units.pickup_build_payload_ref(world, carrier, build, *on_ground, combat, frame)
                            .map_err(io::Error::other)
                    });
                }
            }
            if *on_ground {
                let source = unit.as_ref().ok_or_else(|| io::Error::new(
                    io::ErrorKind::InvalidData, "pickedBuildPayload has no pickup sound source",
                ))?;
                remove_picked_build(frame, world, units, combat, source, build, detached)?;
            }
        }
        PayloadCall::Dropped { unit, x, y } => {
            if let Some(reference) = unit.as_ref().filter(|reference|
                is_payload_unit(units.resolve_ref(world, reference, detached.as_deref())))
            {
                with_carrier(units, reference, detached, |units, carrier| {
                    let previous = (carrier.x, carrier.y);
                    (carrier.x, carrier.y) = (*x, *y);
                    let result = units.drop_last_carried_payload(world, combat, carrier, frame);
                    (carrier.x, carrier.y) = previous;
                    result.map(|_| ())
                })?;
            }
        }
        PayloadCall::Entered { unit, build } => {
            if let (Some(unit), Some(build)) = (unit, build) {
                units.enter_unit_payload(world, combat, unit, build, frame)
                    .map_err(io::Error::other)?;
            }
        }
    }
    Ok(())
}

fn with_carrier(
    units: &mut UnitWorld, reference: &UnitRef, detached: Option<&mut Unit>,
    action: impl FnOnce(&mut UnitWorld, &mut Unit) -> io::Result<()>,
) -> io::Result<()> {
    if let Some(carrier) = detached {
        return action(units, carrier);
    }
    let (mut carrier, occupied) = units.take_group_unit(reference);
    let result = action(units, &mut carrier);
    units.restore_updated_unit(carrier, occupied);
    result
}

fn can_pickup_building(world: &World, units: &UnitWorld, unit: &Unit, reference: &BuildingRef) -> io::Result<bool> {
    let building = world.resolve_building_ref(units, reference, None);
    let block = world.resolve_block(&building.block);
    Ok(!matches!(block.build_visibility, BuildVisibility::Hidden)
        && world.building_can_pickup_ref(units, reference, Some(unit)).map_err(io::Error::other)?
        && building.team == unit.team
        && unit.payload_used(world, units) + (block.size * block.size) as f32 * TILE_SIZE * TILE_SIZE
            <= units.resolve_unit_type(unit.type_ref()).payload_capacity + 0.001)
}

fn remove_picked_build(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, unit: &UnitRef, build: &BuildingRef, detached: Option<&mut Unit>,
) -> io::Result<()> {
    let carrier = units.resolve_ref(world, unit, detached.as_deref());
    let (x, y) = (carrier.x, carrier.y);
    let pitch = world.rng.random(0.9, 1.1);
    frame.services.sound_at(&mut world.rng, "payloadPickup", x, y, pitch, 1.0);
    let building = world.resolve_building_ref(units, build, None);
    frame.emit_plain_effect(&world.timers, "unitPickup", building.x, building.y, 0.0, Color::WHITE);
    world.remove_building_with_context(build.id(), combat, &mut UnitCombatAccess::new(units), frame, detached)
}

fn action<'a>(player: Option<EntityId>, action_type: ActionType) -> PlayerAction<'a> {
    PlayerAction {
        player, action_type, tile: None, block: None, rotation: 0, config: None,
        item: None, item_amount: 0, unit: None, payload: None, plans: None, unit_ids: None,
        unit_command: None, building_positions: None, ping_text: None, ping_x: 0.0, ping_y: 0.0,
    }
}

pub fn request_build_payload(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, player: EntityId, build: BuildingRef,
) -> io::Result<()> {
    let player = frame.players.player(player).reference.clone();
    call(frame, world, units, combat, PayloadCall::RequestBuild { player: Some(player), build: Some(build) })
}

pub fn request_unit_payload(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, player: EntityId, target: UnitRef,
) -> io::Result<()> {
    let player = frame.players.player(player).reference.clone();
    call(frame, world, units, combat, PayloadCall::RequestUnit { player: Some(player), target: Some(target) })
}

pub fn try_pickup_payload(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, player: EntityId,
) -> io::Result<()> {
    let player = frame.players.player(player).reference.clone();
    let Some(carrier) = player_carrier(frame, world, units, Some(&player)) else { return Ok(()); };
    let unit = units.resolve_ref(world, &carrier, None);
    let definition = units.resolve_unit_type(unit.type_ref());
    let range = definition.hit_size * 2.0;
    let mut nearest = None;
    let mut distance = 0.0;
    for reference in units.units_in_rect(world, Some(unit.team), Rect::new(unit.x - range, unit.y - range, range * 2.0, range * 2.0)) {
        let target = units.resolve_ref(world, &reference, None);
        if !target.is_valid() || !target.within(unit.x, unit.y, range + target.hit_size / 2.0)
            || !target.is_ai() || !target.is_grounded()
            || !units.can_pickup_unit_payload(world, unit, definition, target)
            || !target.within(unit.x, unit.y, target.hit_size + unit.hit_size)
        { continue; }
        let next = Mathf::dst2(target.x, target.y, unit.x, unit.y);
        if nearest.is_none() || next < distance { nearest = Some(reference); distance = next; }
    }
    if let Some(target) = nearest {
        call(frame, world, units, combat, PayloadCall::RequestUnit { player: Some(player), target: Some(target) })?;
    } else if let Some(building) = world.build_world(unit.x, unit.y) {
        let reference = building.object_ref();
        if Teams::can_interact(unit.team, building.team)
            && (world.building_payload_ref(units, &reference, None).map_err(io::Error::other)?
                .is_some_and(|payload| unit.can_pickup_payload(&payload, definition, world, units))
                || can_pickup_building(world, units, unit, &reference)?)
        {
            call(frame, world, units, combat, PayloadCall::RequestBuild { player: Some(player), build: Some(reference) })?;
        }
    }
    Ok(())
}

pub fn try_drop_payload(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld,
    combat: &mut CombatWorld, player: EntityId,
) -> io::Result<()> {
    let player = frame.players.player(player).reference.clone();
    let Some(carrier) = player_carrier(frame, world, units, Some(&player)) else { return Ok(()); };
    let (mut unit, occupied) = units.take_group_unit(&carrier);
    // DesktopInput.updateMovement calls WeaponsComp.aim immediately before
    // cargo input. Its clamped aim vector is the Tmp.v1 read by canDropPayload.
    let aim_offset = Vec2::new(unit.aim_x - unit.x, unit.aim_y - unit.y);
    let can_drop = can_drop_payload(frame, world, units, combat, &mut unit, aim_offset);
    units.restore_updated_unit(unit, occupied);
    if can_drop? {
        let player_unit = frame.players.resolve_handle(&player);
        let (x, y) = (player_unit.x, player_unit.y);
        call(frame, world, units, combat, PayloadCall::RequestDrop { player: Some(player), x, y })?;
    }
    Ok(())
}

fn can_drop_payload(
    frame: &mut UnitFrameContext<'_, '_>, world: &mut World, units: &mut UnitWorld, combat: &mut CombatWorld, carrier: &mut Unit,
    aim_offset: Vec2,
) -> io::Result<bool> {
    if carrier.payloads.is_empty() { return Ok(false); }
    if let Some(receiver) = world.build_world(carrier.x, carrier.y)
        .filter(|building| building.team == carrier.team).map(|building| building.object_ref())
    {
        let index = carrier.payloads.len() - 1;
        if world.accept_carrier_payload_ref(&receiver, &receiver, carrier, index, units, combat, frame)
            .map_err(io::Error::other)? { return Ok(true); }
    }
    let payload = carrier.payloads.last().unwrap();
    if let Some(reference) = payload.building_ref() {
        let building = world.resolve_building_ref_with_detached(
            units, &reference, &[], &[&*carrier], &[],
        );
        let block = world.resolve_block(&building.block);
        let (x, y) = (World::to_tile(carrier.x - block.offset), World::to_tile(carrier.y - block.offset));
        let visibility = crate::core::logic::frame_build_visibility(world, frame);
        let environment = crate::core::logic::frame_build_environment(world, frame, &visibility);
        Ok(world.tile(x, y).is_some() && Build::valid_place_with_detached(
            &environment.context(world, units), &building.block, building.team,
            x, y, building.rotation, false, true, Some(carrier)))
    } else {
        let reference = payload.unit_ref().unwrap();
        let unit = units.resolve_ref(world, &reference, Some(carrier));
        let definition = units.resolve_unit_type(unit.type_ref());
        let size = unit.physic_size();
        let area = Rect::new(carrier.x - size / 2.0, carrier.y - size / 2.0, size, size);
        let detached = [&*carrier];
        let count = units.units_in_rect_with_detached(world, None, area, &detached).iter()
            .filter(|reference| {
                let other = units.resolve_ref_with_detached(world, reference, &detached);
                other.is_grounded() && other.hit_size > 14.0
            }).count();
        Ok(unit.can_pass(World::to_tile(carrier.x + aim_offset.x),
            World::to_tile(carrier.y + aim_offset.y), definition, world) && count <= 1)
    }
}
