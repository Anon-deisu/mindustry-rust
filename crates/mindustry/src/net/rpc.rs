// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
// Source: core/src/mindustry/net/Packet.java
//! Generated packets defer argument resolution until delivery, just like DATA/handled().
use super::{
    arc_net_provider::Frame,
    rpc_schema::{RpcId, RpcSchema},
};
use crate::io::data::{Reads, Writes};
use std::io;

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
        let result = read(&mut input)?;
        if input.position() as usize != self.data.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "RPC {} has {} unread argument bytes",
                    self.schema().signature,
                    self.data.len() - input.position() as usize
                ),
            ));
        }
        Ok(result)
    }
}
