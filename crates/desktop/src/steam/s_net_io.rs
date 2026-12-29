// Source: desktop/src/mindustry/desktop/steam/SNet.java (readLoop, pollConnection, SteamConnection)
use super::network_api::{
    IGNORED, INVALID_PARAM, INVALID_STATE, LIMIT_EXCEEDED, MESSAGE_LIMIT, NO_CONNECTION, OK, SocketIo,
};
use mindustry::net::arc_net_provider::{
    ConnectionId, ConnectionInfo, Frame, PeerAddress, read_frame, write_frame,
};
use std::{
    collections::VecDeque,
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const MAX_QUEUED_BYTES: usize = 50 * 1024 * 1024;
const RELIABLE_NO_NAGLE: i32 = 8 | 1;
const UNRELIABLE_NO_DELAY: i32 = 4 | 1;

#[derive(Clone)]
pub(super) struct Peer {
    pub id: ConnectionId,
    pub account: i32,
    pub handle: u32,
    outgoing: Option<Arc<Mutex<Outbox>>>,
}

pub(super) type Peers = Arc<Mutex<Vec<Peer>>>;

pub(super) enum Incoming {
    Packet(Frame),
    ReadError(io::Error),
    WriteError(io::Error),
}

struct Message {
    bytes: Vec<u8>,
    flags: i32,
}
impl Message {
    fn encode(frame: &Frame, reliable: bool) -> io::Result<Self> {
        // Steam transports a single PacketSerializer frame, not TCP's u16 envelope.
        let bytes = write_frame(frame, matches!(frame, Frame::Packet { id: 1, .. }))?;
        if bytes.len() > MESSAGE_LIMIT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Steam packet exceeds {MESSAGE_LIMIT} bytes"),
            ));
        }
        let flags = if reliable || bytes.len() >= 1000 {
            RELIABLE_NO_NAGLE
        } else {
            UNRELIABLE_NO_DELAY
        };
        Ok(Self { bytes, flags })
    }
}

#[derive(Default)]
struct Outbox {
    queue: VecDeque<Message>,
    queued_bytes: usize,
}
impl Outbox {
    fn enqueue(&mut self, message: Message) -> io::Result<()> {
        if self.queued_bytes + message.bytes.len() > MAX_QUEUED_BYTES {
            return Err(io::Error::other(format!(
                "Send queue overflow ({} bytes); disconnecting client", self.queued_bytes,
            )));
        }
        self.queued_bytes += message.bytes.len();
        self.queue.push_back(message);
        Ok(())
    }

    fn poll_writes(&mut self, api: &SocketIo, connection: u32) -> io::Result<()> {
        while let Some(message) = self.queue.front() {
            match api.send(connection, &message.bytes, message.flags) {
                // Ignored only applies to unreliable sends. A full buffer,
                // however, must leave the head in place for the next poll.
                OK | IGNORED => {
                    self.queued_bytes -= message.bytes.len();
                    self.queue.pop_front();
                }
                LIMIT_EXCEEDED => break,
                error => {
                    self.queue.clear();
                    self.queued_bytes = 0;
                    return Err(io::Error::other(format!("Failed to send packet: {error}")));
                }
            }
        }
        Ok(())
    }
}

impl Peer {
    pub fn server(id: ConnectionId, account: i32, handle: u32) -> Self {
        Self {
            id,
            account,
            handle,
            outgoing: Some(Arc::new(Mutex::new(Outbox::default()))),
        }
    }
    pub fn client(account: i32, handle: u32) -> Self {
        Self {
            id: handle as ConnectionId,
            account,
            handle,
            outgoing: None,
        }
    }
    pub fn server_side(&self) -> bool {
        self.outgoing.is_some()
    }
    pub fn info(&self) -> ConnectionInfo {
        ConnectionInfo {
            id: self.id,
            address_tcp: PeerAddress::Steam(self.account),
            address_udp: None,
            return_trip_time: Duration::ZERO,
            queued_tcp_bytes: self.outgoing.as_ref().map_or(0, |queue| {
                queue.lock().unwrap().queued_bytes
            }),
        }
    }
    pub fn enqueue(&self, frame: &Frame, reliable: bool) -> io::Result<()> {
        let message = Message::encode(frame, reliable)?;
        self.outgoing.as_ref().unwrap().lock().unwrap().enqueue(message)
    }
    pub fn send_client(&self, api: &SocketIo, frame: &Frame, reliable: bool) -> io::Result<()> {
        let message = Message::encode(frame, reliable)?;
        let result = api.send(self.handle, &message.bytes, message.flags);
        if matches!(result, INVALID_PARAM | NO_CONNECTION | INVALID_STATE) {
            return Err(io::Error::other(format!("Failed to send packet: {result}")));
        }
        Ok(())
    }
    fn poll(
        &self,
        api: &SocketIo,
        buffer: &mut [u8; MESSAGE_LIMIT],
        sender: &Sender<(u32, Incoming)>,
        running: &AtomicBool,
    ) -> io::Result<bool> {
        let mut read = false;
        while running.load(Ordering::Acquire) {
            let size = api.receive(self.handle, buffer)?;
            if size == 0 {
                break;
            }
            read = true;
            if let Some(frame @ Frame::Packet { .. }) = read_frame(&buffer[..size])? {
                sender.send((self.handle, Incoming::Packet(frame))).unwrap();
            }
        }
        if let Some(queue) = &self.outgoing {
            if let Err(error) = queue.lock().unwrap().poll_writes(api, self.handle) {
                sender.send((self.handle, Incoming::WriteError(error))).unwrap();
            }
        }
        Ok(read)
    }
}

/// The worker only touches SDK sockets, owned byte buffers and per-peer queues.
/// The application thread owns Net, player admission, the world and all UI.
pub(super) struct ReadThread {
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    pub incoming: Receiver<(u32, Incoming)>,
}
impl ReadThread {
    pub fn start(api: Arc<SocketIo>, peers: Peers) -> io::Result<Self> {
        let (sender, incoming) = channel();
        let running = Arc::new(AtomicBool::new(true));
        let active = running.clone();
        let thread = thread::Builder::new().name("steam-net-read".into()).spawn(move || {
            let mut buffer = [0; MESSAGE_LIMIT];
            while active.load(Ordering::Acquire) {
                let mut read_any = false;
                let current = peers.lock().unwrap().clone();
                for peer in current {
                    match peer.poll(&api, &mut buffer, &sender, &active) {
                        Ok(read) => read_any |= read,
                        Err(error) => {
                            sender.send((peer.handle, Incoming::ReadError(error))).unwrap();
                            break;
                        }
                    }
                }
                if !read_any {
                    thread::park_timeout(Duration::from_millis(15));
                }
            }
        })?;
        Ok(Self { running, thread: Some(thread), incoming })
    }
}
impl Drop for ReadThread {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        let thread = self.thread.take().unwrap();
        thread.thread().unpark();
        thread.join().unwrap();
    }
}
