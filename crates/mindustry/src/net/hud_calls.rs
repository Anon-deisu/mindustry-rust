// Source: core/src/mindustry/ui/Menus.java (setHudText, hideHudText, setHudTextReliable, announce)
// Source: core/src/mindustry/core/UI.java (announce)
//! Client RPC bodies operating on the application's live HUD and announcements.

use crate::ui::{
    announcements::{AnnouncementText, Announcements},
    fragments::hud_fragment::HudFragment,
};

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
