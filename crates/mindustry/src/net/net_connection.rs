// Source: core/src/mindustry/net/NetConnection.java
use super::{administration::Ratekeeper, arc_net_provider::ConnectionId};
use crate::{EntityId, entities::units::BuildPlan};
use std::{
    cell::{Ref, RefCell, RefMut},
    collections::HashMap,
    rc::Rc,
};

/// Network session metadata references the canonical PlayerWorld by entity ID.
pub struct NetConnection {
    pub id: ConnectionId,
    pub address: String,
    pub uuid: String,
    pub usid: String,
    pub mobile: bool,
    pub modclient: bool,
    pub player: Option<EntityId>,
    pub kicked: bool,
    pub connect_time: i64,
    pub last_received_client_snapshot: i32,
    pub last_received_client_time: i64,
    pub rejected_requests: Vec<BuildPlan>,
    pub chat_rate: Ratekeeper,
    pub packet_rate: Ratekeeper,
    /// ArcConnection's last generated-packet handler failure time.
    pub last_error_time: i64,
    pub local_entities: Vec<crate::entities::sync_group::SyncEntity>,
    pub has_connected: bool,
    pub has_begun_connecting: bool,
    pub determining_assets: bool,
    pub receiving_assets: bool,
    pub has_disconnected: bool,
    pub view_width: f32,
    pub view_height: f32,
    pub view_x: f32,
    pub view_y: f32,
}
impl NetConnection {
    pub fn new(id: ConnectionId, address: String, now_millis: i64) -> Self {
        Self {
            id,
            address,
            uuid: "AAAAAAAA".into(),
            usid: "AAAAAAAA".into(),
            mobile: false,
            modclient: false,
            player: None,
            kicked: false,
            connect_time: now_millis,
            last_received_client_snapshot: -1,
            last_received_client_time: 0,
            rejected_requests: Vec::new(),
            chat_rate: Ratekeeper::default(),
            packet_rate: Ratekeeper::default(),
            last_error_time: 0,
            local_entities: Vec::new(),
            has_connected: false,
            has_begun_connecting: false,
            determining_assets: false,
            receiving_assets: false,
            has_disconnected: false,
            view_width: 0.0,
            view_height: 0.0,
            view_x: 0.0,
            view_y: 0.0,
        }
    }
}

/// Stable reference to the canonical connection body owned by `ConnectionStore`.
///
/// Each session body lives in an `Rc<RefCell>` and the store holds one strong
/// reference. Events retain another reference for synchronous dispatch and
/// therefore observe listener mutations in the same body used by packet
/// admission and RPC handlers. A retained event reference also keeps the body
/// alive after transport removal, matching Arc's listener-visible identity.
#[derive(Clone)]
pub struct NetConnectionRef(Rc<RefCell<NetConnection>>);
impl std::fmt::Debug for NetConnectionRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("NetConnectionRef")
            .field(&self.0.as_ptr())
            .finish()
    }
}
impl PartialEq for NetConnectionRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for NetConnectionRef {}
impl NetConnectionRef {
    pub(crate) fn new(connection: NetConnection) -> Self {
        Self(Rc::new(RefCell::new(connection)))
    }
    pub fn borrow(&self) -> Ref<'_, NetConnection> {
        self.0.borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, NetConnection> {
        self.0.borrow_mut()
    }
    pub fn id(&self) -> ConnectionId {
        self.borrow().id
    }
    /// Identity of this retained session body, independent of its connection ID.
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(&self.0) as usize
    }
}

/// Active sessions own their canonical bodies; references retained by events
/// point to those exact bodies instead of cloning connection metadata.
#[derive(Default)]
pub struct ConnectionStore(HashMap<ConnectionId, NetConnectionRef>);
impl ConnectionStore {
    pub fn get(&self, id: &ConnectionId) -> Option<Ref<'_, NetConnection>> {
        self.0.get(id).map(NetConnectionRef::borrow)
    }
    pub fn get_mut(&self, id: &ConnectionId) -> Option<RefMut<'_, NetConnection>> {
        self.0.get(id).map(NetConnectionRef::borrow_mut)
    }
    pub fn reference(&self, id: ConnectionId) -> NetConnectionRef {
        self.0
            .get(&id)
            .expect("connection reference requires active session")
            .clone()
    }
    pub fn contains_session(&self, connection: &NetConnectionRef) -> bool {
        self.0.get(&connection.id()) == Some(connection)
    }
    pub fn values(&self) -> impl Iterator<Item = Ref<'_, NetConnection>> {
        self.0.values().map(NetConnectionRef::borrow)
    }
    pub fn keys(&self) -> impl Iterator<Item = &ConnectionId> {
        self.0.keys()
    }
    pub fn insert(
        &mut self,
        id: ConnectionId,
        connection: NetConnection,
    ) -> Option<NetConnectionRef> {
        self.0.insert(id, NetConnectionRef::new(connection))
    }
    pub fn remove(&mut self, id: &ConnectionId) -> Option<NetConnectionRef> {
        self.0.remove(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_event_ref_is_the_store_connection() {
        let mut store = ConnectionStore::default();
        store.insert(17, NetConnection::new(17, "127.0.0.1".into(), 1));
        let event_ref = store.reference(17);
        event_ref.borrow_mut().kicked = true;
        assert!(store.get(&17).unwrap().kicked);

        let removed = store.remove(&17).unwrap();
        assert_eq!(removed, event_ref);
        assert!(event_ref.borrow().kicked);
        event_ref.borrow_mut().uuid = "event-mutated-uuid".into();
        assert_eq!(removed.borrow().uuid, "event-mutated-uuid");
    }
}
