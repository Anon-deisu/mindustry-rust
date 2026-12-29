// Source: core/src/mindustry/net/ArcNetProvider.java
// Source: desktop/src/mindustry/desktop/steam/SNet.java
// Source: core/src/mindustry/net/NetConnection.java
// Source: Arc/extensions/arcnet/src/arc/net/Client.java
// Source: Arc/extensions/arcnet/src/arc/net/Server.java
// Source: Arc/extensions/arcnet/src/arc/net/Connection.java
// Source: Arc/extensions/arcnet/src/arc/net/TcpConnection.java
// Source: Arc/extensions/arcnet/src/arc/net/UdpConnection.java
// Source: Arc/extensions/arcnet/src/arc/net/NetSerializer.java
// Source: Arc/extensions/arcnet/src/arc/net/InputStreamSender.java
// Source: Arc/extensions/arcnet/src/arc/net/TcpIdleSender.java
// Source: Arc/extensions/arcnet/src/arc/net/DcReason.java
//! Socket ownership remains on the caller's network loop; `poll` performs the
//! same nonblocking reads, queued writes, registration and timers as Arc.update.
use super::{Frame, FrameworkMessage, read_frame, write_frame};
use crate::io::data::{Reads, Writes};
use crate::net::{
    Host,
    administration::{Administration, Ratekeeper},
    network_io,
    packet::PacketCodec,
    packets::{StreamBegin, StreamChunk},
};
use std::{
    collections::{HashMap, VecDeque},
    io::{self, Read, Write},
    net::{
        IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket,
    },
    rc::Rc,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};

pub type ConnectionId = i32;
pub const CLIENT_READ_BUFFER_SIZE: usize = 25_000;
pub const CLIENT_WRITE_BUFFER_SIZE: usize = 16_384;
pub const SERVER_READ_BUFFER_SIZE: usize = 16_384;
pub const SERVER_WRITE_BUFFER_SIZE: usize = CLIENT_READ_BUFFER_SIZE + 16_000;
/// ArcConnection overrides NetConnection.sendStream with InputStreamSender(1024).
pub const MAX_TCP_STREAM_CHUNK: usize = 1_024;
/// Vars.maxTcpSize used by NetConnection's immediate sendStream.
const MAX_STREAM_CHUNK: usize = 1_100;
pub const MULTICAST_GROUP: Ipv4Addr = Ipv4Addr::new(227, 2, 7, 7);
pub const MULTICAST_PORT: u16 = 20_151;
const MAX_DISCOVERY_RESPONSES: i32 = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisconnectReason {
    Timeout,
    Closed,
    Error,
}
impl DisconnectReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Timeout => "timeout",
            Self::Closed => "closed",
            Self::Error => "error",
        }
    }
}
/// The TCP peer and the authenticated platform peer have distinct address
/// spaces. A Steam account is not a socket address, even for the server list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PeerAddress {
    Socket(SocketAddr),
    Steam(i32),
}
impl PeerAddress {
    pub fn session_address(self) -> String {
        match self {
            Self::Socket(socket) => socket.ip().to_string(),
            Self::Steam(_) => self.to_string(),
        }
    }
}
impl std::fmt::Display for PeerAddress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Socket(address) => write!(f, "{address}"),
            Self::Steam(account) => write!(f, "steam:{account}"),
        }
    }
}
#[derive(Debug)]
pub enum TransportEvent {
    FrameworkReceived {
        id: ConnectionId,
        server: bool,
    },
    ConnectFailed {
        host: String,
        port: u16,
        error: io::Error,
    },
    Connected {
        id: ConnectionId,
        address: PeerAddress,
        server: bool,
    },
    Disconnected {
        id: ConnectionId,
        reason: DisconnectReason,
        server: bool,
    },
    Received {
        id: ConnectionId,
        frame: Frame,
        reliable: bool,
        server: bool,
        address: PeerAddress,
    },
    ProtocolError {
        id: Option<ConnectionId>,
        address: PeerAddress,
        error: io::Error,
        server: bool,
    },
    UdpDecodeError {
        id: Option<ConnectionId>,
        address: SocketAddr,
        error: io::Error,
        server: bool,
    },
}
#[derive(Clone, Copy, Debug)]
pub struct ConnectionInfo {
    pub id: ConnectionId,
    pub address_tcp: PeerAddress,
    pub address_udp: Option<SocketAddr>,
    pub return_trip_time: Duration,
    pub queued_tcp_bytes: usize,
}

/// The desktop transport supplies authenticated P2P sessions alongside the
/// existing Arc peers. Packet decoding and application events stay in Net.
pub trait PlatformTransport {
    fn connections(&self) -> Vec<ConnectionInfo>;
    fn connection_info(&self, id: ConnectionId) -> Option<ConnectionInfo>;
    fn client_connection(&self) -> Option<ConnectionInfo>;
    fn is_client(&self) -> bool;
    fn connect(&self, address: &str) -> io::Result<()>;
    fn send_to(&self, id: ConnectionId, frame: &Frame, reliable: bool) -> io::Result<()>;
    fn send_client(&self, frame: &Frame, reliable: bool) -> io::Result<()>;
    fn disconnect(&self, id: ConnectionId, reason: DisconnectReason);
    fn complete_server_disconnection(&self, id: ConnectionId);
    fn kick_disconnect(&self, id: ConnectionId);
    fn disconnect_client(&self);
    fn close_server(&self);
    fn drain_events(&self, events: &mut Vec<TransportEvent>);
}

/// Arc's two-byte unsigned big-endian TCP object envelope, independent of LZ4.
pub fn write_tcp_frame(frame: &Frame) -> io::Result<Vec<u8>> {
    let body = write_frame(frame, matches!(frame, Frame::Packet { id: 1, .. }))?;
    let length = u16::try_from(body.len()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "Arc TCP object exceeds unsigned short length",
        )
    })?;
    let mut bytes = Vec::with_capacity(body.len() + 2);
    bytes.extend_from_slice(&length.to_be_bytes());
    bytes.extend_from_slice(&body);
    Ok(bytes)
}

pub struct TcpFrameDecoder {
    buffer: Vec<u8>,
    read_limit: usize,
}
impl TcpFrameDecoder {
    pub fn new(read_limit: usize) -> Self {
        Self {
            buffer: Vec::new(),
            read_limit,
        }
    }
    pub fn push(&mut self, bytes: &[u8]) -> io::Result<Vec<Frame>> {
        self.buffer.extend_from_slice(bytes);
        let mut frames = Vec::new();
        let mut position = 0;
        while self.buffer.len() - position >= 2 {
            let length =
                u16::from_be_bytes([self.buffer[position], self.buffer[position + 1]]) as usize;
            if length == 0 || length > self.read_limit {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Invalid Arc TCP object length: {length}, read buffer {}",
                        self.read_limit
                    ),
                ));
            }
            if self.buffer.len() - position < length + 2 {
                break;
            }
            if let Some(frame) = read_frame(&self.buffer[position + 2..position + 2 + length])? {
                frames.push(frame);
            }
            position += length + 2;
        }
        self.buffer.drain(..position);
        Ok(frames)
    }
    pub fn buffered_bytes(&self) -> usize {
        self.buffer.len()
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Registration {
    AwaitTcp,
    AwaitUdp,
    Connected,
}
struct OutgoingStream {
    type_id: i8,
    data: Vec<u8>,
    position: usize,
    id: Option<i32>,
}
struct Peer {
    id: ConnectionId,
    server: bool,
    address: SocketAddr,
    udp_address: Option<SocketAddr>,
    socket: TcpStream,
    decoder: TcpFrameDecoder,
    write_buffer: VecDeque<u8>,
    write_limit: usize,
    registration: Registration,
    last_read: Instant,
    last_write: Instant,
    last_udp: Instant,
    started: Instant,
    last_registration: Option<Instant>,
    ping_id: i32,
    pending_ping: Option<(i32, Instant)>,
    rtt: Duration,
    streams: VecDeque<OutgoingStream>,
}
impl Peer {
    fn new(socket: TcpStream, id: ConnectionId, server: bool) -> io::Result<Self> {
        socket.set_nodelay(true)?;
        socket.set_nonblocking(true)?;
        let address = socket.peer_addr()?;
        let now = Instant::now();
        Ok(Self {
            id,
            server,
            address,
            udp_address: None,
            socket,
            decoder: TcpFrameDecoder::new(if server {
                SERVER_READ_BUFFER_SIZE
            } else {
                CLIENT_READ_BUFFER_SIZE
            }),
            write_buffer: VecDeque::new(),
            write_limit: if server {
                SERVER_WRITE_BUFFER_SIZE
            } else {
                CLIENT_WRITE_BUFFER_SIZE
            },
            registration: if server {
                Registration::AwaitUdp
            } else {
                Registration::AwaitTcp
            },
            last_read: now,
            last_write: now,
            last_udp: now,
            started: now,
            last_registration: None,
            ping_id: 0,
            pending_ping: None,
            rtt: Duration::ZERO,
            streams: VecDeque::new(),
        })
    }
    fn info(&self) -> ConnectionInfo {
        ConnectionInfo {
            id: self.id,
            address_tcp: PeerAddress::Socket(self.address),
            address_udp: self.udp_address,
            return_trip_time: self.rtt,
            queued_tcp_bytes: self.write_buffer.len(),
        }
    }
    fn send_tcp_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.write_buffer.len() + bytes.len() > self.write_limit {
            return Err(io::Error::new(
                io::ErrorKind::OutOfMemory,
                "Arc TCP write buffer overflow",
            ));
        }
        self.write_buffer.extend(bytes);
        self.last_write = Instant::now();
        self.flush()
    }
    fn send_tcp(&mut self, frame: &Frame) -> io::Result<()> {
        self.send_tcp_bytes(&write_tcp_frame(frame)?)
    }
    fn flush(&mut self) -> io::Result<()> {
        while !self.write_buffer.is_empty() {
            match self.socket.write(self.write_buffer.as_slices().0) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::WriteZero,
                        "Arc TCP connection closed while writing",
                    ));
                }
                Ok(count) => {
                    self.write_buffer.drain(..count);
                    self.last_write = Instant::now();
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
    fn receive(&mut self) -> io::Result<(Vec<Frame>, bool)> {
        let mut frames = Vec::new();
        let mut bytes = [0; 8192];
        loop {
            match self.socket.read(&mut bytes) {
                Ok(0) => return Ok((frames, true)),
                Ok(count) => {
                    self.last_read = Instant::now();
                    frames.extend(self.decoder.push(&bytes[..count])?);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    return Ok((frames, false));
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
    }
    fn idle_streams(&mut self) -> io::Result<()> {
        while self.write_buffer.len() * 10 < self.write_limit {
            let Some(stream) = self.streams.front_mut() else {
                break;
            };
            // TcpIdleSender.start allocates the ID on the first idle turn, not
            // when the listener is queued, and always dispatches its first chunk.
            let id = if let Some(id) = stream.id {
                id
            } else {
                let begin = StreamBegin::new(stream.data.len() as i32, stream.type_id);
                stream.id = Some(begin.id);
                self.send_tcp(&packet_frame(0, &begin)?)?;
                begin.id
            };
            let stream = self.streams.front_mut().unwrap();
            if stream.position == stream.data.len() {
                self.streams.pop_front();
                continue;
            }
            let end = (stream.position + MAX_TCP_STREAM_CHUNK).min(stream.data.len());
            let chunk = StreamChunk {
                id,
                data: stream.data[stream.position..end].to_vec(),
            };
            stream.position = end;
            self.send_tcp(&packet_frame(1, &chunk)?)?;
        }
        Ok(())
    }
    fn received(
        &mut self,
        frame: Frame,
        reliable: bool,
        events: &mut Vec<TransportEvent>,
    ) -> io::Result<()> {
        if matches!(&frame, Frame::Framework(_)) {
            events.push(TransportEvent::FrameworkReceived {
                id: self.id,
                server: self.server,
            });
        }
        match frame {
            Frame::Framework(FrameworkMessage::Ping { id, is_reply }) => {
                if is_reply {
                    if let Some((expected, time)) = self.pending_ping {
                        if expected == id {
                            self.rtt = time.elapsed();
                            self.pending_ping = None;
                        }
                    }
                } else {
                    self.send_tcp(&Frame::Framework(FrameworkMessage::Ping {
                        id,
                        is_reply: true,
                    }))?;
                }
            }
            Frame::Framework(FrameworkMessage::KeepAlive) => {}
            Frame::Framework(message) => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Unexpected Arc framework message after registration: {message:?}"),
                ));
            }
            frame => events.push(TransportEvent::Received {
                id: self.id,
                frame,
                reliable,
                server: self.server,
                address: PeerAddress::Socket(self.address),
            }),
        }
        Ok(())
    }
}

pub fn packet_frame<P: PacketCodec>(id: u8, packet: &P) -> io::Result<Frame> {
    let mut output = Writes::new(Vec::new());
    packet.write(&mut output)?;
    Ok(Frame::Packet {
        id,
        payload: output.into_inner(),
    })
}

struct ServerSockets {
    listener: TcpListener,
    udp: UdpSocket,
    multicast: Option<UdpSocket>,
    discovery: Vec<u8>,
}
struct ClientSockets {
    udp: UdpSocket,
    peer: Peer,
}
struct PendingClient {
    host: String,
    port: u16,
    result: Receiver<io::Result<(TcpStream, Instant)>>,
}

/// Both Arc discovery transports share one window, not one timer per address.
#[derive(Default)]
struct DiscoveryRequests {
    counts: HashMap<IpAddr, i32>,
    last_reset: i64,
}

impl DiscoveryRequests {
    fn allow(&mut self, address: IpAddr) -> bool {
        let now = crate::net::net::now_millis();
        if now - self.last_reset > 1_000 {
            self.counts.clear();
            self.last_reset = now;
        }
        let count = self.counts.entry(address).or_default();
        *count += 1;
        *count <= MAX_DISCOVERY_RESPONSES
    }
}

pub struct ArcNetProvider {
    pub platform: Option<Rc<dyn PlatformTransport>>,
    pub(crate) player_limit_cache: i32,
    server: Option<ServerSockets>,
    client: Option<ClientSockets>,
    pending_client: Option<PendingClient>,
    peers: HashMap<ConnectionId, Peer>,
    events: Vec<TransportEvent>,
    client_udp_error_rate: Ratekeeper,
    discovery_requests: DiscoveryRequests,
    connect_filter: Option<Box<dyn Fn(IpAddr) -> bool + Send + Sync>>,
}
impl Default for ArcNetProvider {
    fn default() -> Self {
        Self::new()
    }
}
impl ArcNetProvider {
    pub fn new() -> Self {
        Self {
            platform: None,
            player_limit_cache: 0,
            server: None,
            client: None,
            pending_client: None,
            peers: HashMap::new(),
            events: Vec::new(),
            client_udp_error_rate: Ratekeeper::default(),
            discovery_requests: DiscoveryRequests::default(),
            connect_filter: None,
        }
    }
    pub fn set_connect_filter(
        &mut self,
        filter: Option<Box<dyn Fn(IpAddr) -> bool + Send + Sync>>,
    ) {
        self.connect_filter = filter;
    }
    pub fn connect_filter(&self) -> Option<&(dyn Fn(IpAddr) -> bool + Send + Sync)> {
        self.connect_filter.as_deref()
    }
    pub fn is_server(&self) -> bool {
        self.server.is_some()
    }
    pub fn is_client(&self) -> bool {
        self.client.is_some()
            || self.pending_client.is_some()
            || self.platform.as_ref().is_some_and(|provider| provider.is_client())
    }
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        if let Some(server) = &self.server {
            server.listener.local_addr()
        } else if let Some(client) = &self.client {
            client.peer.socket.local_addr()
        } else {
            Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "Arc endpoint is not bound",
            ))
        }
    }
    pub fn connections(&self) -> impl Iterator<Item = ConnectionInfo> + '_ {
        self.platform
            .iter()
            .flat_map(|provider| provider.connections())
            .chain(
                self.peers
                    .values()
                    .filter(|peer| peer.registration == Registration::Connected)
                    .map(Peer::info),
            )
    }
    pub fn client_connection(&self) -> Option<ConnectionInfo> {
        self.client
            .as_ref()
            .filter(|client| client.peer.registration == Registration::Connected)
            .map(|client| client.peer.info())
            .or_else(|| self.platform.as_ref()?.client_connection())
    }
    pub fn connection_info(&self, id: ConnectionId) -> Option<ConnectionInfo> {
        self.peers
            .get(&id)
            .map(Peer::info)
            .or_else(|| {
                self.client
                    .as_ref()
                    .filter(|client| client.peer.id == id)
                    .map(|client| client.peer.info())
            })
            .or_else(|| self.platform.as_ref()?.connection_info(id))
            .or_else(|| self.platform.as_ref()?.client_connection().filter(|client| client.id == id))
    }
    pub fn platform_connection_id(&self, mut id: ConnectionId) -> ConnectionId {
        while self.connection_info(id).is_some() {
            id = id.wrapping_add(1);
        }
        id
    }
    pub fn host_server(&mut self, address: SocketAddr, mut host: Host) -> io::Result<SocketAddr> {
        self.close_server()?;
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        let bound = listener.local_addr()?;
        let udp = UdpSocket::bind(bound)?;
        udp.set_nonblocking(true)?;
        let multicast = if bound.port() != MULTICAST_PORT {
            let socket = socket2::Socket::new(
                socket2::Domain::IPV4,
                socket2::Type::DGRAM,
                Some(socket2::Protocol::UDP),
            )?;
            socket.set_reuse_address(true)?;
            socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, MULTICAST_PORT)).into())?;
            let socket: UdpSocket = socket.into();
            socket.join_multicast_v4(&MULTICAST_GROUP, &Ipv4Addr::UNSPECIFIED)?;
            socket.set_nonblocking(true)?;
            Some(socket)
        } else {
            None
        };
        host.port = bound.port() as i32;
        self.server = Some(ServerSockets {
            listener,
            udp,
            multicast,
            discovery: network_io::write_server_data(&host)?,
        });
        Ok(bound)
    }
    pub fn set_server_data(&mut self, host: &Host) -> io::Result<()> {
        let server = self
            .server
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "Server is not bound"))?;
        server.discovery = network_io::write_server_data(host)?;
        Ok(())
    }
    /// The worker owns only a connecting TCP socket. The provider installs its
    /// result in poll and emits Connected only after the real UDP registration.
    pub fn connect_client(&mut self, address: SocketAddr) -> io::Result<()> {
        self.connect_host(address.ip().to_string(), address.port())
    }
    pub fn connect_host(&mut self, host: String, port: u16) -> io::Result<()> {
        self.disconnect_client()?;
        if let Some(provider) = &self.platform {
            if host.starts_with("steam:") || host.starts_with("steamserver:") {
                return provider.connect(&host);
            }
        }
        let (sender, result) = mpsc::channel();
        let worker_host = host.clone();
        thread::Builder::new()
            .name("Net Client Connect".into())
            .spawn(move || {
                let connect = || {
                    let address = (worker_host.as_str(), port)
                        .to_socket_addrs()
                        .map_err(|error| io::Error::new(io::ErrorKind::NotFound, error))?
                        .next()
                        .ok_or_else(|| {
                            io::Error::new(
                                io::ErrorKind::NotFound,
                                format!("Unknown host {worker_host}"),
                            )
                        })?;
                    let started = Instant::now();
                    Ok((
                        TcpStream::connect_timeout(&address, Duration::from_secs(5))?,
                        started,
                    ))
                };
                // A canceled attempt has no receiver; dropping its send result also
                // closes any just-connected socket. It can never install a stale peer.
                let _ = sender.send(connect());
            })?;
        self.pending_client = Some(PendingClient { host, port, result });
        Ok(())
    }
    fn install_client(&mut self, socket: TcpStream, started: Instant) -> io::Result<()> {
        let address = socket.peer_addr()?;
        let mut peer = Peer::new(socket, -1, false)?;
        peer.started = started;
        let udp = UdpSocket::bind(SocketAddr::new(
            if address.is_ipv4() {
                Ipv4Addr::UNSPECIFIED.into()
            } else {
                std::net::Ipv6Addr::UNSPECIFIED.into()
            },
            0,
        ))?;
        udp.connect(address)?;
        udp.set_nonblocking(true)?;
        self.client = Some(ClientSockets { udp, peer });
        Ok(())
    }
    pub fn send_to(&mut self, id: ConnectionId, frame: &Frame, reliable: bool) -> io::Result<()> {
        if let Some(provider) = &self.platform {
            if provider.connection_info(id).is_some() {
                return provider.send_to(id, frame, reliable);
            }
        }
        let Some(peer) = self
            .peers
            .get_mut(&id)
            .filter(|peer| peer.registration == Registration::Connected)
        else {
            return Ok(());
        };
        let result = if reliable {
            peer.send_tcp(frame)
        } else {
            write_frame(frame, matches!(frame, Frame::Packet { id: 1, .. })).and_then(|bytes| {
                send_datagram(
                    &self.server.as_ref().unwrap().udp,
                    &bytes,
                    peer.udp_address.unwrap(),
                    SERVER_READ_BUFFER_SIZE,
                )
            })
        };
        if let Err(error) = result {
            crate::arc::util::log::error!("Error sending packet to {id}: {error}");
            self.disconnect(id, DisconnectReason::Error)?;
        }
        Ok(())
    }
    pub fn send_client(&mut self, frame: &Frame, reliable: bool) -> io::Result<()> {
        if let Some(provider) = &self.platform {
            if provider.is_client() {
                return provider.send_client(frame, reliable);
            }
        }
        let client = self
            .client
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "Client is disconnected"))?;
        if client.peer.registration != Registration::Connected {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "Client registration is incomplete",
            ));
        }
        let result = if reliable {
            client.peer.send_tcp(frame)
        } else {
            let bytes = write_frame(frame, matches!(frame, Frame::Packet { id: 1, .. }))?;
            client.peer.last_udp = Instant::now();
            send_datagram(
                &client.udp,
                &bytes,
                client.peer.address,
                CLIENT_READ_BUFFER_SIZE,
            )
        };
        if result.is_err() {
            self.close_client(DisconnectReason::Error)?;
        }
        result
    }
    pub fn send_all(&mut self, frame: &Frame, reliable: bool) -> io::Result<()> {
        let ids = self.connections().map(|peer| peer.id).collect::<Vec<_>>();
        self.send_selected(&ids, frame, reliable)
    }
    pub fn send_except(
        &mut self,
        except: ConnectionId,
        frame: &Frame,
        reliable: bool,
    ) -> io::Result<()> {
        let ids = self
            .connections()
            .filter(|peer| peer.id != except)
            .map(|peer| peer.id)
            .collect::<Vec<_>>();
        self.send_selected(&ids, frame, reliable)
    }
    pub fn send_selected(
        &mut self,
        ids: &[ConnectionId],
        frame: &Frame,
        reliable: bool,
    ) -> io::Result<()> {
        let bytes = if reliable {
            write_tcp_frame(frame)
        } else {
            write_frame(frame, matches!(frame, Frame::Packet { id: 1, .. }))
        };
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(error) => {
                crate::arc::util::log::error!("Error serializing broadcast: {error}");
                return Ok(());
            }
        };
        // A team snapshot may still list connections that left during this
        // update. Arc skips them and closes only the peer whose write fails.
        for id in ids {
            if let Some(provider) = &self.platform {
                if provider.connection_info(*id).is_some() {
                    provider.send_to(*id, frame, reliable)?;
                    continue;
                }
            }
            let Some(peer) = self
                .peers
                .get_mut(id)
                .filter(|peer| peer.registration == Registration::Connected)
            else {
                continue;
            };
            let result = if reliable {
                peer.send_tcp_bytes(&bytes)
            } else {
                // Server.serializeUDP writes into bulkWriteBuffer, not the
                // smaller per-connection UdpConnection object buffer.
                send_datagram(
                    &self.server.as_ref().unwrap().udp,
                    &bytes,
                    peer.udp_address.unwrap(),
                    SERVER_WRITE_BUFFER_SIZE,
                )
            };
            if let Err(error) = result {
                crate::arc::util::log::error!("Error sending broadcast to {id}: {error}");
                self.disconnect(*id, DisconnectReason::Error)?;
            }
        }
        Ok(())
    }
    pub fn send_stream(&mut self, id: ConnectionId, type_id: u8, data: Vec<u8>) -> io::Result<()> {
        i32::try_from(data.len()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Stream exceeds Java integer size",
            )
        })?;
        if let Some(provider) = &self.platform {
            if provider.connection_info(id).is_some() {
                let begin = StreamBegin::new(data.len() as i32, type_id as i8);
                provider.send_to(id, &packet_frame(0, &begin)?, true)?;
                for bytes in data.chunks(MAX_STREAM_CHUNK) {
                    let chunk = StreamChunk {
                        id: begin.id,
                        data: bytes.to_vec(),
                    };
                    provider.send_to(id, &packet_frame(1, &chunk)?, true)?;
                }
                return Ok(());
            }
        }
        let peer = self.peers.get_mut(&id).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotConnected,
                format!("Unknown connection {id}"),
            )
        })?;
        peer.streams.push_back(OutgoingStream {
            type_id: type_id as i8,
            data,
            position: 0,
            id: None,
        });
        Ok(())
    }
    pub fn update_return_trip_time(&mut self, id: ConnectionId) -> io::Result<()> {
        let peer = if let Some(client) = self.client.as_mut().filter(|client| client.peer.id == id)
        {
            &mut client.peer
        } else {
            self.peers.get_mut(&id).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotConnected,
                    format!("Unknown connection {id}"),
                )
            })?
        };
        let ping = peer.ping_id;
        peer.ping_id = peer.ping_id.wrapping_add(1);
        peer.pending_ping = Some((ping, Instant::now()));
        peer.send_tcp(&Frame::Framework(FrameworkMessage::Ping {
            id: ping,
            is_reply: false,
        }))
    }
    pub fn kick_disconnect(&mut self, id: ConnectionId) -> io::Result<()> {
        if let Some(provider) = &self.platform {
            if provider.connection_info(id).is_some() {
                provider.kick_disconnect(id);
                return Ok(());
            }
        }
        self.disconnect(id, DisconnectReason::Closed)
    }
    pub fn disconnect(&mut self, id: ConnectionId, reason: DisconnectReason) -> io::Result<()> {
        if let Some(provider) = &self.platform {
            if provider.connection_info(id).is_some() {
                provider.disconnect(id, reason);
                return Ok(());
            }
        }
        // Only peers that completed Arc registration have a NetConnection
        // and therefore a Disconnect listener.
        if let Some(peer) = self.peers.remove(&id)
            && peer.registration == Registration::Connected
        {
            self.events.push(TransportEvent::Disconnected {
                id,
                reason,
                server: true,
            });
        }
        Ok(())
    }
    pub fn complete_server_disconnection(&mut self, id: ConnectionId) {
        if let Some(provider) = &self.platform {
            provider.complete_server_disconnection(id);
        }
        self.events.retain(|event| !matches!(event, TransportEvent::Disconnected { id: pending, server: true, .. } if *pending == id));
    }
    fn close_client(&mut self, reason: DisconnectReason) -> io::Result<()> {
        if let Some(client) = self.client.take() {
            self.events.push(TransportEvent::Disconnected {
                id: client.peer.id,
                reason,
                server: false,
            });
            drop(client);
        }
        Ok(())
    }
    pub fn disconnect_client(&mut self) -> io::Result<()> {
        if let Some(provider) = &self.platform {
            provider.disconnect_client();
        }
        self.client_udp_error_rate = Ratekeeper::default();
        self.pending_client = None;
        self.close_client(DisconnectReason::Closed)
    }
    /// Both the frame codec and the packet codec use ArcNetProvider's one
    /// fixed-window UDP error rate, in their incoming transport order.
    pub(crate) fn allow_client_udp_error(&mut self, error: &io::Error) -> bool {
        if self
            .client_udp_error_rate
            .allow(crate::net::net::now_millis(), 5000, 5)
        {
            crate::arc::util::log::error!("UDP network error: {error}");
            true
        } else {
            false
        }
    }
    pub fn close_server(&mut self) -> io::Result<()> {
        if self.server.is_some() {
            if let Some(provider) = &self.platform {
                provider.close_server();
            }
        }
        self.server = None;
        let peers = std::mem::take(&mut self.peers);
        for (id, peer) in peers {
            if peer.registration != Registration::Connected {
                continue;
            }
            self.events.push(TransportEvent::Disconnected {
                id,
                reason: DisconnectReason::Closed,
                server: true,
            });
            drop(peer);
        }
        Ok(())
    }
    pub fn dispose(&mut self) -> io::Result<()> {
        let client = self.disconnect_client();
        let server = self.close_server();
        client.and(server)
    }
    pub fn poll(&mut self, admins: &Administration) -> io::Result<Vec<TransportEvent>> {
        if let Some(provider) = &self.platform {
            provider.drain_events(&mut self.events);
        }
        if let Some(pending) = &self.pending_client {
            let result = match pending.result.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "TCP connection worker ended without a result",
                ))),
            };
            if let Some(result) = result {
                let pending = self.pending_client.take().unwrap();
                let result =
                    result.and_then(|(socket, started)| self.install_client(socket, started));
                if let Err(error) = result {
                    self.events.push(TransportEvent::ConnectFailed {
                        host: pending.host,
                        port: pending.port,
                        error,
                    });
                }
            }
        }
        if self.server.is_some() {
            self.poll_server(admins)?;
        }
        if self.client.is_some() {
            self.poll_client()?;
        }
        Ok(std::mem::take(&mut self.events))
    }
    fn poll_server(&mut self, admins: &Administration) -> io::Result<()> {
        let server = self.server.as_ref().unwrap();
        loop {
            match server.listener.accept() {
                Ok((socket, address)) => {
                    if self
                        .connect_filter
                        .as_ref()
                        .is_some_and(|filter| !filter(address.ip()))
                    {
                        socket.shutdown(Shutdown::Both)?;
                        continue;
                    }
                    let mut random = crate::arc::math::Rand::default();
                    let id = loop {
                        let id = random.next_int();
                        if !self.peers.contains_key(&id)
                            && !self.platform.as_ref().is_some_and(|p| p.connection_info(id).is_some())
                        {
                            break id;
                        }
                    };
                    let mut peer = Peer::new(socket, id, true)?;
                    peer.send_tcp(&Frame::Framework(FrameworkMessage::RegisterTcp {
                        connection_id: id,
                    }))?;
                    self.peers.insert(id, peer);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        let mut buffer = [0; SERVER_READ_BUFFER_SIZE];
        loop {
            match server.udp.recv_from(&mut buffer) {
                Ok((length, address)) => {
                    let id = self
                        .peers
                        .values()
                        .find(|peer| peer.udp_address == Some(address))
                        .map(|peer| peer.id);
                    match read_frame(&buffer[..length]) {
                        Ok(Some(Frame::Framework(FrameworkMessage::DiscoverHost))) => {
                            if self.discovery_requests.allow(address.ip()) {
                                send_datagram(&server.udp, &server.discovery, address, 512)?;
                            }
                        }
                        Ok(Some(Frame::Framework(FrameworkMessage::RegisterUdp {
                            connection_id,
                        }))) => {
                            if let Some(peer) = self
                                .peers
                                .get_mut(&connection_id)
                                .filter(|peer| peer.registration == Registration::AwaitUdp)
                            {
                                peer.udp_address = Some(address);
                                peer.registration = Registration::Connected;
                                peer.send_tcp(&Frame::Framework(FrameworkMessage::RegisterUdp {
                                    connection_id: 0,
                                }))?;
                                // ArcNetProvider.connected runs as soon as Server adds
                                // this socket, before creating the game's connection.
                                // Neither pending TCP sockets nor SNet peers count.
                                let address = peer.address;
                                let ip = address.ip().to_string();
                                if (self.player_limit_cache > 0
                                    && self.peers.values()
                                        .filter(|p| p.registration == Registration::Connected)
                                        .count() > self.player_limit_cache as usize)
                                    || admins.is_dos_blacklisted(&ip)
                                {
                                    crate::arc::util::log::info!(
                                        "Closing connection {ip} - IP marked as a potential DOS attack."
                                    );
                                    self.peers.remove(&connection_id);
                                    continue;
                                }
                                self.events.push(TransportEvent::Connected {
                                    id: connection_id,
                                    address: PeerAddress::Socket(address),
                                    server: true,
                                });
                            }
                        }
                        Ok(Some(frame)) => {
                            if let Some(id) = id {
                                let peer = self.peers.get_mut(&id).unwrap();
                                if let Err(error) = peer.received(frame, false, &mut self.events) {
                                    self.events.push(TransportEvent::ProtocolError {
                                        id: Some(id),
                                        address: PeerAddress::Socket(address),
                                        error,
                                        server: true,
                                    });
                                }
                            }
                        }
                        Ok(None) => {}
                        Err(error) => self.events.push(TransportEvent::UdpDecodeError {
                            id,
                            address,
                            error,
                            server: true,
                        }),
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error),
            }
        }
        if let Some(multicast) = &server.multicast {
            let mut discovery = [0; 512];
            loop {
                match multicast.recv_from(&mut discovery) {
                    Ok((_, address)) => {
                        if !self.discovery_requests.allow(address.ip()) {
                            continue;
                        }
                        // DiscoveryReceiver sends ByteBuffer.array(), not only its limit.
                        let mut reply = server.discovery.clone();
                        reply.resize(500, 0);
                        send_datagram(multicast, &reply, address, 512)?;
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => return Err(error),
                }
            }
        }
        let mut closed = Vec::new();
        for peer in self.peers.values_mut() {
            let result = (|| {
                peer.flush()?;
                let (frames, eof) = peer.receive()?;
                for frame in frames {
                    if peer.registration == Registration::Connected {
                        peer.received(frame, true, &mut self.events)?;
                    }
                }
                if eof {
                    return Ok(Some(DisconnectReason::Closed));
                }
                if peer.registration == Registration::Connected {
                    if peer.last_read.elapsed() > Duration::from_secs(12) {
                        return Ok(Some(DisconnectReason::Timeout));
                    }
                    if peer.last_write.elapsed() > Duration::from_secs(8) {
                        peer.send_tcp(&Frame::Framework(FrameworkMessage::KeepAlive))?;
                    }
                    peer.idle_streams()?;
                }
                Ok(None)
            })();
            match result {
                Ok(Some(reason)) => closed.push((peer.id, reason)),
                Ok(None) => {}
                Err(error) => {
                    self.events.push(TransportEvent::ProtocolError {
                        id: Some(peer.id),
                        address: PeerAddress::Socket(peer.address),
                        error,
                        server: true,
                    });
                    closed.push((peer.id, DisconnectReason::Error));
                }
            }
        }
        for (id, reason) in closed {
            self.disconnect(id, reason)?;
        }
        Ok(())
    }
    fn poll_client(&mut self) -> io::Result<()> {
        let client = self.client.as_mut().unwrap();
        let peer = &mut client.peer;
        let result = (|| {
            peer.flush()?;
            let (frames, eof) = peer.receive()?;
            for frame in frames {
                match peer.registration {
                    Registration::AwaitTcp => {
                        let Frame::Framework(FrameworkMessage::RegisterTcp { connection_id }) =
                            frame
                        else {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "Expected Arc RegisterTCP",
                            ));
                        };
                        peer.id = connection_id;
                        peer.registration = Registration::AwaitUdp;
                    }
                    Registration::AwaitUdp => {
                        let Frame::Framework(FrameworkMessage::RegisterUdp { .. }) = frame else {
                            return Err(io::Error::new(
                                io::ErrorKind::InvalidData,
                                "Expected Arc RegisterUDP confirmation",
                            ));
                        };
                        peer.registration = Registration::Connected;
                        peer.udp_address = Some(peer.address);
                        self.events.push(TransportEvent::Connected {
                            id: peer.id,
                            address: PeerAddress::Socket(peer.address),
                            server: false,
                        });
                    }
                    Registration::Connected => peer.received(frame, true, &mut self.events)?,
                }
            }
            if eof {
                return Ok(Some(DisconnectReason::Closed));
            }
            if peer.registration != Registration::Connected {
                if peer.started.elapsed() > Duration::from_secs(5) {
                    return Ok(Some(DisconnectReason::Timeout));
                }
                if peer.registration == Registration::AwaitUdp
                    && peer
                        .last_registration
                        .is_none_or(|time| time.elapsed() >= Duration::from_millis(100))
                {
                    send_datagram(
                        &client.udp,
                        &write_frame(
                            &Frame::Framework(FrameworkMessage::RegisterUdp {
                                connection_id: peer.id,
                            }),
                            false,
                        )?,
                        peer.address,
                        CLIENT_READ_BUFFER_SIZE,
                    )?;
                    peer.last_registration = Some(Instant::now());
                }
                return Ok(None);
            }
            let mut buffer = [0; CLIENT_READ_BUFFER_SIZE];
            loop {
                match client.udp.recv(&mut buffer) {
                    Ok(length) => {
                        peer.last_udp = Instant::now();
                        match read_frame(&buffer[..length]) {
                            Ok(Some(frame)) => peer.received(frame, false, &mut self.events)?,
                            Ok(None) => {}
                            Err(error) => {
                                self.events.push(TransportEvent::UdpDecodeError {
                                    id: Some(peer.id),
                                    address: peer.address,
                                    error,
                                    server: false,
                                });
                            }
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                    Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                    Err(error) => return Err(error),
                }
            }
            if peer.last_read.elapsed() > Duration::from_secs(12) {
                return Ok(Some(DisconnectReason::Timeout));
            }
            if peer.last_write.elapsed() > Duration::from_secs(8) {
                peer.send_tcp(&Frame::Framework(FrameworkMessage::KeepAlive))?;
            }
            if peer.last_udp.elapsed() > Duration::from_secs(19) {
                send_datagram(
                    &client.udp,
                    &write_frame(&Frame::Framework(FrameworkMessage::KeepAlive), false)?,
                    peer.address,
                    CLIENT_READ_BUFFER_SIZE,
                )?;
                peer.last_udp = Instant::now();
            }
            Ok(None)
        })();
        match result {
            Ok(Some(reason)) => self.close_client(reason)?,
            Ok(None) => {}
            Err(error) => {
                self.events.push(TransportEvent::ProtocolError {
                    id: Some(peer.id),
                    address: PeerAddress::Socket(peer.address),
                    error,
                    server: false,
                });
                self.close_client(DisconnectReason::Error)?;
            }
        }
        Ok(())
    }
}
fn send_datagram(
    socket: &UdpSocket,
    bytes: &[u8],
    address: SocketAddr,
    limit: usize,
) -> io::Result<()> {
    if bytes.len() > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Arc UDP write buffer overflow",
        ));
    }
    let count = socket.send_to(bytes, address)?;
    if count != bytes.len() {
        return Err(io::Error::new(
            io::ErrorKind::WriteZero,
            "Incomplete Arc UDP datagram",
        ));
    }
    Ok(())
}

pub fn ping_host(address: SocketAddr) -> io::Result<Host> {
    let socket = UdpSocket::bind(SocketAddr::new(
        if address.is_ipv4() {
            Ipv4Addr::UNSPECIFIED.into()
        } else {
            std::net::Ipv6Addr::UNSPECIFIED.into()
        },
        0,
    ))?;
    socket.set_read_timeout(Some(Duration::from_secs(2)))?;
    let started = Instant::now();
    send_datagram(&socket, &[254, 1], address, 512)?;
    let mut buffer = [0; 512];
    let (_, from) = socket.recv_from(&mut buffer)?;
    // Arc wraps the whole 512-byte DatagramPacket backing array. Older
    // servers omit tail fields such as port, which then read as zero.
    let mut host = network_io::read_server_data(
        &mut Reads::new(buffer.as_slice()),
        started.elapsed().as_millis() as i32,
        from.ip().to_string(),
    )?;
    host.port = address.port() as i32;
    Ok(host)
}
#[derive(Debug)]
pub enum DiscoveryEvent {
    Host(Host),
    Done,
}

#[derive(Default)]
struct DiscoveryResults {
    addresses: Vec<IpAddr>,
    done: bool,
}

struct Discovery {
    started: Instant,
    interfaces: Vec<if_addrs::Interface>,
    results: Mutex<DiscoveryResults>,
    sender: mpsc::Sender<DiscoveryEvent>,
}

enum DiscoveryRoute {
    Broadcast(u16),
    Multicast,
}

impl Discovery {
    fn is_local(&self, ip: IpAddr) -> bool {
        ip.is_unspecified()
            || ip.is_loopback()
            || self.interfaces.iter().any(|interface| interface.ip() == ip)
    }

    fn receive(&self, route: DiscoveryRoute, timeout: Duration) -> io::Result<()> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        let discover = [super::FRAMEWORK_PACKET_ID, 1];
        match route {
            DiscoveryRoute::Broadcast(port) => {
                socket.set_broadcast(true)?;
                for interface in &self.interfaces {
                    if !interface.is_oper_up() || interface.is_loopback() || interface.is_p2p() {
                        continue;
                    }
                    if let if_addrs::IfAddr::V4(addr) = &interface.addr {
                        if let Some(broadcast) = addr.broadcast {
                            send_datagram(&socket, &discover, (broadcast, port).into(), 512)?;
                        }
                    }
                }
            }
            DiscoveryRoute::Multicast => {
                let address = SocketAddr::from((MULTICAST_GROUP, MULTICAST_PORT));
                send_datagram(&socket, &discover, address, 512)?;
            }
        }
        // DatagramSocket.setSoTimeout applies to each receive, not to the
        // lifetime of the search. A reply restarts just this route's timeout.
        socket.set_read_timeout(Some(timeout))?;
        loop {
            let mut buffer = [0; 512];
            let (_, from) = match socket.recv_from(&mut buffer) {
                Ok(packet) => packet,
                Err(error) if matches!(
                    error.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) => return Ok(()),
                Err(error) => return Err(error),
            };
            let ip = from.ip();
            let mut results = self.results.lock().unwrap();
            if results.addresses.iter().any(|&address| {
                address == ip || (self.is_local(address) && self.is_local(ip))
            }) {
                continue;
            }
            match network_io::read_server_data(
                &mut Reads::new(buffer.as_slice()),
                self.started.elapsed().as_millis() as i32,
                ip.to_string(),
            ) {
                Ok(host) => {
                    if self.sender.send(DiscoveryEvent::Host(host)).is_err() {
                        return Ok(());
                    }
                    results.addresses.push(ip);
                }
                Err(error) => crate::arc::util::log::error!("Error reading server data: {error}"),
            }
        }
    }

    fn finish(&self) {
        let mut results = self.results.lock().unwrap();
        if !results.done {
            results.done = true;
            let _ = self.sender.send(DiscoveryEvent::Done);
        }
    }
}

/// Client.discoverHosts races two independent sockets. The first completed
/// route posts done once; replies on the other socket still reach the UI.
pub fn discover_servers(port: u16, timeout: Duration) -> io::Result<Receiver<DiscoveryEvent>> {
    let (sender, receiver) = mpsc::channel();
    let discovery = Arc::new(Discovery {
        started: Instant::now(),
        interfaces: if_addrs::get_if_addrs()?,
        results: Mutex::default(),
        sender,
    });
    for route in [DiscoveryRoute::Broadcast(port), DiscoveryRoute::Multicast] {
        let discovery = discovery.clone();
        thread::Builder::new()
            .name("Discover Mindustry servers".into())
            .spawn(move || {
                if let Err(error) = discovery.receive(route, timeout) {
                    crate::arc::util::log::debug!("Server discovery: {error}");
                }
                discovery.finish();
            })?;
    }
    Ok(receiver)
}
