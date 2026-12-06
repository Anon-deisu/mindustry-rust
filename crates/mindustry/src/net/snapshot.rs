// Source: core/src/mindustry/core/NetServer.java:writeEntity,writeEntitySnapshotsAll,writeEntitySnapshotsTeam,writeCustomEntitySnapshot
// Source: core/src/mindustry/entities/comp/UnitComp.java:isSyncHidden
use crate::{
    TeamId,
    content::ContentRegistry,
    core::Logic,
    entities::sync_group::SyncEntity,
    io::{data::Writes, player_serialization::PlayerUnitResolver, type_io},
    net::{Net, arc_net_provider::ConnectionId, rpc::RpcPacket, rpc_schema::RpcId},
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
                fog: logic.state.rules.borrow().fog,
            };
            output.write_u8(writer.class_id(unit)?)?;
            crate::io::entity_sync::write_unit_sync(
                unit,
                &logic.world,
                &logic.units,
                logic.state.rules.borrow().fog,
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
    let packet = RpcPacket::new(RpcId::EntitySnapshot, |output| {
        output.write_i16(amount)?;
        type_io::write_bytes(output, data)
    })?;
    match connections {
        Some(connections) => net
            .provider
            .send_selected(connections, &packet.frame(), false),
        None => net.send_rpc(&packet),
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
    let mut data = Vec::new();
    let mut sent: i16 = 0;
    let mut hidden = Vec::new();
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
        let packet = RpcPacket::new(RpcId::HiddenSnapshot, |output| {
            type_io::write_int_seq(output, &hidden)
        })?;
        net.provider.send_selected(
            connections.expect("Fog snapshots target a concrete team"),
            &packet.frame(),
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
    if logic.state.rules.borrow().fog {
        // Source iterates Team.all, including inactive teams, in ordinal order.
        for team in 0..=u8::MAX {
            let players = logic.state.teams.get_mut(team).players.clone();
            let connections = players
                .iter()
                .filter(|&&id| !logic.players.player(id).local)
                .filter_map(|id| {
                    net.connections
                        .values()
                        .find(|connection| {
                            connection.player == Some(*id) && connection.has_connected
                        })
                        .map(|connection| connection.id)
                })
                .collect::<Vec<_>>();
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
    for player in logic.players.player_group.copy() {
        let local_entities = net
            .connections
            .values()
            .find(|connection| {
                connection.player == Some(player)
                    && connection.has_connected
                    && !connection.local_entities.is_empty()
            })
            .map(|connection| (connection.id, connection.local_entities.clone()));
        if let Some((id, entities)) = local_entities {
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
            &logic.state.rules.borrow(),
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
