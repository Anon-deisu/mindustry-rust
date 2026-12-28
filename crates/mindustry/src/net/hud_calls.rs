// Source: core/src/mindustry/ui/Menus.java (setHudText, announce, infoToast, infoPopup)
use super::{rpc::RpcPacket, rpc_schema::RpcId};
use crate::{
    io::type_io,
    ui::{announcements::Announcements, fragments::hud_fragment::HudFragment},
};
use std::io;

/// Both transport variants invoke the same Menus body after world loading.
pub fn read_client(
    hud: &mut HudFragment,
    announcements: &Announcements,
    packet: &RpcPacket,
) -> io::Result<()> {
    packet.read(|input| {
        match packet.id {
            RpcId::SetHudText | RpcId::SetHudTextReliable => {
                if let Some(message) = type_io::read_string(input)? {
                    hud.set_hud_text(message);
                }
            }
            RpcId::HideHudText => hud.toggle_hud_text(false),
            RpcId::Announce => {
                if let Some(message) = type_io::read_string(input)? {
                    announcements.announce(message, 3.0);
                }
            }
            RpcId::InfoToast => {
                let message = type_io::read_string(input)?;
                let duration = input.read_f32()?;
                if let Some(message) = message {
                    announcements.toast(message, duration);
                }
            }
            RpcId::InfoPopup
            | RpcId::InfoPopup2
            | RpcId::InfoPopupReliable
            | RpcId::InfoPopupReliable2 => {
                let message = type_io::read_string(input)?;
                let id = match packet.id {
                    RpcId::InfoPopup2 | RpcId::InfoPopupReliable2 => type_io::read_string(input)?,
                    _ => None,
                };
                let duration = input.read_f32()?;
                let align = input.read_i32()?;
                let padding = [
                    input.read_i32()?,
                    input.read_i32()?,
                    input.read_i32()?,
                    input.read_i32()?,
                ];
                announcements.info_popup(message, id, duration, align, padding);
            }
            _ => unreachable!(),
        }
        Ok(())
    })
}
