// Source: core/src/mindustry/ui/fragments/HudFragment.java (scheduleToast, showToast, showUnlock)
// Source: core/src/mindustry/core/Control.java (UnlockEvent)
use super::Announcements;
use crate::{
    ContentId,
    arc::{
        events::EventListener,
        math::Interp,
        util::{TaskQueue, Time},
    },
    content::{ContentRegistry, StatusEffects},
    core::simulation_events::{SimulationEventBus, SimulationEventContext, SimulationEvents},
    ctype::{ContentType, ContentValue, UnlockableContent},
    entities::application_tasks::ApplicationTask,
    game::{
        Objective,
        event_type::{
            SectorCaptureEvent, SectorInvasionEvent, SectorLoseEvent, UnlockEvent, WaveEvent,
        },
    },
    graphics::{
        Layer,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        dialogs::research_dialog::CampaignView,
        element::{TextMetrics, WHITE},
        fonts::{ContentIcons, icon_code},
        fragments::hud_fragment::label_text,
        icon_draw,
    },
};
use std::{cell::Cell, rc::Rc};

const SPACING_MS: i64 = 3500;
const SLIDE_OUT: f32 = 3.5;

enum Toast {
    Message(char, String),
    Unlocked(Vec<UnlockIcon>),
    Available(ContentValue),
}

enum UnlockIcon {
    Content(ContentValue),
    More,
}

struct VisibleToast {
    elapsed: f32,
    toast: Toast,
}

// The event context borrows the live world but not its campaign tree. Resolve
// SectorComplete against that tree in the scene, preserving subsequent requests.
enum Pending {
    CheckResearch(ContentId),
    Guardian {
        name: String,
        waves: i32,
    },
    Sector {
        icon: &'static str,
        key: &'static str,
        name: String,
    },
    Show(Toast),
}

#[derive(Default)]
pub(super) struct HudToasts {
    last_toast: i64,
    visible: Vec<VisibleToast>,
    pending: Vec<Pending>,
    sounds: usize,
}

impl HudToasts {
    fn reserve(&mut self, now: i64) -> Option<f32> {
        let since = now.wrapping_sub(self.last_toast);
        if since > SPACING_MS {
            self.last_toast = now;
            None
        } else {
            self.last_toast = self.last_toast.wrapping_add(SPACING_MS);
            Some(SPACING_MS.wrapping_sub(since) as f32 / 1000.0 * 60.0)
        }
    }

    fn show(&mut self, toast: Toast) {
        if !matches!(toast, Toast::Unlocked(_)) {
            self.sounds += 1;
        }
        self.visible.push(VisibleToast {
            elapsed: 0.0,
            toast,
        });
    }

    pub(super) fn update(&mut self, delta: f32) {
        self.visible.retain_mut(|entry| {
            entry.elapsed += delta;
            entry.elapsed < SLIDE_OUT + 1.0
        });
    }
}

impl Announcements {
    pub fn register_hud_events(&self, events: &SimulationEventBus) {
        let owner = self.clone();
        events.on(&EventListener::<SimulationEvents, WaveEvent>::new(
            move |_, context, _| {
                let state = &mut *context.state;
                if state.is_menu() {
                    return Ok(());
                }
                let wave = state.wave;
                let win_wave = if state.rules.win_wave > 0 {
                    state.rules.win_wave
                } else {
                    i32::MAX
                };
                for index in (wave - 1)..=(wave + 10).min(win_wave - 2) {
                    for group in &mut state.rules.spawns {
                        if group.effect == Some(StatusEffects::BOSS) && group.get_spawned(index) > 0
                        {
                            let waves = index + 2 - wave;
                            if matches!(waves, 1 | 2 | 5 | 10) {
                                let name =
                                    context.units.world.unit_type(group.unit_type).name.clone();
                                owner
                                    .0
                                    .borrow_mut()
                                    .hud_toasts
                                    .pending
                                    .push(Pending::Guardian { name, waves });
                            }
                            // Only the nearest guardian can trigger a warning this wave.
                            return Ok(());
                        }
                    }
                }
                Ok(())
            },
        ));
        let owner = self.clone();
        events.on(&EventListener::<SimulationEvents, SectorCaptureEvent>::new(
            move |_, context, event| {
                let key = event.sector;
                let sector = &context.planets[key.planet as usize].sectors[key.id as usize];
                if sector.is_being_played(context.state, context.net.client()) {
                    owner.announce("@sector.capture.current".into(), 5.0);
                } else {
                    owner.sector_toast(context, key, "ok", "sector.capture");
                }
                Ok(())
            },
        ));
        let owner = self.clone();
        events.on(&EventListener::<SimulationEvents, SectorLoseEvent>::new(
            move |_, context, event| {
                owner.sector_toast(context, event.sector, "warning", "sector.lost");
                Ok(())
            },
        ));
        let owner = self.clone();
        events.on(
            &EventListener::<SimulationEvents, SectorInvasionEvent>::new(
                move |_, context, event| {
                    owner.sector_toast(context, event.sector, "warning", "sector.attacked");
                    Ok(())
                },
            ),
        );
    }

    fn sector_toast(
        &self,
        context: &SimulationEventContext<'_>,
        sector: crate::type_::SectorId,
        icon: &'static str,
        key: &'static str,
    ) {
        if context.state.is_menu() {
            return;
        }
        let planet = &context.planets[sector.planet as usize];
        let sector = &planet.sectors[sector.id as usize];
        let name = sector.name(
            planet,
            sector.preset.map(|id| &context.presets[id as usize]),
        );
        self.0
            .borrow_mut()
            .hud_toasts
            .pending
            .push(Pending::Sector { icon, key, name });
    }

    pub fn has_toast(&self) -> bool {
        Time::time_since_millis(self.0.borrow().hud_toasts.last_toast) < SPACING_MS
    }

    fn schedule_toast(&self, tasks: &TaskQueue<ApplicationTask>, toast: Toast) {
        let state = &mut self.0.borrow_mut().hud_toasts;
        if !state.pending.is_empty() {
            state.pending.push(Pending::Show(toast));
            return;
        }
        if let Some(delay) = state.reserve(Time::millis()) {
            let owner = self.clone();
            let toast = Cell::new(Some(toast));
            Time::run_task(
                tasks,
                delay,
                ApplicationTask::Runnable(Rc::new(move || {
                    owner.0.borrow_mut().hud_toasts.show(toast.take().unwrap());
                })),
            );
        } else {
            state.show(toast);
        }
    }

    pub fn show_toast(&self, tasks: &TaskQueue<ApplicationTask>, icon: char, text: String) {
        self.schedule_toast(tasks, Toast::Message(icon, text));
    }

    fn show_unlock(&self, tasks: &TaskQueue<ApplicationTask>, content: &ContentValue) {
        {
            let state = &mut self.0.borrow_mut().hud_toasts;
            // Unlock audio is immediate, even when appending to an existing grid.
            state.sounds += 1;
            for entry in state.visible.iter_mut().rev() {
                if let Toast::Unlocked(icons) = &mut entry.toast {
                    match icons.len() {
                        0..=7 => icons.push(UnlockIcon::Content(content.clone())),
                        8 => icons.push(UnlockIcon::More),
                        _ => {}
                    }
                    return;
                }
            }
        }
        self.schedule_toast(
            tasks,
            Toast::Unlocked(vec![UnlockIcon::Content(content.clone())]),
        );
    }

    pub fn unlock_listener(&self) -> EventListener<SimulationEvents, UnlockEvent> {
        let owner = self.clone();
        EventListener::<SimulationEvents, UnlockEvent>::new(move |_, context, event| {
            let key = event.content.key();
            if context.state.is_game() && key.content_type != ContentType::Status {
                owner.show_unlock(&context.world.app_tasks, &event.content);
                if key.content_type == ContentType::Sector {
                    owner
                        .0
                        .borrow_mut()
                        .hud_toasts
                        .pending
                        .push(Pending::CheckResearch(key.id));
                }
            }
            Ok(())
        })
    }

    pub fn draw_hud_toasts(&self, list: &mut DrawList, view: &HudToastView<'_>) {
        let pending = std::mem::take(&mut self.0.borrow_mut().hud_toasts.pending);
        let tasks = &view.campaign.logic.world.app_tasks;
        let in_menu = view.campaign.logic.state.is_menu();
        for request in pending {
            match request {
                Pending::Show(toast) => self.schedule_toast(tasks, toast),
                Pending::Guardian { name, waves } => {
                    let key = if waves == 1 {
                        "wave.guardianwarn.one"
                    } else {
                        "wave.guardianwarn"
                    };
                    let warning = view.campaign.bundle.format(key, &[&waves.to_string()]);
                    let icon = view.icons.unicode_str(&name);
                    self.show_toast(
                        tasks,
                        icon_code("warning").unwrap(),
                        format!("{icon} {warning}"),
                    );
                }
                Pending::Sector { icon, key, name } => {
                    self.show_toast(
                        tasks,
                        icon_code(icon).unwrap(),
                        view.campaign.bundle.format(key, &[&name]),
                    );
                }
                Pending::CheckResearch(preset) if !in_menu => {
                    for &id in &view.campaign.tree.all {
                        let node = view.campaign.tree.get(id);
                        if node
                            .objectives
                            .contains(&Objective::SectorComplete { preset })
                            && !view.is_unlocked(&node.content)
                            && node.objectives.iter().all(|o| o.complete(&view.campaign))
                        {
                            self.schedule_toast(tasks, Toast::Available(node.content.clone()));
                        }
                    }
                }
                Pending::CheckResearch(_) => {}
            }
        }
        let state = &mut self.0.borrow_mut().hud_toasts;
        state.visible.retain(|entry| {
            !in_menu && (view.hud_shown || matches!(entry.toast, Toast::Unlocked(_)))
        });
        for entry in &state.visible {
            view.draw(list, entry);
        }
    }

    pub fn take_toast_sounds(&self) -> usize {
        std::mem::take(&mut self.0.borrow_mut().hud_toasts.sounds)
    }
}

pub struct HudToastView<'a> {
    pub campaign: CampaignView<'a>,
    pub registry: &'a ContentRegistry,
    pub icons: &'a ContentIcons,
    pub metrics: &'a dyn TextMetrics,
    pub glyph_size: &'a dyn Fn(char) -> f32,
    pub viewport: [f32; 2],
    pub scale: f32,
    pub hud_shown: bool,
}

impl HudToastView<'_> {
    fn with_content<R>(
        &self,
        value: &ContentValue,
        run: impl FnOnce(&UnlockableContent) -> R,
    ) -> R {
        let key = value.key();
        if key.content_type == ContentType::Team {
            run(&self.registry.team_entry(key.id).unwrap().unlockable)
        } else {
            run(&self.campaign.content(value))
        }
    }

    fn is_unlocked(&self, value: &ContentValue) -> bool {
        let logic = self.campaign.logic;
        self.with_content(value, |content| {
            content.unlocked_rules(logic.network_client, &logic.state.rules.researched)
        })
    }

    fn draw_content(&self, list: &mut DrawList, value: &ContentValue, center: [f32; 2], size: f32) {
        self.with_content(value, |content| {
            if let Some(icon) = &content.ui_icon {
                let fit = (size / icon.width).min(size / icon.height);
                list.sprite(
                    &icon.name,
                    center[0],
                    center[1],
                    icon.width * fit,
                    icon.height * fit,
                    0.0,
                );
            }
        });
    }

    fn draw(&self, list: &mut DrawList, entry: &VisibleToast) {
        let scale = self.scale;
        let margin = 12.0 * scale;
        let font = FontKind::Default;
        let bundle = self.campaign.bundle;
        let (text, icon_width, icon_height, gap, wrap) = match &entry.toast {
            Toast::Message(icon, text) => {
                let side = (self.glyph_size)(*icon) + 6.0 * scale;
                (label_text(bundle, text), side, side, 0.0, true)
            }
            Toast::Available(_) => {
                let side = 46.0 * scale;
                (bundle.resolve("@available"), side, side, 0.0, true)
            }
            Toast::Unlocked(icons) => {
                let cols = icons.len().min(3);
                let cell = (48.0 / cols as f32 + 4.0) * scale;
                (
                    bundle.resolve("@unlocked"),
                    cell * cols as f32,
                    cell * icons.len().div_ceil(cols) as f32,
                    8.0 * scale,
                    false,
                )
            }
        };
        let text_width = if wrap {
            280.0 * scale
        } else {
            self.metrics.width(text, font, scale)
        };
        let text_height = self.metrics.wrapped_height(text, font, scale, text_width);
        let width = margin * 2.0 + icon_width + gap + text_width;
        let height = margin * 2.0 + icon_height.max(text_height);
        // The incoming move captures the first pack's height. The outgoing
        // move is created after the delay and sees the current unlock grid.
        let offset = if entry.elapsed < 1.0 {
            let initial_height = if wrap {
                height
            } else {
                margin * 2.0 + (52.0 * scale).max(text_height)
            };
            initial_height * (1.0 - Interp::FADE.apply(entry.elapsed))
        } else if entry.elapsed < SLIDE_OUT {
            0.0
        } else {
            height * Interp::FADE.apply(entry.elapsed - SLIDE_OUT)
        };
        let x = (self.viewport[0] - width) * 0.5;
        let y = self.viewport[1] - height + offset;
        let center = [x + margin + icon_width * 0.5, y + height * 0.5];
        let label = [x + width - margin - text_width * 0.5, center[1]];
        list.z = Layer::MAX + 1.0;
        list.color = WHITE;
        list.nine_patch("button", [x, y, width, height], scale);
        match &entry.toast {
            Toast::Message(icon, _) => icon_draw::centered(list, *icon, center),
            Toast::Available(value) => self.draw_content(list, value, center, 40.0 * scale),
            Toast::Unlocked(icons) => {
                let columns = icons.len().min(3);
                let cell = icon_width / columns as f32;
                for (index, icon) in icons.iter().enumerate() {
                    let at = [
                        x + margin + (index % columns) as f32 * cell + cell * 0.5,
                        center[1] + icon_height * 0.5
                            - (index / columns) as f32 * cell
                            - cell * 0.5,
                    ];
                    match icon {
                        UnlockIcon::Content(value) => {
                            self.draw_content(list, value, at, cell - 4.0 * scale)
                        }
                        UnlockIcon::More => {
                            icon_draw::centered(list, icon_code("add").unwrap(), at)
                        }
                    }
                }
            }
        }
        if wrap {
            list.text_wrapped(text, label, text_width, scale, align::CENTER, font);
        } else {
            list.text(text, label, scale, 0.0, align::CENTER, font);
        }
    }
}
