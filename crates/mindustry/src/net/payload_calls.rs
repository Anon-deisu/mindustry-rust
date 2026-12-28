// Source: core/src/mindustry/input/InputHandler.java:requestItem,
// transferInventory, requestUnitPayload, requestBuildPayload, requestDropPayload.
// These are server entry points. The client side sends only the non Player
// arguments; the connection supplies the caller identity.
use crate::{
    core::runtime_context::UnitFrameContext,
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    game::Teams,
    input::InputHandler,
    io::player_serialization,
    net::{
        administration::{ActionType, PlayerAction},
        arc_net_provider::ConnectionId,
        rpc::RpcPacket,
        rpc_schema::RpcId,
        validate_exception::ValidateException,
    },
    world::{BuildingRef, TILE_SIZE},
    EntityId,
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
    frame: &mut UnitFrameContext<'_, '_>,
    action: &PlayerAction<'_>,
) -> io::Result<bool> {
    let connection = action.player.and_then(|player| {
        frame
            .services
            .net
            .connections
            .values()
            .find(|session| session.player == Some(player))
            .map(|session| session.id)
    });
    let local = action
        .player
        .is_none_or(|player| frame.players.player(player).local);
    let uuid = connection
        .map(|id| frame.services.net.connections.reference(id).borrow().uuid.clone())
        .unwrap_or_default();
    match frame.services.net_server.admins.allow_action(
        &uuid,
        local,
        action,
        crate::arc::util::Time::millis(),
        frame.state.tick as f32,
        frame.services.settings,
    ) {
        crate::net::administration::ActionDecision::Allowed => Ok(true),
        crate::net::administration::ActionDecision::Denied { .. } => Ok(false),
    }
}

fn player_from_connection(
    frame: &UnitFrameContext<'_, '_>,
    connection: Option<ConnectionId>,
) -> io::Result<EntityId> {
    connection
        .and_then(|id| {
            frame
                .services
                .net
                .connections
                .get(&id)
                .and_then(|c| c.player)
        })
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "RPC has no player"))
}

fn building(
    world: &crate::core::World,
    input: &mut crate::io::data::Reads<&[u8]>,
) -> io::Result<Option<BuildingRef>> {
    Ok(world
        .build_at(input.read_i32()?)
        .map(|build| build.object_ref()))
}

fn request_item(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut crate::core::World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    build: Option<BuildingRef>,
    item: Option<crate::ContentId>,
    amount: i32,
) -> io::Result<()> {
    let (Some(build), Some(item)) = (build, item) else {
        return Ok(());
    };
    if frame.services.net.client() {
        frame.services.net.send_rpc(&RpcPacket::new(RpcId::RequestItem, |out| {
            out.write_i32(world.resolve_building_ref(units, &build, None).tile)?;
            out.write_i16(item)?;
            out.write_i32(amount)
        })?)?;
        return Ok(());
    }
    let (pteam, px, py, pdead) = {
        let p = frame.players.player(player);
        (p.team, p.x, p.y, p.dead(world, units))
    };
    let b = world.resolve_building_ref(units, &build, None);
    let bid = b.id;
    if !Teams::can_interact(pteam, b.team)
        || pdead
        || amount <= 0
        || (px - b.x).powi(2) + (py - b.y).powi(2) > InputHandler::ITEM_TRANSFER_RANGE.powi(2)
    {
        return Ok(());
    }
    if frame.services.net.server() {
        let mut a = action(player, ActionType::WithdrawItem);
        a.tile = Some(b.tile);
        a.item = Some(item);
        a.item_amount = amount;
        if !allow_action(frame, &a)? {
            return Err(ValidateException::io(
                player,
                "Player cannot request items.",
            ));
        }
    }
    let pref = frame.players.player(player).unit.clone().unwrap();
    let accepted = {
        let unit = units.resolve_ref(world, &pref, None);
        let definition = units.unit_type_ref(unit.type_id);
        unit.max_accepted(item, &definition).min(amount)
    };
    if accepted <= 0 {
        return Ok(());
    }
    let mut unit = units
        .units
        .remove(&pref.id())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "player unit missing"))?;
    crate::net::item_transfer_calls::take_items(
        world, units, combat, frame, &build, item, accepted, &mut unit,
    )?;
    units.units.insert(unit.id, unit);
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
    )?;
    Ok(())
}

fn transfer_inventory(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut crate::core::World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    build: Option<BuildingRef>,
) -> io::Result<()> {
    let Some(build) = build else {
        return Ok(());
    };
    if frame.services.net.client() {
        frame.services.net.send_rpc(&RpcPacket::new(RpcId::TransferInventory, |out| {
            out.write_i32(world.resolve_building_ref(units, &build, None).tile)
        })?)?;
        return Ok(());
    }
    let (pteam, px, py, pdead) = {
        let p = frame.players.player(player);
        (p.team, p.x, p.y, p.dead(world, units))
    };
    let b = world.resolve_building_ref(units, &build, None);
    let bid = b.id;
    if !Teams::can_interact(pteam, b.team)
        || pdead
        || b.items.is_none()
        || (px - b.x).powi(2) + (py - b.y).powi(2) > InputHandler::ITEM_TRANSFER_RANGE.powi(2)
        || (frame.state.rules.only_deposit_core
            && !world.resolve_block(&b.block).always_allow_deposit)
    {
        return Ok(());
    }
    let pref = frame.players.player(player).unit.clone().unwrap();
    let (item, amount) = {
        let u = units.resolve_ref(world, &pref, None);
        (u.stack.item, u.stack.amount)
    };
    if amount <= 0 {
        return Ok(());
    }
    if frame.services.net.server() {
        let mut a = action(player, ActionType::DepositItem);
        a.tile = Some(b.tile);
        a.item = Some(item);
        a.item_amount = amount;
        if !allow_action(frame, &a)? {
            return Err(ValidateException::io(
                player,
                "Player cannot transfer an item.",
            ));
        }
    }
    let accepted = crate::world::blocks::distribution::stack_refs::accept_stack_ref(
        world,
        &UnitCombatAccess::new(units),
        frame,
        &build,
        item,
        amount,
        Some(pteam),
        None,
        None,
    );
    if accepted <= 0 {
        return Ok(());
    }
    let mut unit = units
        .units
        .remove(&pref.id())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "player unit missing"))?;
    crate::net::item_transfer_calls::transfer_item_to(
        world, units, combat, frame, &mut unit, item, accepted, px, py, &build,
    )?;
    units.units.insert(unit.id, unit);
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
    )?;
    Ok(())
}

fn request_unit_payload(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut crate::core::World,
    units: &mut UnitWorld,
    player: EntityId,
    target: Option<crate::entities::UnitRef>,
) -> io::Result<()> {
    let Some(target) = target else {
        return Ok(());
    };
    let pref = frame.players.player(player).unit.clone();
    let Some(pref) = pref else {
        return Ok(());
    };
    let carrier = units.resolve_ref(world, &pref, None);
    let target_unit = units.resolve_ref(world, &target, None);
    let def = units.unit_type_ref(carrier.type_id);
    if pref == target
        || carrier.dead
        || !carrier.can_pickup_unit_payload(
            &def,
            target_unit,
            &units.unit_type(target_unit.type_id),
            world,
        )
        || !target_unit.is_grounded()
        || !target_unit.is_ai()
        || !target_unit.within(
            carrier.x,
            carrier.y,
            carrier.hit_size * 2.0 + target_unit.hit_size * 2.0,
        )
    {
        return Ok(());
    }
    let mut carrier = units
        .units
        .remove(&pref.id())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "carrier unit missing"))?;
    let packet = if frame.services.net.transmits(RpcId::PickedUnitPayload) {
        Some(RpcPacket::new(RpcId::PickedUnitPayload, |out| {
            player_serialization::write_unit_reference_with_detached(
                out,
                Some(&pref),
                world,
                units,
                frame.services.player_units,
                Some(&carrier),
            )?;
            player_serialization::write_unit_reference(
                out,
                Some(&target),
                world,
                units,
                frame.services.player_units,
            )
        })?)
    } else {
        None
    };
    let result = units.pickup_unit_payload_ref(world, &mut carrier, &target, frame);
    units.units.insert(carrier.id, carrier);
    if result.is_ok() {
        if let Some(packet) = packet {
            frame.services.net.send_rpc(&packet)?;
        }
    }
    result
}

fn request_build_payload(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut crate::core::World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    build: Option<BuildingRef>,
) -> io::Result<()> {
    let Some(build) = build else {
        return Ok(());
    };
    let pref = frame.players.player(player).unit.clone();
    let Some(pref) = pref else {
        return Ok(());
    };
    let (bx, by, bteam, btile, bsize, bblock, bid) = {
        let b = world.resolve_building_ref(units, &build, None);
        (
            b.x,
            b.y,
            b.team,
            b.tile,
            world.resolve_block(&b.block).size,
            b.block.clone(),
            b.id,
        )
    };
    let mut carrier = units
        .units
        .remove(&pref.id())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "carrier unit missing"))?;
    if !carrier.within(bx, by, TILE_SIZE * bsize as f32 * 1.2 + TILE_SIZE * 5.0) {
        units.units.insert(carrier.id, carrier);
        return Ok(());
    }
    if frame.services.net.server() {
        let mut a = action(player, ActionType::PickupBlock);
        a.tile = Some(btile);
        a.unit = Some(carrier.id);
        if !allow_action(frame, &a)? {
            units.units.insert(carrier.id, carrier);
            return Err(ValidateException::io(
                player,
                "Player cannot pick up a block.",
            ));
        }
    }
    if !Teams::can_interact(carrier.team, bteam) {
        units.units.insert(carrier.id, carrier);
        return Ok(());
    }
    let def = units.unit_type_ref(carrier.type_id);
    let current = world.building_payload(bid).map_err(io::Error::other)?;
    let whole = if let Some(payload) = current {
        !carrier.can_pickup_payload(&def, payload, world)
    } else {
        true
    };
    if whole
        && (matches!(
            world.resolve_block(&bblock).build_visibility,
            crate::world::meta::BuildVisibility::Hidden
        ) || !world.building_can_pickup(bid).map_err(io::Error::other)?
            || carrier.payload_used(&world.blocks) + (bsize * bsize * 64) as f32
                > def.payload_capacity + 0.001)
    {
        units.units.insert(carrier.id, carrier);
        return Ok(());
    }
    let packet = if frame.services.net.transmits(RpcId::PickedBuildPayload) {
        Some(RpcPacket::new(RpcId::PickedBuildPayload, |out| {
            player_serialization::write_unit_reference_with_detached(
                out,
                Some(&pref),
                world,
                units,
                frame.services.player_units,
                Some(&carrier),
            )?;
            out.write_i32(btile)?;
            out.write_bool(whole)
        })?)
    } else {
        None
    };
    let result = units
        .pickup_build_payload(world, &mut carrier, bid, whole, combat, frame)
        .map_err(io::Error::other);
    units.units.insert(carrier.id, carrier);
    if result.is_ok() {
        if let Some(packet) = packet {
            frame.services.net.send_rpc(&packet)?;
        }
    }
    result
}

fn request_drop_payload(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut crate::core::World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    player: EntityId,
    x: f32,
    y: f32,
) -> io::Result<()> {
    let pref = frame.players.player(player).unit.clone();
    let Some(pref) = pref else {
        return Ok(());
    };
    let mut carrier = units
        .units
        .remove(&pref.id())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "carrier unit missing"))?;
    if carrier.payloads.is_empty() || carrier.dead {
        units.units.insert(carrier.id, carrier);
        return Ok(());
    }
    if frame.services.net.server() {
        let mut a = action(player, ActionType::DropPayload);
        a.tile = world.tile_world(carrier.x, carrier.y).map(|t| t.pos());
        if !allow_action(frame, &a)? {
            units.units.insert(carrier.id, carrier);
            return Err(ValidateException::io(
                player,
                "Player cannot drop a payload.",
            ));
        }
    }
    let dx = x - carrier.x;
    let dy = y - carrier.y;
    let len = (dx * dx + dy * dy).sqrt();
    let max = TILE_SIZE * 4.0;
    let (cx, cy) = if len > max {
        (carrier.x + dx * max / len, carrier.y + dy * max / len)
    } else {
        (x, y)
    };
    let packet = if frame.services.net.transmits(RpcId::PayloadDropped) {
        Some(RpcPacket::new(RpcId::PayloadDropped, |out| {
            player_serialization::write_unit_reference_with_detached(
                out,
                Some(&pref),
                world,
                units,
                frame.services.player_units,
                Some(&carrier),
            )?;
            out.write_f32(cx)?;
            out.write_f32(cy)
        })?)
    } else {
        None
    };
    let old = (carrier.x, carrier.y);
    carrier.x = cx;
    carrier.y = cy;
    let def = units.unit_type_ref(carrier.type_id);
    let result = units.drop_last_carried_payload(world, combat, &mut carrier, &def, frame);
    carrier.x = old.0;
    carrier.y = old.1;
    units.units.insert(carrier.id, carrier);
    if result.is_ok() {
        if let Some(packet) = packet {
            frame.services.net.send_rpc(&packet)?;
        }
    }
    result.map(|_| ())
}

pub fn read_call(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut crate::core::World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    connection: Option<ConnectionId>,
    packet: &RpcPacket,
) -> io::Result<()> {
    // Client-originated Both RPCs omit Player; server forwarding writes the
    // authoritative caller as the first field, matching CallGenerator.
    let request = matches!(
        packet.id,
        RpcId::RequestBuildPayload
            | RpcId::RequestDropPayload
            | RpcId::RequestItem
            | RpcId::RequestUnitPayload
            | RpcId::TransferInventory
    );
    let player = if request {
        match connection {
            Some(connection) => player_from_connection(frame, Some(connection))?,
            None => packet.read(|input| input.read_i32())?,
        }
    } else {
        0
    };
    let input_offset = request && connection.is_none();
    // A forwardable request is delivered to peer clients for the generated
    // body, but its `called = server` nested Call is intentionally not run on
    // an active client.  The authoritative server has already emitted the
    // state update through TakeItems/TransferItemTo.
    if request && connection.is_none() && frame.services.net.client() {
        return Ok(());
    }
    match packet.id {
        RpcId::RequestItem => {
            let (build, item, amount) = packet.read(|i| {
                if input_offset {
                    i.read_i32()?;
                }
                Ok((
                    building(world, i)?,
                    world.items.get(i.read_i16()? as usize).map(|x| x.id),
                    i.read_i32()?,
                ))
            })?;
            let result = request_item(
                frame,
                world,
                units,
                combat,
                player,
                build.clone(),
                item,
                amount,
            );
            if result.is_ok() && connection.is_some() {
                let forwarded = RpcPacket::new(RpcId::RequestItem, |out| {
                    out.write_i32(player)?;
                    out.write_i32(
                        build
                            .as_ref()
                            .map_or(-1, |b| world.resolve_building_ref(units, b, None).tile),
                    )?;
                    out.write_i16(item.unwrap_or(-1))?;
                    out.write_i32(amount)
                })?;
                frame
                    .services
                    .net
                    .forward_rpc(connection.unwrap(), &forwarded)?;
            }
            result
        }
        RpcId::TransferInventory => {
            let build = packet.read(|i| {
                if input_offset {
                    i.read_i32()?;
                }
                building(world, i)
            })?;
            let result = transfer_inventory(frame, world, units, combat, player, build.clone());
            if result.is_ok() && connection.is_some() {
                let forwarded = RpcPacket::new(RpcId::TransferInventory, |out| {
                    out.write_i32(player)?;
                    out.write_i32(
                        build
                            .as_ref()
                            .map_or(-1, |b| world.resolve_building_ref(units, b, None).tile),
                    )
                })?;
                frame
                    .services
                    .net
                    .forward_rpc(connection.unwrap(), &forwarded)?;
            }
            result
        }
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
            request_unit_payload(frame, world, units, player, target)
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
            let (Some(carrier), Some(target)) = (carrier, target) else {
                return Ok(());
            };
            let mut carrier_unit = units
                .units
                .remove(&carrier.id())
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "payload carrier missing"))?;
            let result = units.pickup_unit_payload_ref(world, &mut carrier_unit, &target, frame);
            units.units.insert(carrier_unit.id, carrier_unit);
            result
        }
        RpcId::PickedBuildPayload => {
            let (carrier, build, whole) = packet.read(|i| {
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
            let (Some(carrier), Some(build)) = (carrier, build) else {
                return Ok(());
            };
            let mut carrier_unit = units
                .units
                .remove(&carrier.id())
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "payload carrier missing"))?;
            let building_id = world.resolve_building_ref(units, &build, None).id;
            let result = units
                .pickup_build_payload(
                    world,
                    &mut carrier_unit,
                    building_id,
                    whole,
                    combat,
                    frame,
                )
                .map_err(io::Error::other);
            units.units.insert(carrier_unit.id, carrier_unit);
            result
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
            let Some(carrier) = carrier else {
                return Ok(());
            };
            let mut carrier_unit = units
                .units
                .remove(&carrier.id())
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "payload carrier missing"))?;
            let old = (carrier_unit.x, carrier_unit.y);
            carrier_unit.x = x;
            carrier_unit.y = y;
            let definition = units.unit_type_ref(carrier_unit.type_id);
            let result = units
                .drop_last_carried_payload(world, combat, &mut carrier_unit, &definition, frame)
                .map(|_| ());
            carrier_unit.x = old.0;
            carrier_unit.y = old.1;
            units.units.insert(carrier_unit.id, carrier_unit);
            result
        }
        _ => unreachable!(),
    }
}
