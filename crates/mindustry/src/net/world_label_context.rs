// Source: core/src/mindustry/entities/comp/WorldLabelComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/core/NetClient.java:removeWorldLabel
use super::{Net, NetConnectionRef, rpc::RpcPacket, rpc_schema::RpcId};
use crate::{
    EntityId,
    core::net_client::NetClient,
    entities::world_labels::WorldLabelContext,
};
use std::io;

pub struct NetworkWorldLabelContext<'a> {
    pub net: &'a mut Net,
    /// Headless runtime has no client; a client endpoint always supplies its real NetClient.
    pub client: Option<&'a mut NetClient>,
}
impl WorldLabelContext for NetworkWorldLabelContext<'_> {
    fn is_client(&self) -> bool {
        self.net.client()
    }
    fn add_removed_entity(&mut self, id: EntityId) {
        self.client
            .as_mut()
            .expect("Client WorldLabel removal requires canonical NetClient")
            .add_removed_entity(id);
    }
    fn remove_world_label(
        &mut self,
        id: EntityId,
        target: Option<&NetConnectionRef>,
    ) -> io::Result<()> {
        if self.net.transmits(RpcId::RemoveWorldLabel) {
            let packet = RpcPacket::new(RpcId::RemoveWorldLabel, |output| output.write_i32(id))?;
            match target {
                // The original player.con can outlive the transport. A newer
                // session using that numeric ID must not receive its label.
                Some(connection) if self.net.connections.contains_session(connection) => {
                    self.net.send_rpc_to(connection.id(), &packet)?;
                }
                Some(_) => {}
                None => self.net.send_rpc(&packet)?,
            }
        }
        Ok(())
    }
}
