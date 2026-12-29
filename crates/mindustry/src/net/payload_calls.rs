// Source: core/src/mindustry/input/InputHandler.java:requestItem,
// transferInventory, requestUnitPayload, requestBuildPayload, requestDropPayload.
// The player requests and the AI/logic paths share the server-authored
// pickedUnitPayload, pickedBuildPayload, payloadDropped and unitEnteredPayload calls.
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
        util::Time,
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, Unit, UnitCombatAccess, UnitRef, UnitWorld, comp::player_comp::Player,
        sync_group::SyncEntity, units::weapon_mount::WeaponEvent,
    },
    game::{Rules, Teams},
    input::InputHandler,
    io::{player_serialization, type_io},
    net::{
        administration::{ActionDecision, ActionType, PlayerAction},
        arc_net_provider::ConnectionId,
        rpc::RpcPacket,
        rpc_schema::RpcId,
        validate_exception::ValidateException,
    },
    world::{BuildingRef, TILE_SIZE, meta::BuildVisibility},
};
use std::io;

pub fn handles(id: RpcId) -> bool {
    matches!(
        id,
        RpcId::RequestBuildPayload
            | RpcId::RequestDropPayload
            | RpcId::RequestItem
            | RpcId::RequestUnitPayload
            | RpcId::TransferInventory
            | RpcId::PayloadDropped
            | RpcId::PickedBuildPayload
            | RpcId::PickedUnitPayload
            | RpcId::UnitBlockSpawn
            | RpcId::UnitEnteredPayload
    )
}

fn action<'a>(player: EntityId, action_type: ActionType) -> PlayerAction<'a> {
    PlayerAction {
        player: Some(player),
        action_type,
        tile: None,
        block: None,
        rotation: 0,
        config: None,
        item: None,
        item_amount: 0,
        unit: None,
        payload: None,
        plans: None,
        unit_ids: None,
        unit_command: None,
        building_positions: None,
        ping_text: None,
        ping_x: 0.0,
        ping_y: 0.0,
    }
}

fn allow_action(
    world: &World,
    frame: &mut UnitFrameContext<'_, '_>,
    action: &PlayerAction<'_>,
) -> io::Result<bool> {
    let net = &mut *frame.services.net;
    let admins = &mut frame.services.net_server.admins;
    let local = frame.players.player(action.player.unwrap()).local;
    let connection = net
        .connections
        .values()
        .find(|session| session.player == action.player)
        .map(|session| session.id);
    let uuid = connection.map_or_else(
        || "[LOCAL]".to_owned(),
        |id| net.connections.get(&id).unwrap().uuid.clone(),
    );
    let now = Time::millis();
    match admins.allow_action(
        &uuid,
        local,
        action,
        now,
        world.time,
        frame.services.settings,
    ) {
        ActionDecision::Allowed => Ok(true),
        ActionDecision::Denied { message, kick } => {
            // Administration's interaction filter sends its warning or kick
            // before InputHandler rejects the request with ValidateException.
            if let Some(message) = message {
                net.send_rpc_to(
                    connection.unwrap(),
                    &RpcPacket::new(RpcId::SendMessage2, |out| {
                        type_io::write_string(out, Some(&message))?;
                        type_io::write_string(out, None)?;
                        out.write_i32(-1)
                    })?,
                )?;
            }
            if let Some((reason, duration)) = kick {
                let id = connection.unwrap();
                let session = net.connections.reference(id);
                if !session.borrow().kicked {
                    if duration > 0 {
                        admins.handle_kicked(&uuid, &session.borrow().address, duration, now);
                    }
                    net.kick_message(id, &reason)?;
                    admins.save();
                }
            }
            Ok(false)
        }
    }
}

fn player_from_connection(
    frame: &UnitFrameContext<'_, '_>,
    connection: ConnectionId,
) -> Option<EntityId> {
    let session = frame.services.net.connections.get(&connection).unwrap();
    session.player.filter(|_| !session.kicked)
}

fn building(
    world: &crate::core::World,
    input: &mut crate::io::data::Reads<&[u8]>,
) -> io::Result<Option<BuildingRef>> {
    Ok(world
        .build_at(input.read_i32()?)
        .map(|build| build.object_ref()))
}

// InputHandler.requestItem/transferInventory are packet bodies. Local input
// sends the request separately; only the nested server Calls change inventory.
fn request_item(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    build: Option<&BuildingRef>,
    item: Option<crate::ContentId>,
    amount: i32,
) -> io::Result<()> {
    let (Some(build), Some(item)) = (build, item) else {
        return Ok(());
    };
    let actor = frame.players.player(player);
    let b = world.resolve_building_ref(units, build, None);
    if !Teams::can_interact(actor.team, b.team)
        || !Mathf::within(
            actor.x,
            actor.y,
            b.x,
            b.y,
            InputHandler::ITEM_TRANSFER_RANGE,
        )
        || actor.dead(world, units)
        || amount <= 0
    {
        return Ok(());
    }
    let bid = b.id;
    if frame.services.net.server() {
        let mut a = action(player, ActionType::WithdrawItem);
        a.tile = Some(b.tile);
        a.item = Some(item);
        a.item_amount = amount;
        if !allow_action(world, frame, &a)? {
            return Err(ValidateException::io(
                player,
                "Player cannot request items.",
            ));
        }
    }
    if frame.services.net.invokes_locally(RpcId::TakeItems) {
        let reference = frame.players.player(player).unit.as_ref().unwrap();
        let (mut unit, occupied) = units.take_group_unit(reference);
        let accepted = unit
            .max_accepted(item, units.unit_type(unit.type_id))
            .min(amount);
        let result = crate::net::item_transfer_calls::take_items(
            world, units, combat, frame, build, item, accepted, &mut unit,
        );
        units.restore_updated_unit(unit, occupied);
        result?;
    }
    frame.fire_event(
        world,
        units,
        &mut crate::game::event_type::WithdrawEvent {
            tile: bid,
            player,
            item,
            amount,
        },
        None,
        None,
    )
}

// InputHandler.transferInventory allows two overlapping packets over twice
// the rule cooldown, independently of the destination block's input cooldown.
fn allow_deposit_rate(player: &mut Player, rules: &Rules, now_ms: i64) -> bool {
    player.local
        || player.item_deposit_rate.allow(
            now_ms,
            (rules.item_deposit_cooldown * 1000.0 * 2.0) as i64,
            2,
        )
}

fn transfer_inventory(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    build: Option<&BuildingRef>,
) -> io::Result<()> {
    let Some(build) = build else {
        return Ok(());
    };
    let actor = frame.players.player_mut(player);
    let b = world.resolve_building_ref(units, build, None);
    if !Mathf::within(
        actor.x,
        actor.y,
        b.x,
        b.y,
        InputHandler::ITEM_TRANSFER_RANGE,
    ) || b.items.is_none()
        || actor.dead(world, units)
        || !world.allow_deposit(b, &frame.state.rules)
    {
        return Ok(());
    }
    let bid = b.id;
    let unit = actor.unit(world, units).unwrap();
    let (item, amount, team, x, y) = (
        unit.stack.item,
        unit.stack.amount,
        unit.team,
        unit.x,
        unit.y,
    );
    if frame.services.net.server() {
        let mut a = action(player, ActionType::DepositItem);
        a.tile = Some(b.tile);
        a.item = Some(item);
        a.item_amount = amount;
        if amount <= 0
            || !(Teams::can_interact(actor.team, b.team) || frame.state.rules.editor)
            || !allow_deposit_rate(actor, &frame.state.rules, Time::millis())
            || !allow_action(world, frame, &a)?
        {
            return Err(ValidateException::io(
                player,
                "Player cannot transfer an item.",
            ));
        }
    }
    // The unreliable transfer may already have arrived. Java evaluates
    // acceptStack against the state at delivery and fires even for zero.
    let accepted = crate::world::blocks::distribution::stack_refs::accept_stack_ref(
        world,
        &UnitCombatAccess::new(units),
        frame,
        build,
        item,
        amount,
        Some(team),
        None,
        None,
    );
    if frame.services.net.invokes_locally(RpcId::TransferItemTo) {
        let reference = frame.players.player(player).unit.as_ref().unwrap();
        let (mut unit, occupied) = units.take_group_unit(reference);
        let result = crate::net::item_transfer_calls::transfer_item_to(
            world, units, combat, frame, &mut unit, item, accepted, x, y, build,
        );
        units.restore_updated_unit(unit, occupied);
        result?;
    }
    frame.fire_event(
        world,
        units,
        &mut crate::game::event_type::DepositEvent {
            tile: bid,
            player,
            item,
            amount: accepted,
        },
        None,
        None,
    )
}

fn read_item_request(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    connection: Option<ConnectionId>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (player, build, withdrawal) = packet.read(|input| {
        let player = match connection {
            Some(id) => player_from_connection(frame, id),
            None => match world.sync_entities.get_by_id(input.read_i32()?) {
                Some(SyncEntity::Player(handle)) => Some(handle.id()),
                None => None,
                Some(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Groups.sync entity is not a Player",
                    ));
                }
            },
        };
        let build = building(world, input)?;
        let withdrawal = if packet.id == RpcId::RequestItem {
            let item = world
                .items
                .get(input.read_i16()? as usize)
                .map(|item| item.id);
            Some((item, input.read_i32()?))
        } else {
            None
        };
        Ok((player, build, withdrawal))
    })?;
    let Some(player) = player else {
        return Ok(());
    };
    if let Some((item, amount)) = withdrawal {
        request_item(
            frame,
            world,
            units,
            combat,
            player,
            build.as_ref(),
            item,
            amount,
        )?;
    } else {
        transfer_inventory(frame, world, units, combat, player, build.as_ref())?;
    }
    // CallGenerator forwards after normal returns (including null targets),
    // but never after a validation exception or a client packet replay.
    if let Some(sender) = connection {
        let forwarded = RpcPacket::new(packet.id, |out| {
            out.write_i32(player)?;
            out.write_i32(
                build
                    .as_ref()
                    .map_or(-1, |b| world.resolve_building_ref(units, b, None).pos()),
            )?;
            if let Some((item, amount)) = withdrawal {
                out.write_i16(item.unwrap_or(-1))?;
                out.write_i32(amount)?;
            }
            Ok(())
        })?;
        frame.services.net.forward_rpc(sender, &forwarded)?;
    }
    Ok(())
}

/// Client delivery can resolve the payload target without seeing the carrier
/// through fog. Keep these cases distinct from a missing target.
fn with_carrier(
    world: &mut World,
    units: &mut UnitWorld,
    reference: Option<&UnitRef>,
    apply: impl FnOnce(&mut World, &mut UnitWorld, Option<&mut Unit>) -> io::Result<()>,
) -> io::Result<()> {
    let Some(reference) =
        reference.filter(|unit| units.resolve_ref(world, unit, None).is_payload_carrier())
    else {
        return apply(world, units, None);
    };
    let (mut carrier, occupied) = units.take_group_unit(reference);
    let result = apply(world, units, Some(&mut carrier));
    units.restore_updated_unit(carrier, occupied);
    result
}

pub(crate) fn request_unit_payload(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    target: Option<UnitRef>,
) -> io::Result<()> {
    let Some(target) = target else {
        return Ok(());
    };
    let pref = frame.players.player(player).unit.clone();
    with_carrier(world, units, pref.as_ref(), |world, units, carrier| {
        let Some(carrier) = carrier else {
            return Ok(());
        };
        let other = units.resolve_ref(world, &target, Some(carrier));
        let definition = units.unit_type(carrier.type_id);
        let other_type = units.unit_type(other.type_id);
        if other.is_ai()
            && other.is_grounded()
            && carrier.can_pickup_unit_payload(definition, other, other_type, world)
            && other.within(
                carrier.x,
                carrier.y,
                definition.hit_size * 2.0 + other_type.hit_size * 2.0,
            )
        {
            picked_unit_payload(world, units, combat, frame, carrier, &target)?;
        }
        Ok(())
    })
}

pub(crate) fn picked_unit_payload(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    carrier: &mut Unit,
    target: &UnitRef,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::PickedUnitPayload) {
        units.pickup_unit_payload_ref(world, combat, carrier, target, frame)?;
    }
    if frame.services.net.transmits(RpcId::PickedUnitPayload) {
        // CallGenerator serializes after pickup: target now lives inside carrier.
        let packet = RpcPacket::new(RpcId::PickedUnitPayload, |out| {
            for reference in [&carrier.reference, target] {
                player_serialization::write_unit_reference_with_detached(
                    out,
                    Some(reference),
                    world,
                    units,
                    frame.services.player_units,
                    Some(carrier),
                )?;
            }
            Ok(())
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub(crate) fn request_build_payload(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    build: Option<BuildingRef>,
) -> io::Result<()> {
    let Some(build) = build else {
        return Ok(());
    };
    let pref = frame.players.player(player).unit.clone();
    with_carrier(world, units, pref.as_ref(), |world, units, carrier| {
        let Some(carrier) = carrier else {
            return Ok(());
        };
        let building = world.resolve_building_ref(units, &build, None);
        let block = world.resolve_block(&building.block);
        if !carrier.within(
            building.x,
            building.y,
            TILE_SIZE * block.size as f32 * 1.2 + TILE_SIZE * 5.0,
        ) {
            return Ok(());
        }
        if frame.services.net.server() {
            let mut a = action(player, ActionType::PickupBlock);
            a.tile = Some(building.tile);
            a.unit = Some(carrier.id);
            if !allow_action(world, frame, &a)? {
                return Err(ValidateException::io(
                    player,
                    "Player cannot pick up a block.",
                ));
            }
        }
        if !Teams::can_interact(carrier.team, building.team) {
            return Ok(());
        }
        let definition = units.unit_type(carrier.type_id);
        let whole = !world
            .building_payload(building.id)
            .map_err(io::Error::other)?
            .is_some_and(|payload| carrier.can_pickup_payload(definition, payload, world));
        if whole
            && (matches!(block.build_visibility, BuildVisibility::Hidden)
                || !carrier
                    .can_pickup_building(definition, world, building.id)
                    .map_err(io::Error::other)?)
        {
            return Ok(());
        }
        picked_build_payload(world, units, combat, frame, carrier, building.id, whole)
    })
}

fn picked_build_body(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    mut carrier: Option<&mut Unit>,
    building: EntityId,
    on_ground: bool,
) -> io::Result<()> {
    let build = &world.buildings[&building];
    if let Some(unit) = carrier.as_deref_mut() {
        let definition = units.unit_type(unit.type_id);
        let can_take = if on_ground {
            !matches!(
                world.resolve_block(&build.block).build_visibility,
                BuildVisibility::Hidden
            ) && unit
                .can_pickup_building(definition, world, building)
                .map_err(io::Error::other)?
        } else {
            world
                .building_payload(building)
                .map_err(io::Error::other)?
                .is_some_and(|payload| unit.can_pickup_payload(definition, payload, world))
        };
        if can_take {
            return units
                .pickup_build_payload(world, unit, building, on_ground, combat, frame)
                .map_err(io::Error::other);
        }
    }
    if on_ground {
        let (x, y) = carrier
            .as_deref()
            .map_or((build.x, build.y), |unit| (unit.x, unit.y));
        let tile = build.tile_ref().clone();
        units.weapon_events.push(WeaponEvent::Sound {
            name: "payloadPickup".into(),
            x,
            y,
            pitch: world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
        frame.emit_plain_effect(
            &world.timers,
            "unitPickup",
            build.x,
            build.y,
            0.0,
            Color::WHITE,
        );
        world.set_block_on_tile(
            &tile,
            world.block_ref(crate::content::Blocks::AIR),
            crate::game::team::DERELICT,
            0,
            combat,
            &mut UnitCombatAccess::new(units),
            frame,
            carrier,
        )?;
    }
    Ok(())
}

pub(crate) fn picked_build_payload(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    carrier: &mut Unit,
    building: EntityId,
    on_ground: bool,
) -> io::Result<()> {
    let reference = world.buildings[&building].object_ref();
    if frame
        .services
        .net
        .invokes_locally(RpcId::PickedBuildPayload)
    {
        picked_build_body(
            world,
            units,
            combat,
            frame,
            Some(carrier),
            building,
            on_ground,
        )?;
    }
    if frame.services.net.transmits(RpcId::PickedBuildPayload) {
        let packet = RpcPacket::new(RpcId::PickedBuildPayload, |out| {
            player_serialization::write_unit_reference_with_detached(
                out,
                Some(&carrier.reference),
                world,
                units,
                frame.services.player_units,
                Some(carrier),
            )?;
            out.write_i32(
                world
                    .resolve_building_ref_with_detached(units, &reference, &[], &[carrier], &[])
                    .pos(),
            )?;
            out.write_bool(on_ground)
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub(crate) fn request_drop_payload(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    x: f32,
    y: f32,
) -> io::Result<()> {
    let player_data = frame.players.player(player);
    if frame.services.net.client() || player_data.dead(world, units) {
        return Ok(());
    }
    let pref = player_data.unit.clone();
    with_carrier(world, units, pref.as_ref(), |world, units, carrier| {
        let Some(carrier) = carrier else {
            return Ok(());
        };
        let Some(payload) = carrier.payloads.last() else {
            return Ok(());
        };
        if frame.services.net.server() {
            let mut a = action(player, ActionType::DropPayload);
            a.tile = world.tile_world(carrier.x, carrier.y).map(|t| t.pos());
            a.payload = Some(payload);
            if !allow_action(world, frame, &a)? {
                return Err(ValidateException::io(
                    player,
                    "Player cannot drop a payload.",
                ));
            }
        }
        let mut offset = Vec2::new(x - carrier.x, y - carrier.y);
        offset.limit(TILE_SIZE * 4.0);
        let (cx, cy) = (offset.x + carrier.x, offset.y + carrier.y);
        payload_dropped(world, units, combat, frame, carrier, cx, cy)
    })
}

fn drop_body(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    carrier: &mut Unit,
    x: f32,
    y: f32,
) -> io::Result<()> {
    let old = (carrier.x, carrier.y);
    carrier.x = x;
    carrier.y = y;
    let def = units.unit_type_ref(carrier.type_id);
    let result = units.drop_last_carried_payload(world, combat, carrier, &def, frame);
    carrier.x = old.0;
    carrier.y = old.1;
    result.map(|_| ())
}

pub(crate) fn payload_dropped(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    carrier: &mut Unit,
    x: f32,
    y: f32,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::PayloadDropped) {
        drop_body(world, units, combat, frame, carrier, x, y)?;
    }
    if frame.services.net.transmits(RpcId::PayloadDropped) {
        let packet = RpcPacket::new(RpcId::PayloadDropped, |out| {
            player_serialization::write_unit_reference_with_detached(
                out,
                Some(&carrier.reference),
                world,
                units,
                frame.services.player_units,
                Some(carrier),
            )?;
            out.write_f32(x)?;
            out.write_f32(y)
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub(crate) fn unit_entered_payload(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    unit: &UnitRef,
    building: &BuildingRef,
) -> io::Result<()> {
    if frame
        .services
        .net
        .invokes_locally(RpcId::UnitEnteredPayload)
    {
        units
            .enter_unit_payload(world, combat, unit, building, frame)
            .map_err(io::Error::other)?;
    }
    if frame.services.net.transmits(RpcId::UnitEnteredPayload) {
        let packet = RpcPacket::new(RpcId::UnitEnteredPayload, |out| {
            player_serialization::write_unit_reference(
                out,
                Some(unit),
                world,
                units,
                frame.services.player_units,
            )?;
            out.write_i32(world.resolve_building_ref(units, building, None).pos())
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn read_call(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut crate::core::World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    connection: Option<ConnectionId>,
    packet: &RpcPacket,
) -> io::Result<()> {
    if matches!(packet.id, RpcId::RequestItem | RpcId::TransferInventory) {
        return read_item_request(frame, world, units, combat, connection, packet);
    }
    let request = matches!(
        packet.id,
        RpcId::RequestBuildPayload | RpcId::RequestDropPayload | RpcId::RequestUnitPayload
    );
    let player = if request {
        match connection {
            Some(id) => {
                let Some(player) = player_from_connection(frame, id) else {
                    return Ok(());
                };
                player
            }
            None => packet.read(|input| input.read_i32())?,
        }
    } else {
        0
    };
    let input_offset = request && connection.is_none();
    if request && connection.is_none() && frame.services.net.client() {
        return Ok(());
    }
    match packet.id {
        RpcId::RequestUnitPayload => {
            let target = packet.read(|i| {
                if input_offset {
                    i.read_i32()?;
                }
                player_serialization::read_unit_reference(
                    i,
                    world,
                    units,
                    &frame.state.rules,
                    frame.services.player_units,
                )
            })?;
            request_unit_payload(frame, world, units, combat, player, target)
        }
        RpcId::RequestBuildPayload => {
            let build = packet.read(|i| {
                if input_offset {
                    i.read_i32()?;
                }
                building(world, i)
            })?;
            request_build_payload(frame, world, units, combat, player, build)
        }
        RpcId::RequestDropPayload => {
            let (x, y) = packet.read(|i| {
                if input_offset {
                    i.read_i32()?;
                }
                Ok((i.read_f32()?, i.read_f32()?))
            })?;
            request_drop_payload(frame, world, units, combat, player, x, y)
        }
        RpcId::PickedUnitPayload => {
            let (carrier, target) = packet.read(|i| {
                Ok((
                    player_serialization::read_unit_reference(
                        i,
                        world,
                        units,
                        &frame.state.rules,
                        frame.services.player_units,
                    )?,
                    player_serialization::read_unit_reference(
                        i,
                        world,
                        units,
                        &frame.state.rules,
                        frame.services.player_units,
                    )?,
                ))
            })?;
            let Some(target) = target else {
                return Ok(());
            };
            with_carrier(world, units, carrier.as_ref(), |world, units, carrier| {
                if let Some(carrier) = carrier {
                    units.pickup_unit_payload_ref(world, combat, carrier, &target, frame)
                } else {
                    units.remove_ref(world, combat, &target, None);
                    Ok(())
                }
            })
        }
        RpcId::PickedBuildPayload => {
            let (carrier, build, on_ground) = packet.read(|i| {
                Ok((
                    player_serialization::read_unit_reference(
                        i,
                        world,
                        units,
                        &frame.state.rules,
                        frame.services.player_units,
                    )?,
                    building(world, i)?,
                    i.read_bool()?,
                ))
            })?;
            let Some(build) = build else {
                return Ok(());
            };
            let building = world.resolve_building_ref(units, &build, None).id;
            with_carrier(world, units, carrier.as_ref(), |world, units, carrier| {
                picked_build_body(world, units, combat, frame, carrier, building, on_ground)
            })
        }
        RpcId::PayloadDropped => {
            let (carrier, x, y) = packet.read(|i| {
                Ok((
                    player_serialization::read_unit_reference(
                        i,
                        world,
                        units,
                        &frame.state.rules,
                        frame.services.player_units,
                    )?,
                    i.read_f32()?,
                    i.read_f32()?,
                ))
            })?;
            with_carrier(
                world,
                units,
                carrier.as_ref(),
                |world, units, carrier| match carrier {
                    Some(carrier) => drop_body(world, units, combat, frame, carrier, x, y),
                    None => Ok(()),
                },
            )
        }
        RpcId::UnitBlockSpawn => {
            let tile = packet.read(|input| input.read_i32())?;
            crate::world::blocks::units::UnitDefinition::unit_block_spawned(
                world,
                units,
                (tile != -1).then_some(tile),
            );
            Ok(())
        }
        RpcId::UnitEnteredPayload => {
            let (unit, building) = packet.read(|i| {
                Ok((
                    player_serialization::read_unit_reference(
                        i,
                        world,
                        units,
                        &frame.state.rules,
                        frame.services.player_units,
                    )?,
                    building(world, i)?,
                ))
            })?;
            let (Some(unit), Some(building)) = (unit, building) else {
                return Ok(());
            };
            units
                .enter_unit_payload(world, combat, &unit, &building, frame)
                .map_err(io::Error::other)
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::settings::Settings,
        core::{
            Logic,
            net_client::NetClient,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices},
        },
        game::{Universe, team::SHARDED},
        net::{Net, administration::Administration},
        service::AchievementContext,
        type_::UnitType,
        world::{
            Block, BlockClass, BlockStore, Building, Definition,
            blocks::payloads::{Payload, PayloadBlock, PayloadDefinition, PayloadState},
            blocks::units::{UnitBlock, UnitDefinition, UnitState},
        },
    };

    fn with_client_frame(
        logic: &mut Logic,
        run: impl FnOnce(
            &mut UnitFrameContext<'_, '_>,
            &mut World,
            &mut UnitWorld,
            &mut CombatWorld,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut settings = Settings::new();
        let mut net = Net::default();
        net.set_client_connected();
        let mut client = NetClient::new();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut net,
            net_server: &mut NetServer::new(Administration::load(&settings)?, false),
            net_client: Some(&mut client),
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 0),
            registry: &Default::default(),
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        let mut frame = UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut services,
        };
        run(
            &mut frame,
            &mut logic.world,
            &mut logic.units,
            &mut logic.combat,
        )
    }

    #[test]
    fn drop_payload_filter_borrows_the_stack_top_before_drop() -> io::Result<()> {
        use crate::{
            entities::entity_group::next_id, type_::UnitEntityKind,
            world::blocks::payloads::UnitPayload,
        };

        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), vec![], 1);
        with_client_frame(&mut logic, |frame, world, units, combat| {
            world.resize(2, 1);
            let tile = world.tile(1, 0).unwrap().pos();
            let mut def = UnitType::new(0, "carrier");
            def.constructor = UnitEntityKind::Payload;
            units.unit_types.insert(0, def.into());
            let id = next_id();
            let mut carrier = Unit::new(id, units.unit_type(0), SHARDED);
            carrier.added = true;
            carrier.x = TILE_SIZE;
            for _ in 0..2 {
                let unit = Unit::new(next_id(), units.unit_type(0), SHARDED);
                carrier.add_payload(Payload::Unit(UnitPayload::new(unit)));
            }
            let top = std::ptr::from_ref(&carrier.payloads[1]);
            let reference = carrier.unit_ref();
            units.unit_group.add(reference.clone());
            units.units.insert(id, carrier);
            let player = frame.players.create();
            frame.players.player_mut(player).local = true;
            let handle = frame.players.player(player).reference.clone();
            frame.set_player_unit(world, units, &handle, Some(reference))?;
            frame
                .services
                .net_server
                .admins
                .add_action_filter(move |a| {
                    assert_eq!(a.action_type, ActionType::DropPayload);
                    assert_eq!(a.player, Some(player));
                    assert_eq!(a.tile, Some(tile));
                    assert_eq!(a.unit, None);
                    assert!(std::ptr::eq(a.payload.unwrap(), top));
                    false
                });

            request_drop_payload(frame, world, units, combat, player, 100.0, 0.0)?;
            frame.services.net.set_server_hosted();
            let error =
                request_drop_payload(frame, world, units, combat, player, 100.0, 0.0).unwrap_err();
            assert!(Net::is_validation_error(&error));
            assert_eq!(error.to_string(), "Player cannot drop a payload.");
            let carrier = units.units.get_mut(&id).unwrap();
            assert_eq!(carrier.x, TILE_SIZE);
            assert_eq!(carrier.payloads.len(), 2);
            assert!(std::ptr::eq(&carrier.payloads[1], top));
            carrier.payloads.clear();
            request_drop_payload(frame, world, units, combat, player, 100.0, 0.0)
        })
    }

    #[test]
    fn remote_deposit_rate_is_per_player_and_uses_twice_the_rule_cooldown() {
        let rules = Rules {
            item_deposit_cooldown: 0.7509,
            ..Rules::default()
        };
        let mut first = Player::new(1);
        first.admin = true;
        let mut second = Player::new(2);
        assert!(allow_deposit_rate(&mut first, &rules, 10_000));
        assert!(allow_deposit_rate(&mut first, &rules, 10_001));
        assert!(!allow_deposit_rate(&mut first, &rules, 11_501));
        assert!(allow_deposit_rate(&mut second, &rules, 11_501));
        first.local = true;
        assert!(allow_deposit_rate(&mut first, &rules, 11_501));
        assert_eq!(first.item_deposit_rate.occurrences, 3);
        first.local = false;
        assert!(allow_deposit_rate(&mut first, &rules, 11_502));
        assert_eq!(first.item_deposit_rate.occurrences, 1);
    }

    #[test]
    fn forwarded_item_requests_fire_once_without_reapplying_transfers() -> io::Result<()> {
        use crate::{
            arc::events::EventListener,
            core::simulation_events::SimulationEvents,
            game::event_type::{DepositEvent, WithdrawEvent},
            net::item_transfer_calls,
            type_::Item,
        };
        use std::{cell::RefCell, rc::Rc};

        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut receiver = Block::new(1, "receiver");
        receiver.has_items = true;
        receiver.item_capacity = 6;
        receiver.item_filter = vec![true];
        let block = blocks.declare(receiver, BlockClass::Block);
        let mut logic = Logic::new(World::new(blocks, 1, 0), vec![], 1);
        with_client_frame(&mut logic, |frame, world, units, combat| {
            world.resize(1, 2);
            world.items.push(Item::new(0, "copper", Color::WHITE));
            let mut build = Building::new(world.resolve_block(&block), SHARDED, (1, 0), 0);
            build.set_id(42);
            build.items.as_mut().unwrap().set(0, 5);
            let tile = world.tiles.getn_mut(0, 1);
            tile.block = block;
            tile.build = Some(build.object_ref());
            build.bind_tile_ref(tile.object_ref());
            let pos = tile.pos();
            world.buildings.insert(build.id, build);

            let mut definition = UnitType::new(0, "unit");
            definition.item_capacity = 5;
            units.unit_types.insert(0, definition.into());
            let unit_id = crate::entities::entity_group::next_id();
            let mut unit = Unit::new(unit_id, units.unit_type(0), SHARDED);
            unit.added = true;
            unit.add_item(0, 2, units.unit_type(0));
            let reference = unit.unit_ref();
            units.unit_group.add(reference.clone());
            units.units.insert(unit.id, unit);
            let player = frame.players.create();
            frame.players.add(player);
            let handle = frame.players.player(player).reference.clone();
            frame.set_player_unit(world, units, &handle, Some(reference))?;

            let events = Rc::new(RefCell::new(Vec::new()));
            let log = events.clone();
            frame
                .services
                .events
                .on(&EventListener::<SimulationEvents, WithdrawEvent>::new(
                    move |_, _, event| {
                        assert_eq!((event.tile, event.player, event.item), (42, player, 0));
                        log.borrow_mut().push(("withdraw", event.amount));
                        Ok(())
                    },
                ));
            let log = events.clone();
            frame
                .services
                .events
                .on(&EventListener::<SimulationEvents, DepositEvent>::new(
                    move |_, _, event| {
                        assert_eq!((event.tile, event.player, event.item), (42, player, 0));
                        log.borrow_mut().push(("deposit", event.amount));
                        Ok(())
                    },
                ));

            let request = |caller, target, amount| {
                RpcPacket::new(RpcId::RequestItem, |out| {
                    out.write_i32(caller)?;
                    out.write_i32(target)?;
                    out.write_i16(0)?;
                    out.write_i32(amount)
                })
            };
            let deposit = RpcPacket::new(RpcId::TransferInventory, |out| {
                out.write_i32(player)?;
                out.write_i32(pos)
            })?;
            for packet in [
                request(-1, pos, 9)?,
                request(player, -1, 9)?,
                request(player, pos, 0)?,
            ] {
                read_call(frame, world, units, combat, None, &packet)?;
            }
            frame.players.player_mut(player).x = InputHandler::ITEM_TRANSFER_RANGE;
            read_call(frame, world, units, combat, None, &deposit)?;
            frame.players.player_mut(player).x = 0.0;
            frame.state.rules.only_deposit_core = true;
            read_call(frame, world, units, combat, None, &deposit)?;
            frame.state.rules.only_deposit_core = false;
            assert!(events.borrow().is_empty());

            read_call(frame, world, units, combat, None, &request(player, pos, 2)?)?;
            assert_eq!(units.units[&unit_id].stack.amount, 2);
            assert_eq!(world.buildings[&42].items.as_ref().unwrap().get(0), 5);

            // TakeItems arrives first; the unit is already full at replay.
            let take = RpcPacket::new(RpcId::TakeItems, |out| {
                out.write_i32(pos)?;
                out.write_i16(0)?;
                out.write_i32(3)?;
                out.write_u8(2)?;
                out.write_i32(unit_id)
            })?;
            item_transfer_calls::read_call(world, units, combat, frame, &take)?;
            read_call(frame, world, units, combat, None, &request(player, pos, 9)?)?;
            // TransferInventory arrives before its unreliable TransferItemTo.
            read_call(frame, world, units, combat, None, &deposit)?;
            assert_eq!(units.units[&unit_id].stack.amount, 5);
            assert_eq!(world.buildings[&42].items.as_ref().unwrap().get(0), 2);
            let transfer = RpcPacket::new(RpcId::TransferItemTo, |out| {
                out.write_u8(2)?;
                out.write_i32(unit_id)?;
                out.write_i16(0)?;
                out.write_i32(4)?;
                out.write_f32(0.0)?;
                out.write_f32(0.0)?;
                out.write_i32(pos)
            })?;
            item_transfer_calls::read_call(world, units, combat, frame, &transfer)?;
            read_call(frame, world, units, combat, None, &deposit)?;
            assert_eq!(units.units[&unit_id].stack.amount, 1);
            assert_eq!(world.buildings[&42].items.as_ref().unwrap().get(0), 6);
            units.units.get_mut(&unit_id).unwrap().clear_item();
            read_call(frame, world, units, combat, None, &deposit)?;
            assert_eq!(
                frame.players.player(player).item_deposit_rate.occurrences,
                0
            );
            assert_eq!(
                &*events.borrow(),
                &[
                    ("withdraw", 2),
                    ("withdraw", 9),
                    ("deposit", 4),
                    ("deposit", 0),
                    ("deposit", 0)
                ]
            );
            Ok(())
        })
    }

    #[test]
    fn unit_block_spawn_rpc_dispatches_its_single_tile_i32() -> io::Result<()> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut unit_block = Block::new(1, "unit-block");
        let definition = UnitDefinition::Block(UnitBlock::new(&mut unit_block));
        let block = blocks.declare(unit_block, BlockClass::UnitBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 1);
        let world = &mut logic.world;
        world.resize(1, 2);
        world.payloads.definitions.insert(
            block.object_id(),
            Definition::new(block.clone(), PayloadDefinition::Units(definition)),
        );
        let mut building = Building::new(world.resolve_block(&block), SHARDED, (0, 1), 0);
        let tile = world.tiles.getn_mut(0, 1);
        tile.block = block.clone();
        tile.build = Some(building.object_ref());
        building.bind_tile_ref(tile.object_ref());
        let building_id = building.id;
        world.buildings.insert(building_id, building);
        world.payloads.install_new_state(building_id, &block, 0);
        let Some(PayloadState::Units(UnitState::Block(state))) =
            world.payloads.states.get_mut(&building_id)
        else {
            panic!("unit block must own UnitBuild state")
        };
        state.progress = 12.0;

        let tile_position = tile.pos();
        let packet = RpcPacket::new(RpcId::UnitBlockSpawn, |output| {
            output.write_i32(tile_position)
        })?;
        assert_eq!(packet.data, tile_position.to_be_bytes());
        assert!(handles(packet.id));
        with_client_frame(&mut logic, |frame, world, units, combat| {
            read_call(frame, world, units, combat, None, &packet)
        })?;

        let Some(PayloadState::Units(UnitState::Block(state))) =
            logic.world.payloads.states.get(&building_id)
        else {
            panic!("unit block must keep UnitBuild state")
        };
        assert_eq!(state.progress, 0.0);
        Ok(())
    }

    #[test]
    fn client_payload_calls_keep_the_original_unit_and_remove_fog_pickups() -> io::Result<()> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut receiver = Block::new(1, "receiver");
        let config = PayloadBlock::new(&mut receiver);
        let block = blocks.declare(receiver, BlockClass::PayloadBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 1);
        let world = &mut logic.world;
        world.resize(1, 1);
        let mut building = Building::new(world.block(1), SHARDED, (0, 0), 0);
        let tile = world.tiles.getn_mut(0, 0);
        tile.block = block.clone();
        tile.build = Some(building.object_ref());
        building.bind_tile_ref(tile.object_ref());
        let receiver_id = building.id;
        world.buildings.insert(receiver_id, building);
        world.payloads.definitions.insert(
            block.object_id(),
            Definition::new(block.clone(), PayloadDefinition::Block(config)),
        );
        let state = world.payloads.create_payload_state(&block, 0).unwrap();
        world.payloads.states.insert(receiver_id, state);

        let units = &mut logic.units;
        units.unit_types.insert(0, UnitType::new(0, "unit").into());
        for id in [3, 4] {
            let mut unit = Unit::new(id, units.unit_type(0), SHARDED);
            unit.added = true;
            units.unit_group.add(unit.unit_ref());
            units.update_count(SHARDED, 0, 1);
            units.units.insert(id, unit);
        }
        let entering = units.unit_ref(3).unwrap();
        let mut settings = Settings::new();
        let mut net = Net::default();
        net.set_client_connected();
        let mut client = NetClient::new();
        client.add_removed_entity(3);
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut net,
            net_server: &mut NetServer::new(Administration::load(&settings)?, false),
            net_client: Some(&mut client),
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 0),
            registry: &Default::default(),
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        let mut frame = UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut services,
        };
        let entered = RpcPacket::new(RpcId::UnitEnteredPayload, |out| {
            out.write_u8(2)?;
            out.write_i32(3)?;
            out.write_i32(0)
        })?;
        read_call(&mut frame, world, units, &mut logic.combat, None, &entered)?;
        assert!(units.unit_ref(3).is_none());
        assert!(
            !frame
                .services
                .net_client
                .as_deref()
                .unwrap()
                .is_entity_used(3)
        );
        let Some(Payload::Unit(payload)) = world.building_payload(receiver_id).unwrap() else {
            panic!("the receiver must own the entering unit")
        };
        assert_eq!(payload.unit.unit_ref(), entering);
        let pickup = RpcPacket::new(RpcId::PickedUnitPayload, |out| {
            out.write_u8(2)?;
            out.write_i32(99)?;
            out.write_u8(2)?;
            out.write_i32(4)
        })?;
        read_call(&mut frame, world, units, &mut logic.combat, None, &pickup)?;
        assert!(units.unit_ref(4).is_none());
        assert_eq!(units.count_type(SHARDED, 0), 0);

        // An authoritative control-select replaces a stale client payload. The
        // player's unit gets a fresh client ID, unlike the CommandAI call above.
        let selected_id = crate::entities::entity_group::next_id();
        let mut unit = Unit::new(selected_id, units.unit_type(0), SHARDED);
        unit.added = true;
        unit.x = 8.0;
        unit.y = -6.0;
        let selected = unit.unit_ref();
        units.unit_group.add(selected.clone());
        units.update_count(SHARDED, 0, 1);
        units.units.insert(selected_id, unit);
        let player = frame.players.create();
        let handle = frame.players.player(player).reference.clone();
        frame.set_player_unit(world, units, &handle, Some(selected.clone()))?;
        let select = RpcPacket::new(RpcId::UnitBuildingControlSelect, |out| {
            out.write_u8(2)?;
            out.write_i32(selected_id)?;
            out.write_i32(0)
        })?;
        crate::net::building_control_calls::read_call(
            &mut frame,
            world,
            units,
            &mut logic.combat,
            None,
            &select,
            None,
        )?;
        assert!(frame.players.player(player).unit.is_none());
        assert!(units.unit_ref(selected_id).is_none());
        assert_ne!(selected.id(), selected_id);
        assert!(!units.resolve_ref(world, &entering, None).added);
        let crate::world::blocks::payloads::PayloadState::Block(state) =
            &world.payloads.states[&receiver_id]
        else {
            unreachable!()
        };
        assert_eq!(state.pay_vector, Vec2::new(4.0, -4.0));
        assert!(matches!(
            &state.payload,
            Some(Payload::Unit(payload)) if payload.unit.unit_ref() == selected && !payload.unit.is_player()
        ));
        Ok(())
    }
}
