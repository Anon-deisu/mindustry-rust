// Source: core/src/mindustry/core/NetClient.java
// Source: core/src/mindustry/core/NetServer.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use super::{ClientCommands, HostAction, Logic, Net, PlayerWorld, player_ref};
use crate::{
    entities::entity_pool::EntityHandle,
    net::custom_packet_calls::{PacketContents, PacketDestination, send_custom_packet},
};
use mindustry_jvm_host::{
    JavaPacketHandler, MessageTarget, PacketHandlers, ReceivedPacket, SendPacket,
};
use std::io;

impl ClientCommands {
    pub(crate) fn java_packet_handlers(&self) -> Option<PacketHandlers> {
        self.java.provider.as_ref().map(|provider| provider.packet_handlers())
    }

    pub(crate) fn java_packet(
        &self,
        handler: &JavaPacketHandler,
        logic: &Logic,
        net: &Net,
        sender: Option<&EntityHandle>,
        packet: ReceivedPacket<'_>,
    ) -> io::Result<Vec<HostAction>> {
        let provider = self.java.provider.as_ref().unwrap();
        let player = sender.map(|p| player_ref(logic.players.resolve_handle(p), logic, net));
        provider.with_logic(logic, net, || provider.call_packet(handler, player.as_ref(), packet))
            .map_err(io::Error::other)
    }
}

pub(super) fn send(
    net: &mut Net,
    players: &PlayerWorld,
    target: Option<MessageTarget>,
    reliable: bool,
    key: Option<&str>,
    data: SendPacket,
) -> io::Result<()> {
    let destination = match target {
        None => PacketDestination::Server,
        Some(MessageTarget::Broadcast) => PacketDestination::Clients,
        Some(MessageTarget::Connection { player, identity }) => {
            let Some(con) = players.by_allocation_id(player).and_then(|player| player.con.as_ref())
                .filter(|con| con.allocation_id() == identity && net.connections.contains_session(con))
            else {
                return Ok(());
            };
            PacketDestination::Client(con.id())
        }
        Some(MessageTarget::Player(_)) => unreachable!("Call.clientPacket takes a NetConnection"),
    };
    let contents = match &data {
        SendPacket::Text(text) => PacketContents::Text(text.as_deref()),
        SendPacket::Binary(bytes) => PacketContents::Binary(bytes),
    };
    send_custom_packet(net, destination, reliable, key, contents)
}
