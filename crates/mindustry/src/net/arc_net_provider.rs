// Source: core/src/mindustry/net/ArcNetProvider.java
//! Mindustry packet serialization and the Arc TCP/UDP socket provider.
use crate::io::data::{Reads, Writes};
use std::io::{self, Read};

pub const FRAMEWORK_PACKET_ID: u8 = 254;
pub const PACKET_BUFFER_SIZE: usize = 32768;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FrameworkMessage {
    Ping { id: i32, is_reply: bool },
    DiscoverHost,
    KeepAlive,
    RegisterUdp { connection_id: i32 },
    RegisterTcp { connection_id: i32 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Frame {
    Framework(FrameworkMessage),
    Packet { id: u8, payload: Vec<u8> },
}

pub fn read_frame(bytes: &[u8]) -> io::Result<Option<Frame>> {
    if bytes.is_empty() {
        return Ok(None);
    }
    let mut input = Reads::new(bytes);
    let id = input.read_u8()?;
    if id == FRAMEWORK_PACKET_ID {
        let frame = Frame::Framework(read_framework(&mut input)?);
        if input.position() as usize != bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "trailing framework packet bytes",
            ));
        }
        return Ok(Some(frame));
    }
    let length = input.read_u16()? as usize;
    let compression = input.read_u8()?;
    if length > PACKET_BUFFER_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "packet exceeds ArcNet decompression buffer",
        ));
    }
    let payload = if compression == 0 {
        let payload = input.read_bytes(length)?;
        if input.position() as usize != bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "trailing packet bytes",
            ));
        }
        payload
    } else {
        lz4_flex::block::decompress(&bytes[input.position() as usize..], length)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?
    };
    Ok(Some(Frame::Packet { id, payload }))
}

#[path = "transport.rs"]
mod transport;
pub use transport::*;

pub fn write_frame(frame: &Frame, stream_chunk: bool) -> io::Result<Vec<u8>> {
    let mut output = Writes::new(Vec::new());
    match frame {
        Frame::Framework(message) => {
            output.write_u8(FRAMEWORK_PACKET_ID)?;
            match message {
                FrameworkMessage::Ping { id, is_reply } => {
                    output.write_u8(0)?;
                    output.write_i32(*id)?;
                    output.write_u8(*is_reply as u8)?;
                }
                FrameworkMessage::DiscoverHost => output.write_u8(1)?,
                FrameworkMessage::KeepAlive => output.write_u8(2)?,
                FrameworkMessage::RegisterUdp { connection_id } => {
                    output.write_u8(3)?;
                    output.write_i32(*connection_id)?;
                }
                FrameworkMessage::RegisterTcp { connection_id } => {
                    output.write_u8(4)?;
                    output.write_i32(*connection_id)?;
                }
            }
        }
        Frame::Packet { id, payload } => {
            if payload.len() > PACKET_BUFFER_SIZE {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "packet exceeds ArcNet serialization buffer",
                ));
            }
            output.write_u8(*id)?;
            output.write_u16(payload.len() as u16)?;
            if payload.len() < 36 || stream_chunk {
                output.write_u8(0)?;
                output.write_all(payload)?;
            } else {
                output.write_u8(1)?;
                output.write_all(&lz4_flex::block::compress(payload))?;
            }
        }
    }
    Ok(output.into_inner())
}
pub fn read_framework<R: Read>(input: &mut Reads<R>) -> io::Result<FrameworkMessage> {
    Ok(match input.read_u8()? {
        0 => FrameworkMessage::Ping {
            id: input.read_i32()?,
            is_reply: input.read_u8()? == 1,
        },
        1 => FrameworkMessage::DiscoverHost,
        2 => FrameworkMessage::KeepAlive,
        3 => FrameworkMessage::RegisterUdp {
            connection_id: input.read_i32()?,
        },
        4 => FrameworkMessage::RegisterTcp {
            connection_id: input.read_i32()?,
        },
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unknown framework message!",
            ));
        }
    })
}
