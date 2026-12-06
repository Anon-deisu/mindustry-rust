// Source: core/src/mindustry/core/UI.java (announce, hasAnnouncement, showInfoToast)
// Source: core/src/mindustry/ui/fragments/HudFragment.java (scheduleToast, hasToast, showToast)
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java (beginLaunch)
use super::{Bundle, element::TextMetrics, fonts::{ContentIconSource, icon_code}};
use crate::{
    arc::{graphics::Color, util::time::Time},
    graphics::{Layer, draw::{DrawList, FontKind, align}},
};
use std::{cell::{Cell, RefCell}, rc::Rc};

/// Layout is measured by the same live font objects used by the native batch.
pub trait AnnouncementLayout: TextMetrics {
    fn glyph_min_size(&self, character: char, font: FontKind) -> f32;
}

/// The actual `coreinfo` actor. showInfoToast reads its properties when created.
pub trait CoreInfoView {
    fn visible(&self) -> bool;
    fn preferred_height(&self) -> f32;
    fn set_last_damaged_core(&self, core: crate::world::building_ref::BuildingRef);
}

#[derive(Clone)]
pub struct Announcements(Rc<RefCell<AnnouncementState>>);
struct AnnouncementState {
    show_sector_land_info: bool,
    entries: Vec<Announcement>,
    last_announcement: Option<Rc<Cell<bool>>>,
    last_toast: i64,
    scale: f32,
    core_info: Option<Rc<dyn CoreInfoView>>,
}
struct Announcement {
    parent: Rc<Cell<bool>>,
    visible: bool,
    text: String,
    scale: f32,
    size: [f32; 2],
    kind: AnnouncementKind,
}
enum AnnouncementKind {
    Center { fade: Fade, remove: bool },
    InfoToast { phase: InfoToastPhase, duration: f32, margin_top: f32 },
    Notification { phase: NotificationPhase, icon: char, icon_size: f32, table_attached: bool },
}
enum InfoToastPhase {
    Delay(f32),
    Fade(Fade),
    Remove,
}
enum NotificationPhase {
    In(Fade),
    Hold(f32),
    InstallOut,
    Out(Fade),
    Remove,
}
struct Fade {
    time: f32,
    duration: f32,
    progress: f32,
}
impl Fade {
    fn new(duration: f32) -> Self { Self { time: 0.0, duration, progress: 0.0 } }
    /// Arc TemporalAction tests completion before division and interpolation.
    fn act(&mut self, delta: f32) -> bool {
        self.time += delta;
        let complete = self.time >= self.duration;
        self.progress = if complete { 1.0 } else { self.time / self.duration };
        complete
    }
}
fn fade(value: f32) -> f32 {
    value * value * value * (value * (value * 6.0 - 15.0) + 10.0)
}

/// The application's live text resources, borrowed at the actual show callback.
#[derive(Clone, Copy)]
pub struct AnnouncementText<'a> {
    pub bundle: &'a Bundle,
    pub icons: &'a dyn ContentIconSource,
    pub layout: &'a dyn AnnouncementLayout,
}

/// The source timer callback keeps the original HUD owner and captured text.
#[derive(Clone)]
pub struct HudToastTask {
    pub owner: Announcements,
    pub text: String,
    pub icon: char,
}
impl HudToastTask {
    pub fn new(owner: Announcements, text: String) -> Self {
        Self::with_icon(owner, icon_code("info").unwrap(), text)
    }
    pub fn with_icon(owner: Announcements, icon: char, text: String) -> Self {
        Self { owner, text, icon }
    }
    /// Invoke after Sounds.uiNotify.play at the original callback's execution point.
    pub fn show(&self, source: AnnouncementText<'_>) {
        self.owner.show_notification_with_icon_now(self.icon, self.text.clone(), source);
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ToastSchedule {
    Immediate,
    Delayed { delay_ticks: f32 },
}

impl Default for Announcements {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(AnnouncementState {
            show_sector_land_info: true,
            entries: Vec::new(),
            last_announcement: None,
            last_toast: 0,
            scale: 1.0,
            core_info: None,
        })))
    }
}
impl Announcements {
    pub fn set_scale(&self, scale: f32) { self.0.borrow_mut().scale = scale; }
    /// Called when the real HudFragment coreinfo table is installed in the scene.
    pub fn set_core_info(&self, core_info: Rc<dyn CoreInfoView>) {
        self.0.borrow_mut().core_info = Some(core_info);
    }
    pub fn set_last_damaged_core(&self, core: crate::world::building_ref::BuildingRef) {
        let actor = self.0.borrow().core_info.as_ref().unwrap().clone();
        actor.set_last_damaged_core(core);
    }
    pub fn show_sector_land_info(&self) -> bool { self.0.borrow().show_sector_land_info }
    pub fn set_show_sector_land_info(&self, value: bool) {
        self.0.borrow_mut().show_sector_land_info = value;
    }
    pub fn has_announcement(&self) -> bool {
        self.0.borrow().last_announcement.as_ref().is_some_and(|actor| actor.get())
    }
    pub fn has_toast(&self) -> bool {
        Time::millis().wrapping_sub(self.0.borrow().last_toast) < 3500
    }
    /// HudFragment.scheduleToast's wall-clock reservation, not a simulation timer.
    pub fn schedule_notification(&self) -> ToastSchedule {
        let since = Time::millis().wrapping_sub(self.0.borrow().last_toast);
        let mut state = self.0.borrow_mut();
        if since > 3500 {
            state.last_toast = Time::millis();
            ToastSchedule::Immediate
        } else {
            ToastSchedule::Delayed { delay_ticks: (3500_i64.wrapping_sub(since)) as f32 / 1000.0 * 60.0 }
        }
    }
    /// Hud.scheduleToast advances its reservation only after Timer.schedule returns.
    pub fn notification_scheduled(&self) {
        let mut state = self.0.borrow_mut();
        state.last_toast = state.last_toast.wrapping_add(3500);
    }
    pub fn announce(&self, text: String, duration: f32, source: AnnouncementText<'_>) {
        let scale = self.0.borrow().scale;
        let size = label_size(&text, FontKind::Outline, scale, source.layout);
        let mut fade = Fade::new(duration);
        // Table.act(0.1f) precedes Core.scene.add; the following remove action
        // does not run in the same SequenceAction invocation as its fade.
        let remove = fade.act(0.1);
        let parent = Rc::new(Cell::new(true));
        let mut state = self.0.borrow_mut();
        state.last_announcement = Some(parent.clone());
        state.entries.push(Announcement {
            parent, visible: true, text, scale,
            size: [size[0] + 16.0 * scale, size[1] + 16.0 * scale],
            kind: AnnouncementKind::Center { fade, remove },
        });
    }
    pub fn show_info_toast(&self, text: String, duration: f32, in_menu: bool, source: AnnouncementText<'_>) {
        let (scale, core_info) = {
            let state = self.0.borrow();
            (state.scale, state.core_info.as_ref().unwrap().clone())
        };
        let margin_top = if core_info.visible() && !in_menu { core_info.preferred_height() / 2.0 } else { 0.0 };
        let size = label_size(&text, FontKind::Outline, scale, source.layout);
        let parent = Rc::new(Cell::new(true));
        let mut state = self.0.borrow_mut();
        state.last_announcement = Some(parent.clone());
        state.entries.push(Announcement {
            parent, visible: true, text, scale,
            size: [size[0] + 8.0 * scale, size[1] + 8.0 * scale],
            kind: AnnouncementKind::InfoToast { phase: InfoToastPhase::Delay(0.0), duration, margin_top },
        });
    }
    pub fn show_notification_now(&self, text: String, source: AnnouncementText<'_>) {
        self.show_notification_with_icon_now(icon_code("info").unwrap(), text, source);
    }
    pub fn show_notification_with_icon_now(&self, icon: char, text: String, source: AnnouncementText<'_>) {
        let scale = self.0.borrow().scale;
        let icon_size = source.layout.glyph_min_size(icon, FontKind::Icon);
        let height = source.layout.wrapped_height(&text, FontKind::Default, scale, 280.0 * scale);
        self.0.borrow_mut().entries.push(Announcement {
            parent: Rc::new(Cell::new(true)), visible: true, text, scale,
            size: [310.0 * scale + icon_size, 24.0 * scale + height.max(icon_size + 6.0 * scale)],
            kind: AnnouncementKind::Notification { phase: NotificationPhase::In(Fade::new(1.0)), icon, icon_size, table_attached: true },
        });
    }
    pub fn sector_landed(&self, sector_name: String, resource_names: Vec<String>, source: AnnouncementText<'_>) {
        let resources = if resource_names.is_empty() { String::new() } else {
            format!("[lightgray]{}[white] {}", source.bundle.resolve("@sectors.resources"),
                resource_names.iter().map(|name| source.icons.unicode_str(name)).collect::<Vec<_>>().join(" "))
        };
        self.announce(format!("[accent]{sector_name}\n{resources}"), 5.0, source);
    }
    pub fn update(&self, delta_seconds: f32, in_menu: bool, hud_shown: bool, hud_effective: bool) {
        let mut state = self.0.borrow_mut();
        for entry in &mut state.entries {
            match &mut entry.kind {
                AnnouncementKind::Center { fade, remove } => {
                    if *remove { entry.parent.set(false); } else { *remove = fade.act(delta_seconds); }
                    if in_menu || !hud_shown { entry.parent.set(false); }
                }
                AnnouncementKind::InfoToast { phase, duration, .. } => {
                    // Group.act evaluates visibility before invoking actor.act.
                    // A hidden top toast retains its parent and pauses its actions.
                    if in_menu { entry.parent.set(false); }
                    entry.visible = hud_shown;
                    if !entry.visible { continue; }
                    match phase {
                        InfoToastPhase::Delay(time) => {
                            if *time < *duration * 0.9 { *time += delta_seconds; }
                            if !(*time < *duration * 0.9) { *phase = InfoToastPhase::Fade(Fade::new(*duration * 0.1)); }
                        }
                        InfoToastPhase::Fade(fade) => { if fade.act(delta_seconds) { *phase = InfoToastPhase::Remove; } }
                        InfoToastPhase::Remove => entry.parent.set(false),
                    }
                }
                AnnouncementKind::Notification { phase, table_attached, .. } => {
                    match phase {
                        NotificationPhase::In(fade) => { if fade.act(delta_seconds) { *phase = NotificationPhase::Hold(0.0); } }
                        NotificationPhase::Hold(time) => {
                            if *time < 2.5 { *time += delta_seconds; }
                            if !(*time < 2.5) { *phase = NotificationPhase::InstallOut; }
                        }
                        NotificationPhase::InstallOut => {
                            // Actions.run appends the new sequence to the same
                            // container; Element.act visits it in this act call.
                            let mut fade = Fade::new(1.0);
                            *phase = if fade.act(delta_seconds) { NotificationPhase::Remove } else { NotificationPhase::Out(fade) };
                        }
                        NotificationPhase::Out(fade) => { if fade.act(delta_seconds) { *phase = NotificationPhase::Remove; } }
                        NotificationPhase::Remove => entry.parent.set(false),
                    }
                    if in_menu || !hud_effective { *table_attached = false; }
                }
            }
        }
        state.entries.retain(|entry| entry.parent.get());
        // Each center announcement calls toFront from its original update.
        state.entries.sort_by_key(|entry| matches!(entry.kind, AnnouncementKind::Center { .. }));
    }
    pub fn draw(&self, list: &mut DrawList, viewport: [f32; 2]) {
        let state = self.0.borrow();
        let mut overlay = DrawList::default();
        overlay.z = Layer::MAX + 1.0;
        for entry in &state.entries {
            if !entry.visible { continue; }
            let [width, height] = entry.size;
            match &entry.kind {
                AnnouncementKind::Center { fade, .. } => {
                    let alpha = 1.0 - (fade.progress as f64).powi(4) as f32;
                    draw_label_panel(&mut overlay, entry, [viewport[0] / 2.0, viewport[1] / 2.0], alpha);
                }
                AnnouncementKind::InfoToast { phase, margin_top, .. } => {
                    let alpha = match phase { InfoToastPhase::Delay(_) => 1.0, InfoToastPhase::Fade(progress) => 1.0 - fade(progress.progress), InfoToastPhase::Remove => 0.0 };
                    draw_label_panel(&mut overlay, entry, [viewport[0] / 2.0, viewport[1] - margin_top - 10.0 * entry.scale - height / 2.0], alpha);
                }
                AnnouncementKind::Notification { phase, icon, icon_size, table_attached } => {
                    if !table_attached { continue; }
                    let translation = match phase {
                        NotificationPhase::In(progress) => height * (1.0 - fade(progress.progress)),
                        NotificationPhase::Hold(_) | NotificationPhase::InstallOut => 0.0,
                        NotificationPhase::Out(progress) => height * fade(progress.progress),
                        NotificationPhase::Remove => height,
                    };
                    let left = (viewport[0] - width) / 2.0;
                    let bottom = viewport[1] - height + translation;
                    overlay.color = Color::WHITE;
                    overlay.nine_patch("button", [left, bottom, width, height], entry.scale);
                    overlay.glyph_drawable(*icon, FontKind::Icon,
                        [left + 15.0 * entry.scale, bottom + (height - icon_size) / 2.0, *icon_size, *icon_size]);
                    overlay.text_wrapped(entry.text.clone(),
                        [left + 18.0 * entry.scale + icon_size + 140.0 * entry.scale, bottom + height / 2.0],
                        280.0 * entry.scale, entry.scale, align::CENTER, FontKind::Default);
                }
            }
        }
        list.commands.append(&mut overlay.commands);
    }
}
fn label_size(text: &str, font: FontKind, scale: f32, metrics: &dyn AnnouncementLayout) -> [f32; 2] {
    [text.split('\n').map(|line| metrics.width(line, font, scale)).fold(0.0, f32::max),
        metrics.wrapped_height(text, font, scale, f32::MAX)]
}
fn draw_label_panel(list: &mut DrawList, entry: &Announcement, center: [f32; 2], alpha: f32) {
    list.color = Color::new(0.0, 0.0, 0.0, 0.3 * alpha);
    list.rect(center[0] - entry.size[0] / 2.0, center[1] - entry.size[1] / 2.0, entry.size[0], entry.size[1]);
    list.color = Color::new(1.0, 1.0, 1.0, alpha);
    list.text(entry.text.clone(), center, entry.scale, 0.0, align::CENTER, FontKind::Outline);
}
