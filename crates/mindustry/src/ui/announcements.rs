// Source: core/src/mindustry/core/UI.java (announce, showInfoToast, showInfoPopup)
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java (beginLaunch)
use super::{
    Bundle,
    element::{Bounds, TextMetrics},
    fonts::ContentIcons,
    fragments::hud_fragment::label_text,
    notifications::NoticeActions,
};
use crate::{
    arc::{graphics::Color, math::Interp},
    graphics::{
        Layer,
        draw::{DrawList, FontKind, align},
    },
};
use std::{cell::RefCell, rc::Rc};

mod hud_toasts;
pub use hud_toasts::HudToastView;

#[derive(Clone)]
pub struct Announcements(Rc<RefCell<AnnouncementState>>);
struct AnnouncementState {
    show_sector_land_info: bool,
    entries: Vec<Announcement>,
    next_id: u64,
    last_announcement: Option<u64>,
    core_info_margin: f32,
    hud_toasts: hud_toasts::HudToasts,
}
struct Announcement {
    id: u64,
    text: String,
    actions: NoticeActions,
    kind: AnnouncementKind,
}
enum AnnouncementKind {
    Announce,
    Toast {
        margin_top: f32,
    },
    Popup {
        id: Option<String>,
        align: i32,
        padding: [i32; 4],
    },
}

impl Announcement {
    // Table.align positions the padded cell, not the text inside it.
    fn center(&self, [w, h]: [f32; 2], [width, height]: [f32; 2], scale: f32) -> [f32; 2] {
        match self.kind {
            AnnouncementKind::Announce => [w / 2.0, h / 2.0],
            AnnouncementKind::Toast { margin_top } => {
                [w / 2.0, h - margin_top - 10.0 * scale - height / 2.0]
            }
            AnnouncementKind::Popup { align, padding, .. } => {
                let [top, left, bottom, right] = padding.map(|pad| pad as f32 * scale);
                let x = if align & align::RIGHT != 0 {
                    w - right - width / 2.0
                } else if align & align::LEFT != 0 {
                    left + width / 2.0
                } else {
                    (w + left - right) / 2.0
                };
                let y = if align & align::BOTTOM != 0 {
                    bottom + height / 2.0
                } else if align & align::TOP != 0 {
                    h - top - height / 2.0
                } else {
                    (h + bottom - top) / 2.0
                };
                [x, y]
            }
        }
    }
}

/// The application's live text resources, borrowed when the callback runs.
#[derive(Clone, Copy)]
pub struct AnnouncementText<'a> {
    pub bundle: &'a Bundle,
    pub icons: &'a ContentIcons,
}
impl Default for Announcements {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(AnnouncementState {
            show_sector_land_info: true,
            entries: Vec::new(),
            next_id: 0,
            last_announcement: None,
            core_info_margin: 0.0,
            hud_toasts: hud_toasts::HudToasts::default(),
        })))
    }
}
impl Announcements {
    pub fn show_sector_land_info(&self) -> bool {
        self.0.borrow().show_sector_land_info
    }
    pub fn set_show_sector_land_info(&self, value: bool) {
        self.0.borrow_mut().show_sector_land_info = value;
    }
    pub fn sector_landed(
        &self,
        sector_name: String,
        resource_names: Vec<String>,
        source: AnnouncementText<'_>,
    ) {
        let resources = if resource_names.is_empty() {
            String::new()
        } else {
            format!(
                "[lightgray]{}[white] {}",
                source.bundle.resolve("@sectors.resources"),
                resource_names
                    .iter()
                    .map(|name| source.icons.unicode_str(name))
                    .collect::<Vec<_>>()
                    .join(" ")
            )
        };
        let text = format!("[accent]{sector_name}\n{resources}");
        self.announce(text, 5.0);
    }
    pub fn has_announcement(&self) -> bool {
        let state = self.0.borrow();
        state
            .last_announcement
            .is_some_and(|last| state.entries.iter().any(|entry| entry.id == last))
    }
    pub fn announce(&self, text: String, duration: f32) {
        // UI.announce calls Table.act(0.1f) before adding it to the scene.
        let mut actions = NoticeActions::fade(duration, Interp::POW4_IN);
        actions.act(0.1);
        self.push(Announcement {
            id: 0,
            text,
            actions,
            kind: AnnouncementKind::Announce,
        });
    }
    pub(super) fn set_core_info_margin(&self, margin: f32) {
        self.0.borrow_mut().core_info_margin = margin;
    }
    pub(crate) fn core_info_margin(&self) -> f32 {
        self.0.borrow().core_info_margin
    }
    pub fn toast(&self, text: String, duration: f32) {
        // UI.showInfoToast captures the current coreinfo height when the table is created.
        let margin_top = self.core_info_margin();
        self.push(Announcement {
            id: 0,
            text,
            actions: NoticeActions::delay(duration * 0.9, Some(duration * 0.1)),
            kind: AnnouncementKind::Toast { margin_top },
        });
    }
    pub fn info_popup(
        &self,
        text: Option<String>,
        id: Option<String>,
        duration: f32,
        align: i32,
        padding: [i32; 4],
    ) {
        if let Some(key) = &id {
            self.0.borrow_mut().entries.retain(|entry| {
                !matches!(&entry.kind, AnnouncementKind::Popup { id: Some(old), .. } if old == key)
            });
        }
        if let Some(text) = text {
            self.push(Announcement {
                id: 0,
                text,
                actions: NoticeActions::delay(duration, None),
                kind: AnnouncementKind::Popup { id, align, padding },
            });
        }
    }

    fn push(&self, mut entry: Announcement) {
        let mut state = self.0.borrow_mut();
        entry.id = state.next_id;
        state.next_id += 1;
        // UI.showInfoPopup never sets lastAnnouncement (used by MessageI).
        if !matches!(entry.kind, AnnouncementKind::Popup { .. }) {
            state.last_announcement = Some(entry.id);
        }
        state.entries.push(entry);
    }

    pub(super) fn update_hud_toasts(&self, delta_seconds: f32) {
        self.0.borrow_mut().hud_toasts.update(delta_seconds);
    }

    pub fn update(&self, delta_seconds: f32, hud_shown: bool) {
        self.0.borrow_mut().entries.retain_mut(|entry| {
            // Group.act skips invisible actors. Only the center announcement
            // uses update() rather than visible() and removes itself when hidden.
            if !hud_shown {
                return !matches!(entry.kind, AnnouncementKind::Announce);
            }
            entry.actions.act(delta_seconds)
        });
    }

    pub(super) fn draw(
        &self,
        list: &mut DrawList,
        metrics: &impl TextMetrics,
        bundle: &Bundle,
        viewport: [f32; 2],
        scene: Bounds,
        scale: f32,
        front: bool,
    ) {
        let state = self.0.borrow();
        let mut overlay = DrawList::default();
        overlay.z = Layer::MAX + 1.0;
        for entry in &state.entries {
            // UI.announce moves its table to the front on every act.
            if matches!(entry.kind, AnnouncementKind::Announce) != front {
                continue;
            }
            let text = label_text(bundle, &entry.text);
            let margin = if front { 8.0 } else { 4.0 } * scale;
            let width = metrics.width(text, FontKind::Outline, scale) + margin * 2.0;
            let height = metrics.wrapped_height(text, FontKind::Outline, scale, f32::INFINITY)
                + margin * 2.0;
            let alpha = entry.actions.alpha;
            let extent = if front { viewport } else { [scene.width, scene.height] };
            let [x, y] = entry.center(extent, [width, height], scale);
            let center = [scene.x + x, scene.y + y];
            overlay.color = Color::new(0.0, 0.0, 0.0, 0.3 * alpha);
            overlay.rect(
                center[0] - width / 2.0,
                center[1] - height / 2.0,
                width,
                height,
            );
            overlay.color = Color::new(1.0, 1.0, 1.0, alpha);
            let (anchor, align) = if front {
                (center, align::CENTER)
            } else {
                ([center[0] - width / 2.0 + margin, center[1]], align::LEFT)
            };
            overlay.text(text, anchor, scale, 0.0, align, FontKind::Outline);
        }
        list.commands.append(&mut overlay.commands);
    }

    pub(super) fn clear_messages(&self) {
        let mut state = self.0.borrow_mut();
        state.entries.clear();
        state.last_announcement = None;
        state.core_info_margin = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        io::type_io,
        net::{hud_calls::read_client, rpc::RpcPacket, rpc_schema::RpcId},
        ui::fragments::hud_fragment::HudFragment,
    };

    #[test]
    fn popup_packets_preserve_padding_order_and_id_lifetimes() -> std::io::Result<()> {
        let messages = Announcements::default();
        let mut hud = HudFragment::default();
        let mut deliver = |rpc, text: Option<&str>, alignment| {
            let packet = RpcPacket::new(rpc, |out| {
                type_io::write_string(out, text)?;
                if matches!(rpc, RpcId::InfoPopup2 | RpcId::InfoPopupReliable2) {
                    type_io::write_string(out, Some("same"))?;
                }
                out.write_f32(5.0)?;
                out.write_i32(alignment)?;
                for pad in [10, 20, 30, 40] {
                    out.write_i32(pad)?;
                }
                Ok(())
            })?;
            read_client(&mut hud, &messages, &packet)
        };
        deliver(RpcId::InfoPopup, Some("first"), align::CENTER)?;
        deliver(
            RpcId::InfoPopupReliable,
            Some("second"),
            align::LEFT | align::BOTTOM,
        )?;
        deliver(RpcId::InfoPopup2, Some("old"), align::TOP)?;
        messages.update(2.0, true);
        deliver(
            RpcId::InfoPopupReliable2,
            Some("new"),
            align::RIGHT | align::TOP,
        )?;
        assert!(!messages.has_announcement());
        {
            let state = messages.0.borrow();
            let center = |i: usize| state.entries[i].center([800.0, 600.0], [100.0, 40.0], 2.0);
            assert_eq!(state.entries.len(), 3);
            assert_eq!(center(0), [380.0, 320.0]);
            assert_eq!(center(1), [90.0, 80.0]);
            assert_eq!(center(2), [670.0, 560.0]);
            assert_eq!(state.entries[2].text, "new");
            assert_eq!(state.entries[2].actions.elapsed, 0.0);
        }
        deliver(RpcId::InfoPopup, None, 0)?;
        assert_eq!(messages.0.borrow().entries.len(), 3);
        messages.update(3.0, true);
        messages.update(0.0, true);
        assert_eq!(messages.0.borrow().entries.len(), 1);
        assert_eq!(messages.0.borrow().entries[0].actions.alpha, 1.0);
        deliver(RpcId::InfoPopup2, None, 0)?;
        assert!(messages.0.borrow().entries.is_empty());
        Ok(())
    }

    #[test]
    fn hidden_toasts_pause_but_center_announcements_are_removed() -> std::io::Result<()> {
        let mut hud = HudFragment::default();
        let messages = Announcements::default();
        let announce = RpcPacket::new(RpcId::Announce, |out| {
            type_io::write_string(out, Some("center"))
        })?;
        read_client(&mut hud, &messages, &announce)?;
        assert!(messages.has_announcement());
        assert_eq!(messages.0.borrow().entries[0].actions.elapsed, 0.1);
        messages.update(0.1, false);
        assert!(!messages.has_announcement());
        let toast = RpcPacket::new(RpcId::InfoToast, |out| {
            type_io::write_string(out, Some("toast"))?;
            out.write_f32(10.0)
        })?;
        read_client(&mut hud, &messages, &toast)?;
        messages.update(9.0, false);
        assert!(messages.has_announcement());
        messages.update(9.0, true);
        assert_eq!(messages.0.borrow().entries[0].actions.alpha, 1.0);
        messages.update(0.5, true);
        assert!((messages.0.borrow().entries[0].actions.alpha - 0.5).abs() < 0.00001);
        messages.update(0.5, true);
        messages.update(0.0, true);
        assert!(!messages.has_announcement());
        Ok(())
    }
}
