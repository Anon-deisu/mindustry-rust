// Source: core/src/mindustry/net/Packet.java
use crate::io::data::{Reads, Writes};
use std::io::{self, Read, Write};

pub const PRIORITY_LOW: i32 = 0;
pub const PRIORITY_NORMAL: i32 = 1;
pub const PRIORITY_HIGH: i32 = 2;

/// Serialization and delivery policy shared by generated and built-in packets.
pub trait Packet {
    fn priority(&self) -> i32 {
        PRIORITY_NORMAL
    }
    fn allow(&self, _server: bool) -> bool {
        true
    }
}

pub trait PacketCodec: Packet + Sized {
    fn read<R: Read>(input: &mut Reads<R>) -> io::Result<Self>;
    fn write<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()>;
}
