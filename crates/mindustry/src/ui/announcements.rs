// Source: core/src/mindustry/core/UI.java (announce)
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java (beginLaunch)
use super::{Bundle, element::TextMetrics, fonts::ContentIcons};
use crate::{
    arc::graphics::Color,
    graphics::{
        Layer,
        draw::{DrawList, FontKind, align},
    },
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone)]
pub struct Announcements(Rc<RefCell<AnnouncementState>>);
struct AnnouncementState {
    show_sector_land_info: bool,
    entries: Vec<Announcement>,
}
struct Announcement {
    text: String,
    elapsed: f32,
    duration: f32,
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
        // Table.act(0.1f) occurs before adding the original announcement to the scene.
        self.0.borrow_mut().entries.push(Announcement {
            text,
            elapsed: 0.1,
            duration: 5.0,
        });
    }
    pub fn update(&self, delta_seconds: f32, visible: bool) {
        let mut state = self.0.borrow_mut();
        if !visible {
            state.entries.clear();
            return;
        }
        for entry in &mut state.entries {
            entry.elapsed += delta_seconds;
        }
        state.entries.retain(|entry| entry.elapsed < entry.duration);
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        metrics: &impl TextMetrics,
        viewport: [f32; 2],
        scale: f32,
    ) {
        let state = self.0.borrow();
        let mut overlay = DrawList::default();
        overlay.z = Layer::MAX;
        for entry in &state.entries {
            let text = &entry.text;
            let width = text
                .lines()
                .map(|line| metrics.width(line, FontKind::Outline, scale))
                .fold(0.0_f32, f32::max);
            let height =
                metrics.line_height(FontKind::Outline, scale) * text.split('\n').count() as f32;
            let alpha = 1.0 - (entry.elapsed / entry.duration).clamp(0.0, 1.0).powi(4);
            overlay.color = Color::new(0.0, 0.0, 0.0, 0.3 * alpha);
            overlay.rect(
                (viewport[0] - width) / 2.0 - 8.0 * scale,
                (viewport[1] - height) / 2.0 - 8.0 * scale,
                width + 16.0 * scale,
                height + 16.0 * scale,
            );
            overlay.color = Color::new(1.0, 1.0, 1.0, alpha);
            overlay.text(
                text.clone(),
                [viewport[0] / 2.0, viewport[1] / 2.0],
                scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        list.commands.append(&mut overlay.commands);
    }
}
