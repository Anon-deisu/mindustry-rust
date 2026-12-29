// Source: core/src/mindustry/core/UI.java (message dialogs, fades and announcements)
use super::{GameHost, HostError, HostEventHub, HostValue};
use crate::{
    graphics::draw::align,
    ui::{
        Ui,
        announcements::Announcements,
        notifications::{InfoFades, MessageDialogs},
    },
};

// UI.java adds these actors synchronously. A later call in the same script
// must already see the new lastAnnouncement and any replacement by popup ID.
pub(super) struct Binding {
    dialogs: MessageDialogs,
    fades: InfoFades,
    announcements: Announcements,
}

impl HostEventHub {
    pub fn bind_ui_notifications(&self, ui: &Ui) {
        self.ui_notifications
            .set(Binding {
                dialogs: ui.error_message.clone(),
                fades: ui.info_fades.clone(),
                announcements: ui.announcements.clone(),
            })
            .ok()
            .unwrap();
    }
}

fn string(value: &HostValue) -> Result<String, HostError> {
    match value {
        HostValue::String(text) => Ok(text.clone()),
        HostValue::Utf16(units) => Ok(String::from_utf16_lossy(units)),
        HostValue::Null => Err(HostError::new("title cannot be null.")),
        _ => Err(HostError::new("Expected string")),
    }
}

// Label accepts null as an empty label. UI.showInfoPopup instead uses
// null to delete the actor with the supplied ID.
fn label(value: &HostValue) -> Result<String, HostError> {
    match value {
        HostValue::Null => Ok(String::new()),
        _ => string(value),
    }
}

fn nullable(value: &HostValue) -> Result<Option<String>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        _ => string(value).map(Some),
    }
}

fn integer(value: f64) -> Result<i32, HostError> {
    let n = value.trunc();
    if !(i32::MIN as f64..=i32::MAX as f64).contains(&n) {
        return Err(HostError::new(format!("Cannot convert {value} to int")));
    }
    Ok(n as i32)
}

impl GameHost<'_> {
    pub(super) fn ui_notification(
        &self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::Number;
        let ui = self.event_hub.ui_notifications.get().unwrap();
        let fade = |text: String, duration| {
            let margin = if self.logic.state.is_menu() {
                0.0
            } else {
                ui.announcements.core_info_margin()
            };
            ui.fades.show(text, duration, margin);
        };
        match (name, args) {
            ("showInfo", [text]) => ui.dialogs.show_info(label(text)?),
            ("showStartupInfo", [text]) => ui.dialogs.show_info_text(String::new(), label(text)?),
            ("showInfoText", [title, text]) => {
                ui.dialogs.show_info_text(string(title)?, label(text)?)
            }
            ("showSmall", [title, text]) => ui.dialogs.show_small(string(title)?, label(text)?),
            ("showText", [title, text]) => {
                ui.dialogs
                    .show_text(string(title)?, label(text)?, align::CENTER)
            }
            ("showText", [title, text, Number(align)]) => {
                ui.dialogs
                    .show_text(string(title)?, label(text)?, integer(*align)?)
            }
            ("showErrorMessage", [text]) => ui.dialogs.show_error_message(label(text)?),
            ("showInfoFade", [text]) => fade(label(text)?, 7.0),
            ("showInfoFade", [text, Number(seconds)]) => fade(label(text)?, *seconds as f32),
            ("showInfoToast", [text, Number(duration)]) => {
                ui.announcements.toast(label(text)?, *duration as f32);
            }
            (
                "showInfoPopup",
                [
                    text,
                    id,
                    Number(duration),
                    Number(align),
                    Number(top),
                    Number(left),
                    Number(bottom),
                    Number(right),
                ],
            ) => {
                ui.announcements.info_popup(
                    nullable(text)?,
                    nullable(id)?,
                    *duration as f32,
                    integer(*align)?,
                    [
                        integer(*top)?,
                        integer(*left)?,
                        integer(*bottom)?,
                        integer(*right)?,
                    ],
                );
            }
            ("announce", [text]) => ui.announcements.announce(label(text)?, 3.0),
            ("announce", [text, Number(duration)]) => {
                ui.announcements.announce(label(text)?, *duration as f32);
            }
            ("hasAnnouncement", []) => {
                return Ok(HostValue::Bool(ui.announcements.has_announcement()));
            }
            _ => return Err(HostError::new(format!("No matching UI.{name} overload"))),
        }
        Ok(HostValue::Undefined)
    }
}
