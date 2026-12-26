// Source: core/src/mindustry/core/NetServer.java:writeEntity,writeEntitySnapshotsAll,writeEntitySnapshotsTeam,writeCustomEntitySnapshot
// Source: core/src/mindustry/entities/comp/UnitComp.java:isSyncHidden
use crate::{
    TeamId,
    content::ContentRegistry,
    core::Logic,
    entities::sync_group::SyncEntity,
    io::{data::Writes, player_serialization::PlayerUnitResolver, type_io},
    net::{
        Net,
        arc_net_provider::{ConnectionId, Frame},
        rpc::RpcPacket,
        rpc_schema::RpcId,
    },
};
use std::io::{self, Write};

pub fn write_entity(
    entity: &SyncEntity,
    logic: &Logic,
    registry: &ContentRegistry,
    resolver: &dyn PlayerUnitResolver,
    output: &mut dyn Write,
) -> io::Result<()> {
    let mut output = Writes::new(output);
    output.write_i32(entity.id())?;
    match entity {
        SyncEntity::Unit(reference) => {
            let unit = logic.units.resolve_ref(&logic.world, reference, None);
            let writer = crate::io::entity_save::EntityWriter {
                world: &logic.world,
                units: &logic.units,
                registry,
                fog: logic.state.rules.fog,
            };
            output.write_u8(writer.class_id(unit)?)?;
            crate::io::entity_sync::write_unit_sync(
                unit,
                &logic.world,
                &logic.units,
                logic.state.rules.fog,
                registry,
                logic.units.controller_ref(&logic.world, reference),
                &mut output,
            )
        }
        SyncEntity::Player(reference) => {
            let player = logic.players.resolve_handle(reference);
            output.write_u8(crate::io::player_serialization::PLAYER_CLASS_ID)?;
            crate::io::player_serialization::write_player_sync(
                player,
                &logic.world,
                &logic.units,
                &mut output,
                resolver,
            )
        }
        SyncEntity::Fire(_) | SyncEntity::Puddle(_) | SyncEntity::Weather(_) => {
            let (class, _) = crate::io::world_entity_sync::resolve_world_sync_entity(
                entity,
                &logic.world,
                &logic.weather,
            )?;
            output.write_u8(class)?;
            crate::io::world_entity_sync::write_world_entity_sync_ref(
                entity,
                &logic.world,
                &logic.weather,
                &mut output,
            )
        }
        SyncEntity::WorldLabel(_) => {
            output.write_u8(crate::io::world_entity_sync::WORLD_LABEL_CLASS)?;
            crate::io::world_entity_sync::write_world_entity_sync_ref(
                entity,
                &logic.world,
                &logic.weather,
                &mut output,
            )
        }
    }
}
fn is_hidden(entity: &SyncEntity, logic: &Logic, team: TeamId) -> bool {
    if let SyncEntity::Unit(reference) = entity {
        let unit = logic.units.resolve_ref(&logic.world, reference, None);
        !unit.is_shooting && crate::io::network_io::unit_in_fog_to(logic, unit, team)
    } else {
        false
    }
}
fn send_batch(
    net: &mut Net,
    connections: Option<&[ConnectionId]>,
    amount: i16,
    data: &[u8],
) -> io::Result<()> {
    // Build the transport frame directly. `RpcPacket::frame()` clones the
    // payload even though this frame is consumed synchronously by the
    // provider, which made every 800-byte snapshot batch allocate twice.
    let mut output = Writes::new(Vec::with_capacity(data.len() + 4));
    output.write_i16(amount)?;
    type_io::write_bytes(&mut output, data)?;
    let frame = Frame::Packet {
        id: RpcId::EntitySnapshot as u8,
        payload: output.into_inner(),
    };
    match connections {
        Some(connections) => net.provider.send_selected(connections, &frame, false),
        None => net.send(&frame, false),
    }
}
pub fn write_entities(
    net: &mut Net,
    logic: &Logic,
    entities: &[SyncEntity],
    connections: Option<&[ConnectionId]>,
    team: Option<TeamId>,
    registry: &ContentRegistry,
    resolver: &dyn PlayerUnitResolver,
) -> io::Result<()> {
    // Keep enough room for one normal batch. The vector is reused after every
    // send, and this avoids a growth allocation for the first entities.
    let mut data = Vec::with_capacity(1024);
    let mut sent: i16 = 0;
    let mut hidden = Vec::with_capacity(64);
    for entity in entities {
        if team.is_some_and(|team| is_hidden(entity, logic, team)) {
            hidden.push(entity.id());
            continue;
        }
        write_entity(entity, logic, registry, resolver, &mut data)?;
        sent = sent.wrapping_add(1);
        if data.len() > 800 {
            send_batch(net, connections, sent, &data)?;
            sent = 0;
            data.clear();
        }
    }
    if sent > 0 {
        send_batch(net, connections, sent, &data)?;
    }
    if !hidden.is_empty() {
        let mut output = Writes::new(Vec::with_capacity(hidden.len() * 4 + 4));
        type_io::write_int_seq(&mut output, &hidden)?;
        let frame = Frame::Packet {
            id: RpcId::HiddenSnapshot as u8,
            payload: output.into_inner(),
        };
        net.provider.send_selected(
            connections.expect("Fog snapshots target a concrete team"),
            &frame,
            false,
        )?;
    }
    Ok(())
}
pub fn write_entity_snapshots(
    net: &mut Net,
    logic: &mut Logic,
    registry: &ContentRegistry,
    resolver: &dyn PlayerUnitResolver,
) -> io::Result<()> {
    let entities = logic.world.sync_entities.copy();
    if logic.state.rules.fog {
        // Source iterates Team.all, including inactive teams, in ordinal order.
        let mut connections = Vec::new();
        for team in 0..=u8::MAX {
            connections.clear();
            // `Team.data()` in the source creates missing TeamData entries;
            // retain that side effect while borrowing the existing player list
            // directly instead of cloning it for every ordinal team.
            let players = logic.state.teams.get_mut(team).players.as_slice();
            for &id in players {
                if logic.players.player(id).local {
                    continue;
                }
                net.connections
                    .values()
                    .find(|connection| connection.player == Some(id) && connection.has_connected)
                    .map(|connection| connections.push(connection.id));
            }
            if !connections.is_empty() {
                write_entities(
                    net,
                    logic,
                    &entities,
                    Some(&connections),
                    Some(team),
                    registry,
                    resolver,
                )?;
            }
        }
    } else {
        write_entities(net, logic, &entities, None, None, registry, resolver)?;
    }
    let mut player_ids = Vec::new();
    logic.players.player_group.copy_into(&mut player_ids);
    for player in player_ids {
        if let Some(connection) = net.connections.values().find(|connection| {
            connection.player == Some(player)
                && connection.has_connected
                && !connection.local_entities.is_empty()
        }) {
            let id = connection.id;
            // Clone only the entity references, after releasing the provider
            // lookup borrow. The source's local entity list is per-connection
            // and must retain its exact order.
            let entities = connection.local_entities.clone();
            write_entities(net, logic, &entities, Some(&[id]), None, registry, resolver)?;
        }
    }
    Ok(())
}

// Source: core/src/mindustry/core/NetClient.java:entitySnapshot,readSyncEntity
// Source: core/src/mindustry/io/TypeIO.java:readUnitContainer
pub fn read_entity_snapshot(
    logic: &mut Logic,
    packet: &RpcPacket,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
) -> io::Result<()> {
    let (amount, data) =
        packet.read(|input| Ok((input.read_i16()?, type_io::read_bytes(input)?)))?;
    services
        .net_client
        .as_mut()
        .expect("Client snapshots require canonical NetClient")
        .received_snapshot();
    let mut input = crate::io::data::Reads::new(data.as_slice());
    for _ in 0..amount {
        read_sync_entity(logic, &mut input, services)?;
    }
    Ok(())
}
pub fn read_unit_spawn(
    logic: &mut Logic,
    packet: &RpcPacket,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
) -> io::Result<()> {
    packet.read(|input| {
        let id = input.read_i32()?;
        let class = input.read_u8()?;
        let used = services
            .net_client
            .as_ref()
            .expect("Client UnitSpawn requires NetClient")
            .is_entity_used(id);
        let registry = services.registry;
        let local_player = services
            .local_player_id
            .expect("Network client owns local Player");
        let result = crate::io::entity_sync::read_unit_sync_container(
            id,
            class,
            logic,
            registry,
            input,
            local_player,
            super::net::now_millis(),
            used,
            services,
        )?;
        if result.added {
            services
                .net_client
                .as_mut()
                .unwrap()
                .add_removed_entity(result.reference.id());
        }
        Ok(())
    })
}
pub fn read_sync_entity(
    logic: &mut Logic,
    input: &mut crate::io::data::Reads<impl std::io::Read>,
    services: &mut crate::core::runtime_context::RuntimeServices<'_>,
) -> io::Result<()> {
    use crate::io::player_serialization;
    let id = input.read_i32()?;
    let class = input.read_u8()?;
    let now = super::net::now_millis();
    let local_player = services
        .local_player_id
        .expect("Network client owns local Player");
    let used = services
        .net_client
        .as_ref()
        .expect("Client snapshots require canonical NetClient")
        .is_entity_used(id);
    let existing = logic.world.sync_entities.get_by_id(id);
    let local_missing = existing.is_none() && id == local_player;
    let player_packet = matches!(&existing, Some(SyncEntity::Player(_)))
        || local_missing
        || (existing.is_none() && class == player_serialization::PLAYER_CLASS_ID);
    if player_packet {
        let (reference, created, add) = match existing {
            Some(SyncEntity::Player(reference)) => (reference, false, false),
            None if local_missing => (
                logic.players.player(local_player).reference.clone(),
                false,
                true,
            ),
            None => (logic.players.create_pending(id), true, !used),
            _ => unreachable!("Existing non-Player entities keep their actual class"),
        };
        let result = player_serialization::read_player_sync(
            logic.players.resolve_handle_mut(&reference),
            &mut logic.world,
            &mut logic.units,
            input,
            &logic.state.rules,
            now,
            services.player_units,
        );
        if let Err(error) = result {
            if created {
                logic.players.retain_pending(&reference);
            }
            return Err(error);
        }
        if created {
            player_serialization::snap_player_sync(
                logic.players.resolve_handle_mut(&reference),
                now,
            );
        }
        if add {
            logic.players.add_pending(&reference);
            services
                .net_client
                .as_mut()
                .unwrap()
                .add_removed_entity(reference.id());
        } else if created {
            logic.players.retain_pending(&reference);
        }
    } else {
        let unit_packet = matches!(&existing, Some(SyncEntity::Unit(_)))
            || (existing.is_none() && !matches!(class, 10 | 13 | 14 | 35));
        let registry = services.registry;
        if unit_packet {
            let result = crate::io::entity_sync::read_unit_sync_entity(
                id,
                class,
                logic,
                registry,
                input,
                local_player,
                now,
                used,
                services,
            )?;
            if result.added {
                services
                    .net_client
                    .as_mut()
                    .unwrap()
                    .add_removed_entity(result.reference.id());
            }
        } else {
            let result = crate::io::world_entity_sync::read_world_entity_sync(
                class,
                id,
                &mut logic.world,
                &mut logic.weather,
                registry,
                input,
                now,
                used,
            )?;
            if result.added {
                services.net_client.as_mut().unwrap().add_removed_entity(id);
            }
        }
    }
    Ok(())
}
