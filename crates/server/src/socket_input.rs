// Source: server/src/mindustry/server/ServerControl.java (toggleSocket)
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs},
};

pub enum SocketEvent {
    Connected(SocketAddr),
    Command(String),
    Disconnected(SocketAddr),
}

/// The upstream socket accepts one control client at a time. Each connection
/// owns both halves of its line state, including any partially written logs.
pub struct SocketInput {
    listener: TcpListener,
    client: Option<Client>,
}
struct Client {
    stream: TcpStream,
    input: Vec<u8>,
    skip_lf: bool,
    output: VecDeque<u8>,
}
impl SocketInput {
    pub fn bind(host: &str, port: i32) -> io::Result<Self> {
        let port = u16::try_from(port).map_err(io::Error::other)?;
        let address = (host, port).to_socket_addrs()?
            .min_by_key(SocketAddr::is_ipv6)
            .ok_or_else(|| io::Error::other(format!("Unknown host: {host}")))?;
        let socket = Socket::new(Domain::for_address(address), Type::STREAM, Some(Protocol::TCP))?;
        socket.set_reuse_address(true)?;
        socket.bind(&address.into())?;
        socket.listen(50)?;
        let listener = TcpListener::from(socket);
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            client: None,
        })
    }
    pub fn poll(&mut self) -> io::Result<Vec<SocketEvent>> {
        let mut events = Vec::new();
        if self.client.is_none() {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    stream.set_nonblocking(true)?;
                    stream.set_nodelay(true)?;
                    events.push(SocketEvent::Connected(self.listener.local_addr()?));
                    self.client = Some(Client {
                        stream,
                        input: Vec::new(),
                        skip_lf: false,
                        output: VecDeque::new(),
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(events),
                Err(error) => return Err(error),
            }
        }
        let client = self.client.as_mut().unwrap();
        client.flush()?;
        let mut buffer = [0; 4096];
        loop {
            match client.stream.read(&mut buffer) {
                Ok(0) => {
                    if !client.input.is_empty() {
                        client.finish_line(&mut events);
                    }
                    break;
                }
                Ok(count) => client.read_lines(&buffer[..count], &mut events),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(events),
                Err(error) if error.kind() == io::ErrorKind::ConnectionReset => break,
                Err(error) => return Err(error),
            }
        }
        self.client = None;
        events.push(SocketEvent::Disconnected(self.listener.local_addr()?));
        Ok(events)
    }
    pub fn log(&mut self, text: &str) -> io::Result<()> {
        if let Some(client) = &mut self.client {
            client.output.extend(text.as_bytes());
            if cfg!(windows) {
                client.output.push_back(b'\r');
            }
            client.output.push_back(b'\n');
            if let Err(error) = client.flush() {
                self.client = None;
                return Err(error);
            }
        }
        Ok(())
    }
}
impl Client {
    // BufferedReader.readLine recognizes CR, LF and CRLF, including a CRLF
    // split across packets. Decode only after receiving a complete line.
    fn read_lines(&mut self, bytes: &[u8], events: &mut Vec<SocketEvent>) {
        for &byte in bytes {
            let skip = self.skip_lf && byte == b'\n';
            self.skip_lf = byte == b'\r';
            if skip {
                continue;
            }
            if matches!(byte, b'\r' | b'\n') {
                self.finish_line(events);
            } else {
                self.input.push(byte);
            }
        }
    }
    fn finish_line(&mut self, events: &mut Vec<SocketEvent>) {
        events.push(SocketEvent::Command(String::from_utf8_lossy(&self.input).into_owned()));
        self.input.clear();
    }
    fn flush(&mut self) -> io::Result<()> {
        while !self.output.is_empty() {
            match self.stream.write(self.output.as_slices().0) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(written) => {
                    self.output.drain(..written);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}
