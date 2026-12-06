// Source: core/src/mindustry/entities/comp/WorldLabelComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/core/NetClient.java:removeWorldLabel
use super::{Net, arc_net_provider::ConnectionId, rpc::RpcPacket, rpc_schema::RpcId};
use crate::{
    EntityId,
    core::net_client::NetClient,
    entities::{sync_group::SyncEntity, world_labels::WorldLabelContext},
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
    fn remove_local_entity(
        &mut self,
        connection: ConnectionId,
        entity: &SyncEntity,
    ) -> io::Result<()> {
        let mut session = self.net.connections.get_mut(&connection).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotConnected,
                "WorldLabel target session was retired",
            )
        })?;
        if let Some(index) = session
            .local_entities
            .iter()
            .position(|entry| entry == entity)
        {
            session.local_entities.swap_remove(index);
        }
        Ok(())
    }
    fn remove_world_label(&mut self, id: EntityId, target: Option<ConnectionId>) -> io::Result<()> {
        if self.net.transmits(RpcId::RemoveWorldLabel) {
            let packet = RpcPacket::new(RpcId::RemoveWorldLabel, |output| output.write_i32(id))?;
            match target {
                Some(connection) => self.net.send_rpc_to(connection, &packet)?,
                None => self.net.send_rpc(&packet)?,
            }
        }
        Ok(())
    }
}
