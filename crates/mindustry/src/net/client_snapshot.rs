// Source: core/src/mindustry/core/NetServer.java:clientSnapshot
// Source: core/src/mindustry/core/NetClient.java:sync
// Source: core/src/mindustry/io/TypeIO.java
//! Client movement and builder queues operate on the connection's canonical Player.

use crate::{
    EntityId,
    arc::math::{Mathf, Vec2},
    core::{Logic, World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld},
    game::team::DERELICT,
    graphics::Viewport,
    input::input_handler::InputHandler,
    io::{entity_save::unit_class, entity_sync, type_io},
    net::{
        Net,
        administration::{ActionDecision, ActionType, Administration, PlayerAction},
        arc_net_provider::ConnectionId,
        net::now_millis,
        rpc::RpcPacket,
        rpc_schema::RpcId,
    },
    type_::UnitEntityKind,
    world::TILE_SIZE,
};
use std::io;

pub fn read_client_snapshot(
    frame: &mut UnitFrameContext<'_, '_>,
    world: &mut World,
    units: &mut UnitWorld,
    _combat: &mut CombatWorld,
    connection: ConnectionId,
    packet: &RpcPacket,
    weathers: &[crate::type_::Weather],
) -> io::Result<()> {
    // Generated server packets inject con.player; there is no Player field on
    // this client-to-server wire message.
    let (
        snapshot_id,
        unit_id,
        dead,
        mut x,
        mut y,
        mut pointer_x,
        mut pointer_y,
        mut rotation,
        mut base_rotation,
        mut x_velocity,
        mut y_velocity,
        mining,
        mut boosting,
        mut shooting,
        chatting,
        building,
        selected_block,
        selected_rotation,
        plans,
        view_x,
        view_y,
        view_width,
        view_height,
    ) = packet.read(|input| {
        let snapshot_id = input.read_i32()?;
        let unit_id = input.read_i32()?;
        let dead = input.read_bool()?;
        let x = input.read_f32()?;
        let y = input.read_f32()?;
        let pointer_x = input.read_f32()?;
        let pointer_y = input.read_f32()?;
        let rotation = input.read_f32()?;
        let base_rotation = input.read_f32()?;
        let x_velocity = input.read_f32()?;
        let y_velocity = input.read_f32()?;
        let mining = world.tile_at(input.read_i32()?).map(|tile| tile.pos());
        let boosting = input.read_bool()?;
        let shooting = input.read_bool()?;
        let chatting = input.read_bool()?;
        let building = input.read_bool()?;
        let selected_block = world
            .blocks
            .get(input.read_i16()? as usize)
            .map(|block| block.reference());
        let selected_rotation = input.read_i32()?;
        let plans = type_io::read_plans_queue_net(
            input, world, units, frame.services.registry,
            &|key| crate::content::runtime_context::read_tech_node(
                world, units, weathers, frame.services.planets, frame.services.presets, key,
            ),
        )?;
        let view_x = input.read_f32()?;
        let view_y = input.read_f32()?;
        let view_width = input.read_f32()?;
        let view_height = input.read_f32()?;
        Ok((
            snapshot_id,
            unit_id,
            dead,
            x,
            y,
            pointer_x,
            pointer_y,
            rotation,
            base_rotation,
            x_velocity,
            y_velocity,
            mining,
            boosting,
            shooting,
            chatting,
            building,
            selected_block,
            selected_rotation,
            plans,
            view_x,
            view_y,
            view_width,
            view_height,
        ))
    })?;

    let session = &frame.services.net.connections[&connection];
    if snapshot_id < session.last_received_client_snapshot {
        return Ok(());
    }
    let player_id = session.player.unwrap();

    for coordinate in [
        &mut x,
        &mut y,
        &mut x_velocity,
        &mut y_velocity,
        &mut pointer_x,
        &mut pointer_y,
        &mut rotation,
        &mut base_rotation,
    ] {
        if !coordinate.is_finite() {
            *coordinate = 0.0;
        }
    }

    let verify_position =
        Administration::is_strict(frame.services.settings) && frame.services.headless;
    let session = frame.services.net.connections.get_mut(&connection).unwrap();
    if session.last_received_client_time == 0 {
        session.last_received_client_time = now_millis().wrapping_sub(16);
    }
    session.view_x = view_x;
    session.view_y = view_y;
    session.view_width = view_width;
    session.view_height = view_height;

    let player = frame.players.player_mut(player_id);
    if !player.dead(world, units) {
        let unit = player.unit(world, units).unwrap();
        if unit.is_flying() && unit.entity_kind == UnitEntityKind::Mech {
            shooting = false;
        }
        let definition = units.resolve_unit_type(unit.type_ref());
        if definition.flying || !definition.can_boost {
            boosting = false;
        }
    }
    player.mouse_x = pointer_x;
    player.mouse_y = pointer_y;
    player.typing = chatting;
    player.shooting = shooting;
    player.boosting = boosting;
    player.selected_block = selected_block;
    player.selected_rotation = selected_rotation;
    let reference = player.unit.clone();

    if player.is_builder(world, units) {
        let reference = reference.as_ref().unwrap();
        let unit = units.resolve_ref_mut(world, reference, None);
        unit.clear_building();
        unit.update_building = building;

        if let Some(plans) = plans {
            for plan in plans {
                let Some(plan) = plan else {
                    continue;
                };
                let request = plan.borrow();
                let Some(tile) = world.tile(request.x, request.y) else {
                    continue;
                };
                if !request.breaking && request.block.is_none() {
                    continue;
                }
                if request.breaking && tile.block == world.block_ref(crate::content::Blocks::AIR) {
                    continue;
                }
                let tile_build = tile.build_id().map(|id| &world.buildings[&id]);
                let tile_team = tile_build.map_or(DERELICT, |building| building.team);
                if !request.breaking
                    && Some(&tile.block) == request.block.as_ref()
                    && tile_team != DERELICT
                    && (!world.resolve_block(request.block.as_ref().unwrap()).rotate
                        || tile_build.is_some_and(|building| building.rotation == request.rotation))
                {
                    continue;
                }
                let session = &frame.services.net.connections[&connection];
                if session.rejected_requests.iter().any(|rejected| {
                    rejected.breaking == request.breaking
                        && rejected.x == request.x
                        && rejected.y == request.y
                }) {
                    continue;
                }
                let action = PlayerAction {
                    player: Some(player_id),
                    action_type: if request.breaking {
                        ActionType::BreakBlock
                    } else {
                        ActionType::PlaceBlock
                    },
                    tile: Some(tile.pos()),
                    block: request.block.clone(),
                    rotation: request.rotation,
                    config: request.config.as_deref(),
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
                };
                if !matches!(
                    frame.services.net_server.admins.allow_action(
                        &session.uuid,
                        player.local,
                        &action,
                        now_millis(),
                        frame.state.tick as f32,
                        frame.services.settings,
                    ),
                    ActionDecision::Allowed
                ) {
                    frame.services.net.send_rpc_to(
                        connection,
                        &RpcPacket::new(RpcId::RemoveQueueBlock, |output| {
                            output.write_i32(request.x)?;
                            output.write_i32(request.y)?;
                            output.write_bool(request.breaking)
                        })?,
                    )?;
                    frame
                        .services
                        .net
                        .connections
                        .get_mut(&connection)
                        .unwrap()
                        .rejected_requests
                        .push(request.clone());
                    continue;
                }
                drop(request);
                units
                    .resolve_ref_mut(world, reference, None)
                    .plans
                    .push_back(plan);
            }
        }
    }
    frame
        .services
        .net
        .connections
        .get_mut(&connection)
        .unwrap()
        .rejected_requests
        .clear();

    if !player.dead(world, units) {
        let reference = reference.as_ref().unwrap();
        let unit = units.resolve_ref(world, reference, None);
        let definition = units.resolve_unit_type(unit.type_ref());
        let class = match unit.generated_class {
            Some(class) => class,
            None => unit_class(&definition)?,
        };
        units.with_unit_ref_mut_access(world, reference, |unit, world, units| -> io::Result<()> {
            let definition = units.resolve_unit_type(unit.type_ref());
            unit.control_weapons(shooting, shooting, &definition);
            unit.aim(pointer_x, pointer_y, &definition, true);
            unit.mine_tile = mining;

            let elapsed = now_millis()
                .wrapping_sub(frame.services.net.connections[&connection].last_received_client_time)
                .min(1500);
            let max_speed =
                unit.speed(&definition, unit.floor_speed_multiplier(&definition, world));
            let max_move = elapsed as f32 / 1000.0 * 60.0 * max_speed * 1.1;
            let mut new_x = unit.x;
            let mut new_y = unit.y;
            if !dead && unit.id == unit_id {
                unit.vel.set(x_velocity, y_velocity).limit(max_speed);
                let mut vector = Vec2::new(x - unit.x, y - unit.y);
                vector.limit(max_move);
                let previous_x = unit.x;
                let previous_y = unit.y;
                if unit.is_flying() {
                    unit.x += vector.x;
                    unit.y += vector.y;
                } else {
                    unit.move_by(&definition, world, vector.x, vector.y);
                }
                new_x = unit.x;
                new_y = unit.y;
                if !verify_position {
                    unit.x = previous_x;
                    unit.y = previous_y;
                    new_x = x;
                    new_y = y;
                } else if !Mathf::within(x, y, new_x, new_y, TILE_SIZE * 14.0) {
                    frame.services.net.send_rpc_to(
                        connection,
                        &RpcPacket::new(RpcId::SetPosition, |output| {
                            output.write_f32(new_x)?;
                            output.write_f32(new_y)
                        })?,
                    )?;
                }
            }

            let values = [base_rotation, rotation, new_x, new_y];
            let values = if unit.entity_kind == UnitEntityKind::Mech {
                &values[..]
            } else {
                &values[1..]
            };
            entity_sync::read_unit_sync_manual(unit, class, values, now_millis())?;
            Ok(())
        })?;
    } else {
        player.x = x;
        player.y = y;
    }

    let session = frame.services.net.connections.get_mut(&connection).unwrap();
    session.last_received_client_snapshot = snapshot_id;
    session.last_received_client_time = now_millis();
    Ok(())
}

/// NetClient's 66 ms Timekeeper invokes this with Control's actual InputHandler
/// and camera view. Queue ownership remains with the canonical player unit.
pub fn send_client_snapshot(
    net: &mut Net,
    logic: &Logic,
    local_player: EntityId,
    input: &InputHandler,
    chatting: bool,
    camera: Viewport,
    last_sent: &mut i32,
) -> io::Result<()> {
    let player = logic.players.player(local_player);
    let dead = player.dead(&logic.world, &logic.units);
    let unit = if dead {
        None
    } else {
        player.unit(&logic.world, &logic.units)
    };
    let snapshot_id = *last_sent;
    *last_sent = last_sent.wrapping_add(1);
    if net.transmits(RpcId::ClientSnapshot) {
        let packet = RpcPacket::new(RpcId::ClientSnapshot, |output| {
            output.write_i32(snapshot_id)?;
            output.write_i32(unit.map_or(-1, |unit| unit.id))?;
            output.write_bool(dead)?;
            output.write_f32(if dead { player.x } else { unit.unwrap().x })?;
            output.write_f32(if dead { player.y } else { unit.unwrap().y })?;
            output.write_f32(if dead { 0.0 } else { unit.unwrap().aim_x })?;
            output.write_f32(if dead { 0.0 } else { unit.unwrap().aim_y })?;
            output.write_f32(unit.map_or(0.0, |unit| unit.rotation))?;
            output.write_f32(unit.map_or(0.0, |unit| {
                if unit.entity_kind == UnitEntityKind::Mech {
                    unit.base_rotation
                } else {
                    0.0
                }
            }))?;
            output.write_f32(unit.map_or(0.0, |unit| unit.vel.x))?;
            output.write_f32(unit.map_or(0.0, |unit| unit.vel.y))?;
            output.write_i32(if dead {
                -1
            } else {
                unit.unwrap().mine_tile.unwrap_or(-1)
            })?;
            output.write_bool(player.boosting)?;
            output.write_bool(player.shooting)?;
            output.write_bool(chatting)?;
            output.write_bool(input.is_building)?;
            type_io::write_content_id(
                output,
                player.selected_block.as_ref().map(|block| logic.world.resolve_block(block).id),
            )?;
            output.write_i32(player.selected_rotation)?;
            type_io::write_plans_queue_net(
                output,
                if player.is_builder(&logic.world, &logic.units) {
                    unit.map(|unit| &unit.plans)
                } else {
                    None
                },
                &|reference| logic.world.resolve_building_ref(&logic.units, reference, None).tile,
            )?;
            output.write_f32(camera.x)?;
            output.write_f32(camera.y)?;
            output.write_f32(camera.width)?;
            output.write_f32(camera.height)
        })?;
        net.send_rpc(&packet)?;
    }
    Ok(())
}
