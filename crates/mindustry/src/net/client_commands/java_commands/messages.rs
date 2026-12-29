// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/core/NetClient.java
// Source: core/src/mindustry/ui/Menus.java
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use super::{ClientCommands, LocalCommandMessage, Net, PlayerWorld};
use crate::{
    io::type_io,
    modding::java_mod::{ChatMessage, MenuCall, MessageTarget},
    net::{call, rpc::RpcPacket, rpc_schema::RpcId},
};
use std::io;

/// These generated variants have no local body. Serialize only after resolving
/// the original connection, which can be available before PlayerJoin.
fn send_remote(
    net: &mut Net,
    players: &PlayerWorld,
    target: MessageTarget,
    id: RpcId,
    encode: impl FnOnce() -> io::Result<RpcPacket>,
) -> io::Result<()> {
    if !net.transmits(id) {
        return Ok(());
    }
    match target {
        MessageTarget::Broadcast => net.send_rpc(&encode()?),
        MessageTarget::Connection { player, identity } => {
            let Some(con) = players
                .by_allocation_id(player)
                .and_then(|player| player.con.as_ref())
            else {
                return Ok(());
            };
            if con.allocation_id() == identity && net.connections.contains_session(con) {
                net.send_rpc_to(con.id(), &encode()?)?;
            }
            Ok(())
        }
        MessageTarget::Player(_) => unreachable!("Player.sendMessage has its own local body"),
    }
}

impl ClientCommands {
    pub(super) fn java_chat(
        &mut self,
        net: &mut Net,
        players: &PlayerWorld,
        target: MessageTarget,
        sender: Option<usize>,
        message: ChatMessage,
        local_message: &mut dyn FnMut(LocalCommandMessage),
    ) -> io::Result<()> {
        let from = sender.map(|identity| players.by_allocation_id(identity).unwrap());
        let (text, raw) = match message {
            ChatMessage::Formatted { text, raw } => (text, raw),
            ChatMessage::Unformatted(raw) => ((self.chat_formatter)(from, &raw), Some(raw)),
        };
        let sender = from.map(|player| player.id);
        if let MessageTarget::Player(identity) = target {
            let player = players.by_allocation_id(identity).unwrap();
            self.send_player(net, player, &text, raw.as_deref(), sender, local_message)
        } else {
            send_remote(net, players, target, RpcId::SendMessage2, || {
                call::chat_packet(&text, raw.as_deref(), sender)
            })
        }
    }
}

pub(super) fn menu(
    net: &mut Net,
    players: &PlayerWorld,
    target: MessageTarget,
    call: MenuCall,
) -> io::Result<()> {
    use MenuCall::*;
    let id = match &call {
        Announce(_) => RpcId::Announce,
        InfoMessage(_) => RpcId::InfoMessage,
        InfoToast { .. } => RpcId::InfoToast,
        WarningToast { .. } => RpcId::WarningToast,
        InfoPopup {
            reliable, with_id, ..
        } => match (*reliable, *with_id) {
            (false, false) => RpcId::InfoPopup,
            (false, true) => RpcId::InfoPopup2,
            (true, false) => RpcId::InfoPopupReliable,
            (true, true) => RpcId::InfoPopupReliable2,
        },
        HudText { reliable: true, .. } => RpcId::SetHudTextReliable,
        HudText {
            reliable: false, ..
        } => RpcId::SetHudText,
        HideHudText => RpcId::HideHudText,
    };
    send_remote(net, players, target, id, || {
        RpcPacket::new(id, |out| match call {
            Announce(text) | InfoMessage(text) | HudText { text, .. } => {
                type_io::write_string(out, text.as_deref())
            }
            InfoToast { text, duration } => {
                type_io::write_string(out, text.as_deref())?;
                out.write_f32(duration)
            }
            WarningToast { unicode, text } => {
                out.write_i32(unicode)?;
                type_io::write_string(out, text.as_deref())
            }
            InfoPopup {
                text,
                id,
                with_id,
                duration,
                align,
                padding,
                ..
            } => {
                type_io::write_string(out, text.as_deref())?;
                if with_id {
                    type_io::write_string(out, id.as_deref())?;
                }
                out.write_f32(duration)?;
                out.write_i32(align)?;
                for side in padding {
                    out.write_i32(side)?;
                }
                Ok(())
            }
            HideHudText => Ok(()),
        })
    })
}
