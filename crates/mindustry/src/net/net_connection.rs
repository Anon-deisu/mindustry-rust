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
