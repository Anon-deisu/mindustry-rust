// Source: core/src/mindustry/core/NetServer.java (custom packet and logic-data RPCs)
// Source: core/src/mindustry/core/NetClient.java (custom text and binary RPCs)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    core::{Logic, net_server::NetServer, runtime_context::RuntimeServices},
    ctype::ContentType,
    entities::entity_pool::EntityHandle,
    io::type_io,
    modding::{
        script_host::GameHost,
        scripts::{ScriptError, Scripts},
    },
    net::{Net, arc_net_provider::ConnectionId, rpc::RpcPacket, rpc_schema::RpcId},
};
use std::{cell::RefCell, io, rc::Rc};

#[derive(Clone, Copy)]
pub enum PacketDestination {
    Server,
    Clients,
    Client(ConnectionId),
}

#[derive(Clone, Copy)]
pub enum PacketContents<'a> {
    Text(Option<&'a str>),
    Binary(&'a [u8]),
}

/// Generated clientPacket*/serverPacket* calls have no local body. The client
/// never writes a Player argument: the server injects the connection's Player.
pub fn send_custom_packet(
    net: &mut Net,
    destination: PacketDestination,
    reliable: bool,
    packet_type: Option<&str>,
    contents: PacketContents<'_>,
) -> io::Result<()> {
    use PacketContents::{Binary, Text};
    use PacketDestination::{Client, Clients, Server};
    let id = match (destination, contents, reliable) {
        (Server, Text(_), true) => RpcId::ServerPacketReliable,
        (Server, Text(_), false) => RpcId::ServerPacketUnreliable,
        (Server, Binary(_), true) => RpcId::ServerBinaryPacketReliable,
        (Server, Binary(_), false) => RpcId::ServerBinaryPacketUnreliable,
        (Clients | Client(_), Text(_), true) => RpcId::ClientPacketReliable,
        (Clients | Client(_), Text(_), false) => RpcId::ClientPacketUnreliable,
        (Clients | Client(_), Binary(_), true) => RpcId::ClientBinaryPacketReliable,
        (Clients | Client(_), Binary(_), false) => RpcId::ClientBinaryPacketUnreliable,
    };
    if !net.transmits(id) {
        return Ok(());
    }
    let packet = RpcPacket::new(id, |out| {
        type_io::write_string(out, packet_type)?;
        match contents {
            Text(text) => type_io::write_string(out, text),
            Binary(bytes) => type_io::write_bytes(out, bytes),
        }
    })?;
    match destination {
        Server | Clients => net.send_rpc(&packet),
        Client(connection) => net.send_rpc_to(connection, &packet),
    }
}

enum Payload {
    Text(Option<String>),
    Binary(Vec<u8>),
}

struct CustomPacket {
    packet_type: Option<String>,
    contents: Payload,
}

impl CustomPacket {
    fn read(packet: &RpcPacket) -> io::Result<Self> {
        packet.read(|input| {
            let packet_type = type_io::read_string(input)?;
            let contents = match packet.id {
                RpcId::ClientPacketReliable
                | RpcId::ClientPacketUnreliable
                | RpcId::ServerPacketReliable
                | RpcId::ServerPacketUnreliable => Payload::Text(type_io::read_string(input)?),
                RpcId::ClientBinaryPacketReliable
                | RpcId::ClientBinaryPacketUnreliable
                | RpcId::ServerBinaryPacketReliable
                | RpcId::ServerBinaryPacketUnreliable => {
                    Payload::Binary(type_io::read_bytes(input)?)
                }
                _ => unreachable!(),
            };
            Ok(Self {
                packet_type,
                contents,
            })
        })
    }

    fn dispatch(
        self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
        player: Option<&EntityHandle>,
    ) -> io::Result<()> {
        let Some(key) = self.packet_type.as_deref() else {
            return Ok(());
        };
        match self.contents {
            Payload::Text(text) => {
                let text = text.as_deref();
                if let Some(player) = player {
                    NetServer::server_packet(logic, services, player, key, text)?;
                } else {
                    services.net_client.as_deref_mut().unwrap().client_packet(
                        logic, services.net, key, text,
                    )?;
                }
                dispatch_script(logic, services, |scripts, host| {
                    scripts.dispatch_packet(host, player, key, PacketContents::Text(text))
                })
            }
            Payload::Binary(bytes) => {
                let bytes = Rc::new(RefCell::new(bytes));
                if let Some(player) = player {
                    NetServer::server_binary_packet(logic, services, player, key, &bytes)?;
                } else {
                    services.net_client.as_deref_mut().unwrap().client_binary_packet_ref(
                        logic, services.net, key, &bytes,
                    )?;
                }
                dispatch_script(logic, services, |scripts, host| {
                    scripts.dispatch_packet(host, player, key, PacketContents::Binary(&bytes.borrow()))
                })
            }
        }
    }
}

fn dispatch_script(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    dispatch: impl FnOnce(&mut Scripts, &mut GameHost<'_>) -> Result<(), ScriptError>,
) -> io::Result<()> {
    let Some(scripts) = services.script_runtime.as_deref_mut() else {
        return Ok(());
    };
    let mut cursor = 0;
    let mut host = GameHost::new(
        logic,
        services.registry,
        services.settings,
        services.script_bundle.unwrap(),
        Some(services.net),
        services.local_player_id,
        services.headless,
        scripts.event_hub(),
        &mut cursor,
    );
    dispatch(scripts, &mut host).map_err(io::Error::other)
}

pub fn read_client_packet(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    CustomPacket::read(packet)?.dispatch(logic, services, None)
}

enum ServerPacket {
    Custom(CustomPacket),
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
        RpcId::ServerPacketReliable
        | RpcId::ServerPacketUnreliable
        | RpcId::ServerBinaryPacketReliable
        | RpcId::ServerBinaryPacketUnreliable => ServerPacket::Custom(CustomPacket::read(packet)?),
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
        ServerPacket::Custom(packet) => packet.dispatch(logic, services, Some(&player)),
        ServerPacket::LogicData(channel, value) => {
            let Some(channel) = channel.as_deref() else {
                return Ok(());
            };
            let value = Rc::new(RefCell::new(value));
            NetServer::client_logic_data(logic, services, &player, channel, &value)?;
            dispatch_script(logic, services, |scripts, host| {
                scripts.dispatch_logic_data(host, &player, channel, &value.borrow())
            })
        }
        ServerPacket::DebugStatus => {
            services
                .net_server
                .request_debug_status(services.net, logic, connection)
        }
    }
}
