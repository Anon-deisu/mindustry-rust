// Source: core/src/mindustry/logic/LExecutor.java (FlushMessageI / LocalePrintI)
// Source: core/src/mindustry/game/MapObjectives.java (ObjectiveMarker.fetchText)
// Source: core/src/mindustry/ui/fragments/HudFragment.java (showToast)
use crate::{
    arc::{math::Rand, settings::Settings},
    core::{World, runtime_context::RuntimeServices},
    entities::application_tasks::ApplicationTask,
    game::GameState,
    logic::{MessageType, VarRef},
    type_::MapLocales,
    ui::{Bundle, announcements::{HudToastTask, ToastSchedule}, fonts::ContentIconSource},
};
use std::io;

/// Borrowed Core bundle / icon resources. They exist in a headless application
/// too; this view does not manufacture UI layout or a second content bundle.
#[derive(Clone, Copy)]
pub struct LogicText<'a> {
    pub bundle: &'a Bundle,
    pub icons: &'a dyn ContentIconSource,
    pub system_language: &'a str,
    pub mobile: bool,
}
impl LogicText<'_> {
    fn current_locale<'a>(&'a self, settings: &'a Settings) -> &'a str {
        MapLocales::current_locale(settings.get_string("locale").unwrap(), self.system_language)
    }
    fn property(&self, locales: &MapLocales, locale: &str, name: &str) -> String {
        if let Some(text) = locales.0.get(locale).and_then(|map| map.get(name)) {
            return text.clone();
        }
        if let Some(text) = locales.0.get("en").and_then(|map| map.get(name)) {
            return text.clone();
        }
        // The original MapLocales consults Core.bundle only after both map layers.
        self.bundle.get(name).map(str::to_owned).unwrap_or_else(|| format!("???{name}???"))
    }
    pub fn localized(&self, locales: &MapLocales, settings: &Settings, name: &[u16]) -> Vec<u16> {
        let name = String::from_utf16_lossy(name);
        let locale = self.current_locale(settings);
        let name = if self.mobile && locales.contains_property(locale, &format!("{name}.mobile")) {
            format!("{name}.mobile")
        } else {
            name
        };
        self.property(locales, locale, &name).encode_utf16().collect()
    }
    pub fn message(&self, text_buffer: &[u16]) -> String {
        let text = crate::ui::format::format_icons(&String::from_utf16_lossy(text_buffer), self.icons);
        if let Some(key) = text.strip_prefix('@') {
            if let Some(value) = self.bundle.get(key) {
                return value.to_owned();
            }
        }
        text
    }
    pub fn marker(&self, locales: &MapLocales, settings: &Settings, text: &str) -> String {
        let value = if let Some(key) = text.strip_prefix('@') {
            let locale = self.current_locale(settings);
            if self.mobile && locales.contains_property(locale, &format!("{key}.mobile")) {
                self.property(locales, locale, &format!("{key}.mobile"))
            } else if locales.contains_property(locale, key) {
                self.property(locales, locale, key)
            } else {
                let base = self.bundle.get(key).map(str::to_owned)
                    .unwrap_or_else(|| format!("???{key}???"));
                if self.mobile {
                    self.bundle.get(&format!("{key}.mobile")).map(str::to_owned).unwrap_or(base)
                } else { base }
            }
        } else { text.to_owned() };
        crate::ui::format::format_icons(&value, self.icons)
    }
}

pub fn run_hud_toast(task: HudToastTask, random: &mut Rand, services: &mut RuntimeServices<'_>) {
    // The source callback is not re-gated on menu state after Timer dispatch.
    services.sound_global(random, "uiNotify", 1.0, 1.0, 0.0);
    task.show(services.announcement_text.unwrap());
}

/// HudFragment.showToast shares one reservation queue for logic and remote warnings.
pub(crate) fn schedule_hud_toast(
    toast: HudToastTask, world: &mut World, services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    match toast.owner.schedule_notification() {
        ToastSchedule::Immediate => run_hud_toast(toast, &mut world.rng, services),
        ToastSchedule::Delayed { delay_ticks } => {
            let owner = toast.owner.clone();
            let timer = world.wall_timers.instance()?;
            let task = world.wall_timers.task(ApplicationTask::HudToast(toast));
            timer.schedule_task(task, delay_ticks / 60.0, 0.0, 0)
                .map_err(io::Error::other)?;
            owner.notification_scheduled();
        }
    }
    Ok(())
}

pub fn flush_message(
    world: &mut World,
    state: &mut GameState,
    services: &mut RuntimeServices<'_>,
    kind: MessageType,
    duration: &VarRef,
    text_buffer: &mut Vec<u16>,
) -> io::Result<bool> {
    if services.headless && kind != MessageType::Mission {
        text_buffer.clear();
        return Ok(true);
    }
    if kind != MessageType::Mission {
        let ui = services.announcements.as_ref().unwrap();
        let busy = match kind {
            MessageType::Notify => ui.has_toast(),
            MessageType::Announce | MessageType::Toast => ui.has_announcement(),
            MessageType::Mission => false,
        };
        if busy { return Ok(false); }
    }
    let text = services.logic_text.message(text_buffer);
    match kind {
        MessageType::Notify => {
            // HudFragment.showToast checks the menu before scheduling or playing.
            if !state.is_menu() {
                let owner = services.announcements.as_ref().unwrap().clone();
                schedule_hud_toast(HudToastTask::new(owner, text), world, services)?;
            }
        }
        MessageType::Announce => {
            let duration = duration.borrow().numf();
            services.announcements.as_ref().unwrap()
                .announce(text, duration, services.announcement_text.unwrap());
        }
        MessageType::Toast => {
            let duration = duration.borrow().numf();
            services.announcements.as_ref().unwrap()
                .show_info_toast(text, duration, state.is_menu(), services.announcement_text.unwrap());
        }
        MessageType::Mission => state.rules.borrow_mut().mission = Some(text),
    }
    text_buffer.clear();
    Ok(true)
}
