// Source: core/src/mindustry/core/NetServer.java (custom packet and logic-data RPCs)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    core::{Logic, net_server::NetServer, runtime_context::RuntimeServices},
    ctype::ContentType,
    io::type_io,
    net::{arc_net_provider::ConnectionId, rpc::RpcPacket, rpc_schema::RpcId},
};
use std::{cell::RefCell, io, rc::Rc};

enum ServerPacket {
    Text(Option<String>, Option<String>),
    Binary(Option<String>, Vec<u8>),
    LogicData(Option<String>, type_io::Object),
    DebugStatus,
}

pub fn handles_server(id: RpcId) -> bool {
    matches!(
        id,
        RpcId::ServerPacketReliable
            | RpcId::ServerPacketUnreliable
            | RpcId::ServerBinaryPacketReliable
            | RpcId::ServerBinaryPacketUnreliable
            | RpcId::ClientLogicDataReliable
            | RpcId::ClientLogicDataUnreliable
            | RpcId::RequestDebugStatus
    )
}

/// Both desktop hosting and the dedicated server enter the same generated reader.
/// Bind the sender once; callbacks retain the original Player even if its group changes.
pub fn read_server_packet(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    connection: ConnectionId,
    packet: &RpcPacket,
) -> io::Result<()> {
    let packet = match packet.id {
        RpcId::ServerPacketReliable | RpcId::ServerPacketUnreliable => {
            let (packet_type, contents) = packet
                .read(|input| Ok((type_io::read_string(input)?, type_io::read_string(input)?)))?;
            ServerPacket::Text(packet_type, contents)
        }
        RpcId::ServerBinaryPacketReliable | RpcId::ServerBinaryPacketUnreliable => {
            let (packet_type, contents) = packet
                .read(|input| Ok((type_io::read_string(input)?, type_io::read_bytes(input)?)))?;
            ServerPacket::Binary(packet_type, contents)
        }
        RpcId::ClientLogicDataReliable | RpcId::ClientLogicDataUnreliable => {
            let (channel, value) = packet.read(|input| {
                let channel = type_io::read_string(input)?;
                let value = type_io::read_object_net(
                    input,
                    &logic.world,
                    &logic.units,
                    services.registry,
                    &|key| {
                        let content = match key.content_type {
                            ContentType::Block => &logic.world.block(key.id).content,
                            ContentType::Item => &logic.world.items[key.id as usize].unlockable,
                            ContentType::Liquid => &logic.world.liquids[key.id as usize].unlockable,
                            ContentType::Unit => &logic.units.unit_type(key.id).unlockable,
                            ContentType::Status => {
                                &logic.units.status_effects[key.id as usize].unlockable
                            }
                            ContentType::Weather => {
                                &logic.weather.definitions[key.id as usize].unlockable
                            }
                            ContentType::Planet => &services.planets[key.id as usize].unlockable,
                            ContentType::Sector => &services.presets[key.id as usize].unlockable,
                            ContentType::Team => {
                                return Ok(services
                                    .registry
                                    .team_entry(key.id)
                                    .ok_or_else(|| {
                                        io::Error::new(
                                            io::ErrorKind::InvalidData,
                                            "Missing TeamEntry owner",
                                        )
                                    })?
                                    .tech_node
                                    .is_some());
                            }
                            kind => unreachable!("{kind} is not registered unlockable content"),
                        };
                        Ok(content.tech_node.is_some())
                    },
                )?;
                Ok((channel, value))
            })?;
            ServerPacket::LogicData(channel, value)
        }
        RpcId::RequestDebugStatus => {
            packet.read(|_| Ok(()))?;
            ServerPacket::DebugStatus
        }
        _ => unreachable!("custom server packet reader only receives its registered RPCs"),
    };
    // Generated handled() decodes first; handleServer then checks the current
    // connection and takes its actual player before invoking the method body.
    let session = services.net.connections.reference(connection);
    let player_id = session
        .borrow()
        .player
        .filter(|_| !session.borrow().kicked);
    let Some(player_id) = player_id else {
        return Ok(());
    };
    let player = logic.players.player(player_id).reference.clone();
    match packet {
        ServerPacket::Text(packet_type, contents) => {
            let Some(packet_type) = packet_key(packet_type.as_deref()) else {
                return Ok(());
            };
            NetServer::server_packet(logic, services, &player, packet_type, contents.as_deref())
        }
        ServerPacket::Binary(packet_type, contents) => {
            let Some(packet_type) = packet_key(packet_type.as_deref()) else {
                return Ok(());
            };
            NetServer::server_binary_packet(
                logic,
                services,
                &player,
                packet_type,
                &Rc::new(RefCell::new(contents)),
            )
        }
        ServerPacket::LogicData(channel, value) => {
            let Some(channel) = packet_key(channel.as_deref()) else {
                return Ok(());
            };
            NetServer::client_logic_data(
                logic,
                services,
                &player,
                channel,
                &Rc::new(RefCell::new(value)),
            )
        }
        ServerPacket::DebugStatus => {
            services
                .net_server
                .request_debug_status(services.net, logic, connection)
        }
    }
}

/// A null ObjectMap key has no listener and is ignored by the generated body.
pub fn packet_key(key: Option<&str>) -> Option<&str> {
    key
}
