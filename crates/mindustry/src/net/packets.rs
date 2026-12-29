// Source: core/src/mindustry/net/Packets.java
use super::packet::{PRIORITY_HIGH, Packet, PacketCodec};
use crate::io::{
    data::{Reads, Writes},
    type_io,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    io::{self, Read, Write},
    sync::atomic::{AtomicI32, Ordering},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum KickReason {
    Kick,
    ClientOutdated,
    ServerOutdated,
    Banned,
    Gameover,
    RecentKick,
    NameInUse,
    IdInUse,
    NameEmpty,
    CustomClient,
    ServerClose,
    Vote,
    TypeMismatch,
    Whitelist,
    PlayerLimit,
    ServerRestarting,
}
impl KickReason {
    pub const ALL: [Self; 16] = [
        Self::Kick,
        Self::ClientOutdated,
        Self::ServerOutdated,
        Self::Banned,
        Self::Gameover,
        Self::RecentKick,
        Self::NameInUse,
        Self::IdInUse,
        Self::NameEmpty,
        Self::CustomClient,
        Self::ServerClose,
        Self::Vote,
        Self::TypeMismatch,
        Self::Whitelist,
        Self::PlayerLimit,
        Self::ServerRestarting,
    ];
    pub fn quiet(self) -> bool {
        self == Self::Gameover
    }
    pub fn name(self) -> &'static str {
        [
            "kick",
            "clientOutdated",
            "serverOutdated",
            "banned",
            "gameover",
            "recentKick",
            "nameInUse",
            "idInUse",
            "nameEmpty",
            "customClient",
            "serverClose",
            "vote",
            "typeMismatch",
            "whitelist",
            "playerLimit",
            "serverRestarting",
        ][self as usize]
    }
    pub fn text_key(self) -> String {
        format!("server.kicked.{}", self.name())
    }
    pub fn extra_text_key(self) -> String {
        format!("{}.text", self.text_key())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum AdminAction {
    Kick,
    Ban,
    Trace,
    Wave,
    SwitchTeam,
}
impl AdminAction {
    pub const ALL: [Self; 5] = [
        Self::Kick,
        Self::Ban,
        Self::Trace,
        Self::Wave,
        Self::SwitchTeam,
    ];
    pub fn name(self) -> &'static str {
        ["kick", "ban", "trace", "wave", "switchTeam"][self as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Connect {
    pub address_tcp: String,
}
impl Packet for Connect {
    fn priority(&self) -> i32 {
        PRIORITY_HIGH
    }
}
#[derive(Clone, Debug)]
pub struct Disconnect {
    pub reason: String,
}
impl Packet for Disconnect {
    fn priority(&self) -> i32 {
        PRIORITY_HIGH
    }
}

// Net.registerPacket calls the StreamBegin constructor once to record its class.
static LAST_ID: AtomicI32 = AtomicI32::new(1);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StreamBegin {
    pub id: i32,
    pub total: i32,
    pub type_id: i8,
}
impl StreamBegin {
    pub fn new(total: i32, type_id: i8) -> Self {
        Self {
            id: LAST_ID.fetch_add(1, Ordering::Relaxed),
            total,
            type_id,
        }
    }
}
impl Packet for StreamBegin {
    fn allow(&self, server: bool) -> bool {
        !server
    }
}
impl PacketCodec for StreamBegin {
    fn write<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()> {
        output.write_i32(self.id)?;
        output.write_i32(self.total)?;
        output.write_i8(self.type_id)
    }
    fn read<R: Read>(input: &mut Reads<R>) -> io::Result<Self> {
        // Net.newPacket constructs an instance before read replaces its ID.
        LAST_ID.fetch_add(1, Ordering::Relaxed);
        Ok(Self {
            id: input.read_i32()?,
            total: input.read_i32()?,
            type_id: input.read_i8()?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StreamChunk {
    pub id: i32,
    pub data: Vec<u8>,
}
impl Packet for StreamChunk {
    fn allow(&self, server: bool) -> bool {
        !server
    }
}
impl PacketCodec for StreamChunk {
    fn write<W: Write>(&self, output: &mut Writes<W>) -> io::Result<()> {
        output.write_i32(self.id)?;
        output.write_i16(self.data.len() as i16)?;
        output.write_all(&self.data)
    }
    fn read<R: Read>(input: &mut Reads<R>) -> io::Result<Self> {
        let id = input.read_i32()?;
        let length = type_io::array_length(input.read_i16()? as i32)?;
        Ok(Self {
            id,
            data: input.read_bytes(length)?,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct ConnectPacket {
    pub version: i32,
    pub version_type: Option<String>,
    pub mods: Vec<Option<String>>,
    pub name: Option<String>,
    pub locale: Option<String>,
    pub uuid: String,
    pub usid: Option<String>,
    pub mobile: bool,
    pub color: i32,
}
/// Shared decoded packet body retained by `ConnectPacketEvent` listeners.
/// Admission reads and mutates this same object after dispatch.
#[derive(Clone, Debug)]
pub struct ConnectPacketRef(std::rc::Rc<std::cell::RefCell<ConnectPacket>>);
impl ConnectPacketRef {
    pub fn new(packet: ConnectPacket) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(packet)))
    }
    pub fn borrow(&self) -> std::cell::Ref<'_, ConnectPacket> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, ConnectPacket> {
        self.0.borrow_mut()
    }
    pub fn allocation_id(&self) -> usize {
        std::rc::Rc::as_ptr(&self.0) as usize
    }
}
impl PartialEq for ConnectPacketRef {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for ConnectPacketRef {}
#[cfg(test)]
mod connect_packet_ref_tests {
    use super::*;

    #[test]
    fn event_ref_and_admission_share_packet_body() {
        let packet = ConnectPacketRef::new(ConnectPacket::default());
        let listener_ref = packet.clone();
        listener_ref.borrow_mut().name = Some("canonical-name".into());
        assert_eq!(packet.borrow().name.as_deref(), Some("canonical-name"));
        assert_eq!(packet, listener_ref);
    }
}
impl Packet for ConnectPacket {
    fn priority(&self) -> i32 {
        PRIORITY_HIGH
    }
}
impl ConnectPacket {
    /// Upstream writes the local build, not the packet's received version field.
    pub fn write_with_build<W: Write>(
        &self,
        output: &mut Writes<W>,
        local_build: i32,
    ) -> io::Result<()> {
        output.write_i32(local_build)?;
        type_io::write_string(output, self.version_type.as_deref())?;
        type_io::write_string(output, self.name.as_deref())?;
        type_io::write_string(output, self.locale.as_deref())?;
        type_io::write_string(output, self.usid.as_deref())?;
        let uuid = STANDARD
            .decode(&self.uuid)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        output.write_all(&uuid)?;
        output.write_i64(crc32fast::hash(&uuid) as i64)?;
        output.write_u8(self.mobile as u8)?;
        output.write_i32(self.color)?;
        output.write_i8(self.mods.len() as i8)?;
        for name in &self.mods {
            type_io::write_string(output, name.as_deref())?;
        }
        Ok(())
    }
    pub fn read<R: Read>(input: &mut Reads<R>) -> io::Result<Self> {
        let version = input.read_i32()?;
        let version_type = type_io::read_string(input)?;
        let name = type_io::read_string(input)?;
        let locale = type_io::read_string(input)?;
        let usid = type_io::read_string(input)?;
        // The server's identifier includes the eight platform bytes and the CRC long.
        let uuid = STANDARD.encode(input.read_bytes(16)?);
        let mobile = input.read_i8()? == 1;
        let color = input.read_i32()?;
        let length = type_io::array_length(input.read_i8()? as i32)?;
        let mut mods = Vec::with_capacity(length);
        for _ in 0..length {
            mods.push(type_io::read_string(input)?);
        }
        Ok(Self {
            version,
            version_type,
            mods,
            name,
            locale,
            uuid,
            usid,
            mobile,
            color,
        })
    }
}
