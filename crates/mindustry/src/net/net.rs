// Source: core/src/mindustry/net/Net.java
// Source: core/src/mindustry/net/ArcNetProvider.java (server listener)
use super::{
    administration::Administration,
    arc_net_provider::{
        ArcNetProvider, ConnectionId, DisconnectReason, Frame, PeerAddress, TransportEvent,
    },
    host::Host,
    net_connection::{ConnectionStore, NetConnection},
    packet::{PRIORITY_HIGH, PRIORITY_LOW, PacketCodec},
    packets::{ConnectPacket, ConnectPacketRef, KickReason, StreamBegin, StreamChunk},
    rpc::RpcPacket,
    rpc_schema::{RpcId, RpcLocation},
    streamable::{IncrementalStream, StreamBuilder, Streamable},
    validate_exception::ValidateException,
};
use crate::io::{
    data::{Reads, Writes},
    type_io,
};
use std::{
    collections::{HashMap, VecDeque},
    io,
    net::SocketAddr,
    time::{SystemTime, UNIX_EPOCH},
};

pub const PACKET_ID_STREAM_BEGIN: u8 = 0;
pub const PACKET_ID_STREAM_CHUNK: u8 = 1;
pub const PACKET_ID_WORLD_STREAM: u8 = 2;
pub const PACKET_ID_CONNECT: u8 = 3;
pub const PACKET_ID_ASSET_REQUIREMENT_STREAM: u8 = 4;
pub const PACKET_ID_ASSET_STREAM: u8 = 5;
pub const PACKET_ID_TEXTURE_STREAM: u8 = 6;

enum ReceivedPacket {
    /// A registered packet received by the wrong endpoint. Java's
    /// `handleClientReceived`/`handleServerReceived` silently drops these after
    /// `Packet.allow(...)` rather than treating them as a protocol failure.
    Ignored,
    StreamBegin(StreamBegin),
    StreamChunk(StreamChunk),
    Connect(ConnectPacket),
    Rpc(RpcPacket),
}

pub enum NetEvent {
    DosBlacklisted {
        connection: ConnectionId,
        addresses: Vec<String>,
    },
    ConnectFailed {
        host: String,
        port: u16,
        error: io::Error,
    },
    Connected {
        connection: ConnectionId,
        address: PeerAddress,
        server: bool,
    },
    Disconnected {
        connection: ConnectionId,
        reason: DisconnectReason,
        server: bool,
    },
    ConnectPacket {
        connection: ConnectionId,
        packet: ConnectPacketRef,
    },
    Rpc {
        connection: Option<ConnectionId>,
        packet: RpcPacket,
    },
    StreamBegin {
        begin: StreamBegin,
        incremental: Option<IncrementalStream>,
    },
    StreamProgress {
        id: i32,
        progress: f32,
    },
    Stream(Streamable),
    ProtocolError {
        connection: Option<ConnectionId>,
        address: PeerAddress,
        error: io::Error,
        server: bool,
    },
}

enum CurrentStream {
    Receiving(i32),
    // Net.handleClientReceived removes the incremental builder from streams,
    // but getCurrentStream still exposes it after IncrementalStream.finish().
    FinishedIncremental(StreamBuilder),
}

pub struct Net {
    pub provider: ArcNetProvider,
    pub connections: ConnectionStore,
    /// ArcNetProvider caches this Config value on the application update thread.
    pub packet_spam_limit: i32,
    active: bool,
    server: bool,
    client_loaded: bool,
    packet_queue: VecDeque<RpcPacket>,
    streams: HashMap<i32, StreamBuilder>,
    current_stream: Option<CurrentStream>,
    transport_pending: VecDeque<TransportEvent>,
    event_pending: VecDeque<NetEvent>,
}
impl Default for Net {
    fn default() -> Self {
        Self::new(ArcNetProvider::new())
    }
}
impl Net {
    pub fn new(provider: ArcNetProvider) -> Self {
        Self {
            provider,
            connections: ConnectionStore::default(),
            packet_spam_limit: 300,
            active: false,
            server: false,
            client_loaded: false,
            packet_queue: VecDeque::new(),
            streams: HashMap::new(),
            current_stream: None,
            transport_pending: VecDeque::new(),
            event_pending: VecDeque::new(),
        }
    }
    pub fn active(&self) -> bool {
        self.active
    }
    pub fn server(&self) -> bool {
        self.server && self.active
    }
    pub fn client(&self) -> bool {
        !self.server && self.active
    }
    pub fn client_loaded(&self) -> bool {
        self.client_loaded
    }
    /// Retires one completed server session, including a transport notification
    /// already queued when sync() discovered the closed connection first.
    pub fn complete_disconnection(&mut self, id: ConnectionId) {
        self.provider.complete_server_disconnection(id);
        self.transport_pending.retain(|event| !matches!(event, TransportEvent::Disconnected { id: pending, server: true, .. } if *pending == id));
        self.event_pending.retain(|event| !matches!(event, NetEvent::Disconnected { connection, server: true, .. } if *connection == id));
        self.connections.remove(&id);
    }
    fn validation_error(error: &io::Error) -> Option<&ValidateException> {
        let cause = error.get_ref()?;
        // Net.handleServerReceived accepts ValidateException directly or as
        // the immediate cause of the generated packet handler's exception.
        cause.downcast_ref::<ValidateException>().or_else(|| {
            let inner: &(dyn std::error::Error + 'static) = match cause.downcast_ref::<io::Error>() {
                Some(wrapper) => wrapper.get_ref()?,
                None => cause.source()?,
            };
            inner.downcast_ref::<ValidateException>()
        })
    }
    pub fn is_validation_error(error: &io::Error) -> bool {
        Self::validation_error(error).is_some()
    }
    /// Net rejects invalid actions without counting them as packet errors.
    /// ArcNetProvider applies the same two-second rule to ConnectPacket and RPCs.
    pub fn handle_server_error(&mut self, id: ConnectionId, error: &io::Error) -> io::Result<()> {
        if let Some(validation) = Self::validation_error(error) {
            let player = match validation.player {
                Some(id) => format!("Player#{id}"),
                None => "null".to_owned(),
            };
            crate::arc::util::log::debug!("Validation failed for '{player}': {validation}");
            return Ok(());
        }
        let mut connection = self.connections.get_mut(&id).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotConnected,
                "Packet error has no connection",
            )
        })?;
        let now = now_millis();
        let action = if now - connection.last_error_time < 2000 {
            self.provider.disconnect(id, DisconnectReason::Error)?;
            "Closing connection due to error"
        } else {
            connection.last_error_time = now;
            "Error reading packet from connection"
        };
        crate::arc::util::log::error!(
            "{action}: {} / {}: {error}",
            connection.address,
            connection.uuid
        );
        Ok(())
    }
    pub fn current_stream(&self) -> Option<&StreamBuilder> {
        match self.current_stream.as_ref()? {
            CurrentStream::Receiving(id) => self.streams.get(id),
            CurrentStream::FinishedIncremental(builder) => Some(builder),
        }
    }
    pub fn set_client_loaded(&mut self, loaded: bool) -> Vec<NetEvent> {
        self.client_loaded = loaded;
        if loaded {
            self.packet_queue
                .drain(..)
                .map(|packet| NetEvent::Rpc {
                    connection: None,
                    packet,
                })
                .collect()
        } else {
            self.packet_queue.clear();
            Vec::new()
        }
    }
    pub fn set_client_connected(&mut self) {
        self.active = true;
        self.server = false;
    }
    #[cfg(test)]
    pub(crate) fn set_server_hosted(&mut self) {
        self.active = true;
        self.server = true;
    }
    pub fn connect(&mut self, address: SocketAddr) -> io::Result<()> {
        self.connect_host(address.ip().to_string(), address.port())
    }
    pub fn connect_host(&mut self, host: String, port: u16) -> io::Result<()> {
        self.streams.clear();
        self.current_stream = None;
        if self.active {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "alreadyconnected",
            ));
        }
        self.provider.connect_host(host, port)?;
        self.active = true;
        self.server = false;
        Ok(())
    }
    pub fn host(&mut self, address: SocketAddr, host: Host) -> io::Result<SocketAddr> {
        let bound = self.provider.host_server(address, host)?;
        self.active = true;
        self.server = true;
        Ok(bound)
    }
    pub fn send(&mut self, frame: &Frame, reliable: bool) -> io::Result<()> {
        if self.server() {
            self.provider.send_all(frame, reliable)
        } else {
            self.provider.send_client(frame, reliable)
        }
    }
    pub fn send_to(&mut self, id: ConnectionId, frame: &Frame, reliable: bool) -> io::Result<()> {
        self.provider.send_to(id, frame, reliable)
    }
    pub fn send_rpc(&mut self, packet: &RpcPacket) -> io::Result<()> {
        self.send(&packet.frame(), packet.schema().reliable)
    }
    pub fn send_rpc_to(&mut self, id: ConnectionId, packet: &RpcPacket) -> io::Result<()> {
        self.provider
            .send_to(id, &packet.frame(), packet.schema().reliable)
    }
    pub fn invokes_locally(&self, id: RpcId) -> bool {
        let called = id.schema().called;
        called != RpcLocation::None
            && (!self.active
                || called == RpcLocation::Both
                || (self.server() && called == RpcLocation::Server)
                || (self.client() && called == RpcLocation::Client))
    }
    pub fn transmits(&self, id: RpcId) -> bool {
        let targets = id.schema().targets;
        self.active
            && (targets == RpcLocation::Both
                // Java @Remote.targets is the source location (`This -> Remote`);
                // server-source calls are sent by the server to clients,
                // while client-source calls are sent by clients to the server.
                || (self.server() && targets == RpcLocation::Server)
                || (self.client() && targets == RpcLocation::Client))
    }
    /// Generated Call builds and serializes its packet only after the local body,
    /// and does not touch serializers at all for an offline invocation.
    pub fn generated_call(
        &mut self,
        id: RpcId,
        local_body: impl FnOnce() -> io::Result<()>,
        encode: impl FnOnce() -> io::Result<RpcPacket>,
    ) -> io::Result<()> {
        if self.invokes_locally(id) {
            local_body()?;
        }
        if self.transmits(id) {
            self.send_rpc(&encode()?)?;
        }
        Ok(())
    }
    /// The local body runs before the socket send, preserving CallGenerator order.
    pub fn call(
        &mut self,
        packet: &RpcPacket,
        local_body: impl FnOnce() -> io::Result<()>,
    ) -> io::Result<()> {
        if self.invokes_locally(packet.id) {
            local_body()?;
        }
        if self.transmits(packet.id) {
            self.send_rpc(packet)?;
        }
        Ok(())
    }
    /// Called after the canonical action validates and executes; `packet` includes
    /// its canonical caller Player argument, serialized for server-to-client delivery.
    pub fn forward_rpc(&mut self, sender: ConnectionId, packet: &RpcPacket) -> io::Result<()> {
        let schema = packet.schema();
        if !schema.forward {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "RPC is not declared forwardable",
            ));
        }
        if matches!(schema.called, RpcLocation::Client | RpcLocation::Both) {
            self.provider
                .send_except(sender, &packet.frame(), schema.reliable)
        } else {
            self.provider.send_all(&packet.frame(), schema.reliable)
        }
    }
    pub fn send_connect(&mut self, packet: &ConnectPacket, build: i32) -> io::Result<()> {
        let mut output = Writes::new(Vec::new());
        packet.write_with_build(&mut output, build)?;
        self.provider.send_client(
            &Frame::Packet {
                id: PACKET_ID_CONNECT,
                payload: output.into_inner(),
            },
            true,
        )
    }
    pub fn kick(&mut self, id: ConnectionId, reason: KickReason) -> io::Result<()> {
        let packet = RpcPacket::new(RpcId::Kick2, |output| output.write_u8(reason as u8))?;
        self.send_rpc_to(id, &packet)?;
        self.connections.get_mut(&id).unwrap().kicked = true;
        self.provider.kick_disconnect(id)
    }
    pub fn kick_message(&mut self, id: ConnectionId, reason: &str) -> io::Result<()> {
        let packet = RpcPacket::new(RpcId::Kick, |output| {
            type_io::write_string(output, Some(reason))
        })?;
        self.send_rpc_to(id, &packet)?;
        self.connections.get_mut(&id).unwrap().kicked = true;
        self.provider.kick_disconnect(id)
    }
    pub fn close_server(&mut self) -> io::Result<()> {
        let ids = self
            .provider
            .connections()
            .map(|connection| connection.id)
            .collect::<Vec<_>>();
        let kick = RpcPacket::new(RpcId::Kick2, |output| {
            output.write_u8(KickReason::ServerClose as u8)
        })?;
        let sent = self.provider.send_selected(&ids, &kick.frame(), true);
        let closed = self.provider.close_server();
        self.server = false;
        self.active = false;
        sent.and(closed)
    }
    pub fn disconnect(&mut self) -> io::Result<()> {
        self.server = false;
        self.active = false;
        for stream in self.streams.values() {
            stream.close();
        }
        self.current_stream = None;
        self.provider.disconnect_client()
    }
    pub fn dispose(&mut self) -> io::Result<()> {
        self.server = false;
        self.active = false;
        for stream in self.streams.values() {
            stream.close();
        }
        self.streams.clear();
        self.current_stream = None;
        self.provider.dispose()
    }
    /// Delivers one application event before decoding the next packet. A world
    /// reload or connect-confirm handler can change priority gates between frames.
    pub fn poll_next(&mut self, admins: &Administration) -> io::Result<Option<NetEvent>> {
        if let Some(event) = self.event_pending.pop_front() {
            return Ok(Some(event));
        }
        if self.transport_pending.is_empty() {
            self.transport_pending.extend(self.provider.poll(admins)?);
        }
        while let Some(event) = self.transport_pending.pop_front() {
            let mut events = Vec::new();
            match event {
                TransportEvent::FrameworkReceived { id, server } => {
                    if server {
                        self.check_packet_rate(id, &mut events)?;
                    }
                }
                TransportEvent::ConnectFailed { host, port, error } => {
                    self.active = false;
                    self.server = false;
                    events.push(NetEvent::ConnectFailed { host, port, error });
                }
                TransportEvent::Connected {
                    id,
                    address,
                    server,
                } => {
                    if server {
                        let mut session = NetConnection::new(id, address.session_address(), now_millis());
                        session.udp_address = self.provider.connection_info(id)
                            .and_then(|peer| peer.address_udp).map(|address| address.ip());
                        self.connections.insert(id, session);
                    }
                    events.push(NetEvent::Connected {
                        connection: id,
                        address,
                        server,
                    });
                }
                TransportEvent::Disconnected { id, reason, server } => {
                    events.push(NetEvent::Disconnected {
                        connection: id,
                        reason,
                        server,
                    })
                }
                TransportEvent::ProtocolError {
                    id,
                    address,
                    error,
                    server,
                } => events.push(NetEvent::ProtocolError {
                    connection: id,
                    address,
                    error,
                    server,
                }),
                TransportEvent::UdpDecodeError {
                    id,
                    address,
                    error,
                    server,
                } => {
                    self.handle_decode_error(
                        id, PeerAddress::Socket(address), error, false, server, &mut events,
                    )?;
                }
                TransportEvent::Received {
                    id,
                    frame,
                    address,
                    server,
                    reliable,
                } => {
                    let packet = match decode_received(frame, server) {
                        Ok(packet) => packet,
                        Err(error) => {
                            self.handle_decode_error(
                                Some(id),
                                address,
                                error,
                                reliable,
                                server,
                                &mut events,
                            )?;
                            self.event_pending.extend(events);
                            if let Some(event) = self.event_pending.pop_front() {
                                return Ok(Some(event));
                            }
                            continue;
                        }
                    };
                    if server && !self.check_packet_rate(id, &mut events)? {
                        self.event_pending.extend(events);
                        return Ok(self.event_pending.pop_front());
                    }
                    if let Err(error) = self.handle_received(id, packet, server, &mut events) {
                        if server {
                            self.provider.disconnect(id, DisconnectReason::Error)?;
                        } else {
                            self.provider.disconnect_client()?;
                        }
                        events.push(NetEvent::ProtocolError {
                            connection: Some(id),
                            address,
                            error,
                            server,
                        });
                    }
                }
            }
            self.event_pending.extend(events);
            if let Some(event) = self.event_pending.pop_front() {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }
    fn handle_decode_error(
        &mut self,
        id: Option<ConnectionId>,
        address: PeerAddress,
        error: io::Error,
        reliable: bool,
        server: bool,
        events: &mut Vec<NetEvent>,
    ) -> io::Result<()> {
        if !reliable {
            if server {
                // Server.update logs UDP deserialization errors without closing
                // the sender or forwarding a packet to its listeners.
                crate::arc::util::log::error!("Error reading UDP from connection {address}: {error}");
                return Ok(());
            }
            if self.client() && self.provider.allow_client_udp_error(&error) {
                return Ok(());
            }
        }
        if server {
            self.provider
                .disconnect(id.unwrap(), DisconnectReason::Error)?;
        } else {
            self.provider.disconnect_client()?;
        }
        events.push(NetEvent::ProtocolError {
            connection: id,
            address,
            error,
            server,
        });
        Ok(())
    }
    fn check_packet_rate(
        &mut self,
        id: ConnectionId,
        events: &mut Vec<NetEvent>,
    ) -> io::Result<bool> {
        if self.packet_spam_limit > 0 {
            let mut connection = self.connections.get_mut(&id).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotConnected,
                    "Packet has no registered server session",
                )
            })?;
            if !connection
                .packet_rate
                .allow(now_millis(), 3000, self.packet_spam_limit)
            {
                let mut addresses = vec![connection.address.clone()];
                if let Some(address) = self
                    .provider
                    .connection_info(id)
                    .and_then(|connection| connection.address_udp)
                {
                    addresses.push(address.ip().to_string());
                }
                self.provider.disconnect(id, DisconnectReason::Closed)?;
                self.transport_pending.retain(|event| !matches!(event,
                    TransportEvent::Received { id: pending, server: true, .. }
                    | TransportEvent::FrameworkReceived { id: pending, server: true } if *pending == id));
                events.push(NetEvent::DosBlacklisted {
                    connection: id,
                    addresses,
                });
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Batch drain for consumers that do not execute state-changing handlers.
    /// Application loops use poll_next and handle each event before the next call.
    pub fn poll(&mut self, admins: &Administration) -> io::Result<Vec<NetEvent>> {
        let mut events = Vec::new();
        while let Some(event) = self.poll_next(admins)? {
            events.push(event);
        }
        Ok(events)
    }
    fn handle_received(
        &mut self,
        sender: ConnectionId,
        packet: ReceivedPacket,
        server: bool,
        events: &mut Vec<NetEvent>,
    ) -> io::Result<()> {
        match packet {
            ReceivedPacket::Ignored => {}
            ReceivedPacket::StreamBegin(begin) => {
                if !matches!(
                    begin.type_id as u8,
                    PACKET_ID_WORLD_STREAM
                        | PACKET_ID_ASSET_REQUIREMENT_STREAM
                        | PACKET_ID_ASSET_STREAM
                        | PACKET_ID_TEXTURE_STREAM
                ) {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "StreamBegin type is not a registered Streamable",
                    ));
                }
                let mut builder =
                    StreamBuilder::new(begin, begin.type_id as u8 == PACKET_ID_ASSET_STREAM);
                let incremental = builder.take_incremental_stream();
                self.current_stream = Some(CurrentStream::Receiving(begin.id));
                self.streams.insert(begin.id, builder);
                events.push(NetEvent::StreamBegin { begin, incremental });
            }
            ReceivedPacket::StreamChunk(chunk) => {
                let builder = self.streams.get_mut(&chunk.id).ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Received stream chunk without a StreamBegin beforehand",
                    )
                })?;
                builder.add(&chunk.data);
                events.push(NetEvent::StreamProgress {
                    id: builder.id,
                    progress: builder.progress(),
                });
                if builder.is_done() {
                    let builder = self.streams.remove(&chunk.id).unwrap();
                    if builder.incremental {
                        builder.finish();
                        if matches!(self.current_stream, Some(CurrentStream::Receiving(id)) if id == chunk.id) {
                            self.current_stream = Some(CurrentStream::FinishedIncremental(builder));
                        }
                    } else {
                        events.push(NetEvent::Stream(builder.build()));
                        self.current_stream = None;
                    }
                }
            }
            ReceivedPacket::Connect(packet) => {
                events.push(NetEvent::ConnectPacket {
                    connection: sender,
                    packet: ConnectPacketRef::new(packet),
                });
            }
            ReceivedPacket::Rpc(packet) => {
                let schema = packet.schema();
                if server {
                    let connection = self.connections.get(&sender).ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::NotConnected,
                            "RPC has no registered connection",
                        )
                    })?;
                    // Every generated server handler starts with
                    // `if(con.player == null || con.kicked) return`.  Keep the
                    // same admission gate here, including for high priority
                    // handshake packets; connect_packet installs the canonical
                    // player before any such packet can be valid.
                    if (connection.has_connected || schema.priority == PRIORITY_HIGH)
                        && connection.player_handle.is_some()
                        && !connection.kicked
                    {
                        events.push(NetEvent::Rpc {
                            connection: Some(sender),
                            packet,
                        });
                    }
                } else if self.client_loaded || schema.priority == PRIORITY_HIGH {
                    events.push(NetEvent::Rpc {
                        connection: None,
                        packet,
                    });
                } else if schema.priority != PRIORITY_LOW {
                    self.packet_queue.push_back(packet);
                }
            }
        }
        Ok(())
    }
}

/// PacketSerializer.read runs before Net's application handlers in Arc. Keep
/// these codec failures separate from stream state and generated RPC failures.
fn decode_received(frame: Frame, server: bool) -> io::Result<ReceivedPacket> {
    let Frame::Packet { id, payload } = frame else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Framework packet escaped Arc transport",
        ));
    };
    let mut input = Reads::new(payload.as_slice());
    let packet = match id {
        PACKET_ID_STREAM_BEGIN => {
            if server {
                return Ok(ReceivedPacket::Ignored);
            }
            ReceivedPacket::StreamBegin(StreamBegin::read(&mut input)?)
        }
        PACKET_ID_STREAM_CHUNK => {
            if server {
                return Ok(ReceivedPacket::Ignored);
            }
            ReceivedPacket::StreamChunk(StreamChunk::read(&mut input)?)
        }
        PACKET_ID_CONNECT => {
            if !server {
                return Ok(ReceivedPacket::Ignored);
            }
            ReceivedPacket::Connect(ConnectPacket::read(&mut input)?)
        }
        0..=6 => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid built-in packet {id} for endpoint"),
            ));
        }
        _ => {
            let id = RpcId::from_packet_id(id)?;
            let schema = id.schema();
            if !schema.allow(server) {
                return Ok(ReceivedPacket::Ignored);
            }
            return Ok(ReceivedPacket::Rpc(RpcPacket { id, data: payload }));
        }
    };
    if input.position() as usize != payload.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Trailing built-in packet bytes",
        ));
    }
    Ok(packet)
}

pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}
