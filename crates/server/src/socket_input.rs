// Source: server/src/mindustry/server/ServerControl.java (toggleSocket)
use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream, ToSocketAddrs},
};

/// Commands are drained by the application thread; no simulation state crosses threads.
pub struct SocketInput {
    listener: TcpListener,
    client: Option<TcpStream>,
    input: Vec<u8>,
}
impl SocketInput {
    pub fn bind(address: impl ToSocketAddrs) -> io::Result<Self> {
        let listener = TcpListener::bind(address)?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            client: None,
            input: Vec::new(),
        })
    }
    pub fn poll(&mut self) -> io::Result<Vec<String>> {
        if self.client.is_none() {
            match self.listener.accept() {
                Ok((client, _)) => {
                    client.set_nonblocking(true)?;
                    client.set_nodelay(true)?;
                    self.client = Some(client);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(Vec::new()),
                Err(error) => return Err(error),
            }
        }
        let mut buffer = [0; 4096];
        let mut disconnected = false;
        loop {
            match self.client.as_mut().unwrap().read(&mut buffer) {
                Ok(0) => {
                    self.client = None;
                    disconnected = true;
                    break;
                }
                Ok(count) => self.input.extend_from_slice(&buffer[..count]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) if error.kind() == io::ErrorKind::ConnectionReset => {
                    self.client = None;
                    disconnected = true;
                    break;
                }
                Err(error) => return Err(error),
            }
        }
        let mut commands = Vec::new();
        while let Some(index) = self.input.iter().position(|byte| *byte == b'\n') {
            let line: Vec<_> = self.input.drain(..=index).collect();
            commands.push(
                String::from_utf8(line)
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
                    .trim_end_matches(['\r', '\n'])
                    .to_owned(),
            );
        }
        if disconnected && !self.input.is_empty() {
            commands.push(
                String::from_utf8(std::mem::take(&mut self.input))
                    .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?
                    .trim_end_matches('\r')
                    .to_owned(),
            );
        }
        Ok(commands)
    }
    pub fn log(&mut self, text: &str) -> io::Result<()> {
        if let Some(client) = &mut self.client {
            writeln!(client, "{text}")?;
        }
        Ok(())
    }
}
