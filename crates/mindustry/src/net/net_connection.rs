// Source: core/src/mindustry/net/NetConnection.java
use super::{administration::Ratekeeper, arc_net_provider::ConnectionId};
use crate::{EntityId, entities::units::BuildPlan};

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

/// Shared session body retained by Net and synchronous connection events.
#[derive(Clone)]
pub struct NetConnectionRef(std::rc::Rc<std::cell::RefCell<NetConnection>>);

impl NetConnectionRef {
    pub fn new(connection: NetConnection) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(connection)))
    }
    pub fn borrow(&self) -> std::cell::Ref<'_, NetConnection> { self.0.borrow() }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, NetConnection> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.0) as usize }
}
impl std::fmt::Debug for NetConnectionRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("NetConnectionRef").field(&self.allocation_id()).finish()
    }
}
impl PartialEq for NetConnectionRef {
    fn eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &other.0) }
}
impl Eq for NetConnectionRef {}

/// Active sessions own the same bodies as references retained by event listeners.
/// Removing a disconnected session only releases the transport owner's reference.
#[derive(Default)]
pub struct ConnectionStore(std::collections::HashMap<ConnectionId, NetConnectionRef>);
impl ConnectionStore {
    pub fn get(&self, id: &ConnectionId) -> Option<std::cell::Ref<'_, NetConnection>> {
        self.0.get(id).map(NetConnectionRef::borrow)
    }
    pub fn get_mut(&self, id: &ConnectionId) -> Option<std::cell::RefMut<'_, NetConnection>> {
        self.0.get(id).map(NetConnectionRef::borrow_mut)
    }
    pub fn reference(&self, id: ConnectionId) -> NetConnectionRef { self.0[&id].clone() }
    pub fn values(&self) -> impl Iterator<Item = std::cell::Ref<'_, NetConnection>> {
        self.0.values().map(NetConnectionRef::borrow)
    }
    pub fn keys(&self) -> impl Iterator<Item = &ConnectionId> { self.0.keys() }
    pub fn insert(&mut self, id: ConnectionId, connection: NetConnection) -> Option<NetConnectionRef> {
        self.0.insert(id, NetConnectionRef::new(connection))
    }
    pub fn remove(&mut self, id: &ConnectionId) -> Option<NetConnectionRef> { self.0.remove(id) }
}
