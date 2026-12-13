// Source: core/src/mindustry/ui/Menus.java (HUD text, announce, infoPopup, infoToast, warningToast)
// Source: core/src/mindustry/core/UI.java (announce, showInfoPopup, showInfoToast)
//! Client RPC bodies operating on the application's live HUD and announcements.

use crate::{
    core::{Logic, runtime_context::RuntimeServices},
    graphics::draw::FontKind,
    io::type_io,
    logic::message_runtime::schedule_hud_toast,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    ui::{
        announcements::{AnnouncementText, Announcements, HudToastTask},
        dialogs::full_text_dialog::label_text,
        fragments::hud_fragment::HudFragment,
    },
};
use std::io;

/// Both reliable and unreliable setHudText calls execute this same body.
pub fn set_hud_text(hud: &mut HudFragment, message: Option<String>) {
    // Menus.setHudText explicitly leaves the current text untouched for null.
    if let Some(message) = message {
        hud.set_hud_text(message);
    }
}

pub fn hide_hud_text(hud: &mut HudFragment) {
    hud.toggle_hud_text(false);
}

pub fn announce(
    announcements: &Announcements,
    message: Option<String>,
    text: AnnouncementText<'_>,
) {
    // UI.announce(String) uses its three-second center announcement overload.
    // Menus.announce explicitly ignores a null message, but accepts empty text.
    if let Some(message) = message {
        announcements.announce(message, 3.0, text);
    }
}

/// Menus.infoPopup[Reliable] shares the UI body, with an optional second wire String.
pub fn read_info_popup(packet: &RpcPacket, services: &RuntimeServices<'_>) -> io::Result<()> {
    let (message, id, duration, alignment, padding) = packet.read(|input| {
        let message = type_io::read_string(input)?;
        let id = if matches!(packet.id, RpcId::InfoPopup2 | RpcId::InfoPopupReliable2) {
            type_io::read_string_utf16(input)?
        } else {
            None
        };
        let duration = input.read_f32()?;
        let alignment = input.read_i32()?;
        // Arc Cell.pad takes top, left, bottom, right in this order.
        let padding = [input.read_i32()?, input.read_i32()?, input.read_i32()?, input.read_i32()?];
        Ok((message, id, duration, alignment, padding))
    })?;
    services.announcements.as_ref().unwrap().show_info_popup(
        message, id, duration, alignment, padding, services.announcement_text.unwrap(),
    );
    Ok(())
}

pub fn read_info_toast(
    packet: &RpcPacket, in_menu: bool, services: &RuntimeServices<'_>,
) -> io::Result<()> {
    let (message, duration) = packet.read(|input| {
        Ok((type_io::read_string(input)?, input.read_f32()?))
    })?;
    if let Some(message) = message {
        let source = services.announcement_text.unwrap();
        services.announcements.as_ref().unwrap().show_info_toast(
            label_text(&message, source.bundle).to_owned(), duration, in_menu, source,
        );
    }
    Ok(())
}

pub fn read_warning_toast(
    packet: &RpcPacket, logic: &mut Logic, services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let (unicode, text) = packet.read(|input| {
        Ok((input.read_i32()? as u16, type_io::read_string(input)?))
    })?;
    // Menus casts to a Java char and checks Fonts.icon before calling HudFragment.
    let (Some(text), Some(icon)) = (text, char::from_u32(u32::from(unicode))) else {
        return Ok(());
    };
    let source = services.announcement_text.unwrap();
    if !source.layout.has_glyph(unicode, FontKind::Icon) || logic.state.is_menu() {
        return Ok(());
    }
    let owner = services.announcements.as_ref().unwrap().clone();
    let task = HudToastTask::with_icon(owner, icon, label_text(&text, source.bundle).to_owned());
    schedule_hud_toast(task, &mut logic.world, services)
}
