// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
// Source: core/src/mindustry/net/Packet.java
// Source: core/src/mindustry/io/TypeIO.java:readEntity
//! Generated packets defer argument resolution until delivery, just like DATA/handled().
use super::{
    arc_net_provider::Frame,
    rpc_schema::{RpcId, RpcSchema},
};
use crate::{
    core::World,
    entities::{entity_pool::EntityHandle, sync_group::SyncEntity},
    io::data::{Reads, Writes},
};
use std::io;

/// CallGenerator casts TypeIO.readEntity's current Groups.sync entry to Player.
pub fn read_player_handle(
    input: &mut Reads<&[u8]>,
    world: &World,
) -> io::Result<Option<EntityHandle>> {
    match world.sync_entities.get_by_id(input.read_i32()?) {
        Some(SyncEntity::Player(player)) => Ok(Some(player)),
        None => Ok(None),
        Some(_) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Groups.sync entity is not a Player",
        )),
    }
}

#[derive(Clone, Debug)]
pub struct RpcPacket {
    pub id: RpcId,
    pub data: Vec<u8>,
}
impl RpcPacket {
    pub fn new(
        id: RpcId,
        write: impl FnOnce(&mut Writes<Vec<u8>>) -> io::Result<()>,
    ) -> io::Result<Self> {
        let mut output = Writes::new(Vec::new());
        write(&mut output)?;
        Ok(Self {
            id,
            data: output.into_inner(),
        })
    }
    pub fn schema(&self) -> &'static RpcSchema {
        self.id.schema()
    }
    pub fn frame(&self) -> Frame {
        Frame::Packet {
            id: self.id as u8,
            payload: self.data.clone(),
        }
    }
    pub fn read<T>(&self, read: impl FnOnce(&mut Reads<&[u8]>) -> io::Result<T>) -> io::Result<T> {
        let mut input = Reads::new(self.data.as_slice());
        // CallGenerator's handled() reads the declared fields from DATA and
        // does not reject extra bytes. Keep delivery compatible with that
        // generated behavior.
        read(&mut input)
    }
}
