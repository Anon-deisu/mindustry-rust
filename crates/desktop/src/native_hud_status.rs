// Source: core/src/mindustry/ui/fragments/HudFragment.java (build event listeners and cont.update)
//! Live HUD notifications and the original wave/menu key bindings.
use mindustry::{
    arc::events::EventListener,
    core::simulation_events::{SimulationEventContext, SimulationEvents},
    entities::application_tasks::ApplicationTask,
    game::event_type::{SectorCaptureEvent, SectorInvasionEvent, SectorLoseEvent, WaveEvent},
    input::{Binding, BindingValue},
    type_::SectorRef,
    ui::{announcements::{HudToastTask, ToastSchedule}, fonts::icon_code},
};
use std::{cell::RefCell, io, rc::Rc};

#[derive(Default)]
pub(super) struct NativeHudStatus {
    notices: Rc<RefCell<Vec<HudNotice>>>,
}

enum HudNotice {
    Guardian { unit_name: String, waves: i32 },
    Sector { key: &'static str, name: String, warning: bool },
    CurrentSectorCaptured,
}

fn sector_name(context: &SimulationEventContext<'_>, reference: SectorRef) -> String {
    let planet = &context.planets[reference.key().planet as usize];
    let sector_borrow = reference.borrow();
    let sector = &*sector_borrow;
    sector.name(planet, sector.preset.map(|preset| &context.presets[preset as usize]))
}

impl super::Application {
    /// Register with the same event bus used by local waves, network waves and
    /// campaign sector events. The first guardian, not the first warning interval,
    /// terminates the original nested scan.
    pub(super) fn initialize_native_hud_status(&self) {
        let notices = self.native_hud_status.notices.clone();
        self.simulation_events.on(&EventListener::<SimulationEvents, WaveEvent>::new(
            move |_, context, _| {
                let wave = context.state.wave;
                let win_wave = if context.state.rules.borrow().win_wave > 0 {
                    context.state.rules.borrow().win_wave
                } else {
                    i32::MAX
                };
                for index in wave.wrapping_sub(1)..=wave.wrapping_add(10).min(win_wave.wrapping_sub(2)) {
                    for group in &context.state.rules.borrow().spawns {
                        let boss = group.borrow().effect.as_ref() == Some(&context.units.boss_status);
                        if boss && group.get_spawned(index) > 0 {
                            let waves = index.wrapping_add(2).wrapping_sub(wave);
                            if matches!(waves, 1 | 2 | 5 | 10) && !context.state.is_menu() {
                                let reference = group.unit_type_ref().unwrap();
                                notices.borrow_mut().push(HudNotice::Guardian {
                                    unit_name: context.units.world.resolve_unit_type(&reference).name.clone(),
                                    waves,
                                });
                            }
                            return Ok(());
                        }
                    }
                }
                Ok(())
            },
        ));
        let notices = self.native_hud_status.notices.clone();
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorCaptureEvent>::new(
            move |_, context, event| {
                let sector_reference = event.sector();
                let sector = sector_reference.borrow();
                if sector.is_being_played(context.state, context.net.client()) {
                    notices.borrow_mut().push(HudNotice::CurrentSectorCaptured);
                } else if !context.state.is_menu() {
                    notices.borrow_mut().push(HudNotice::Sector {
                        key: "sector.capture", name: sector_name(context, event.sector()), warning: false,
                    });
                }
                Ok(())
            },
        ));
        let notices = self.native_hud_status.notices.clone();
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorLoseEvent>::new(
            move |_, context, event| {
                if !context.state.is_menu() {
                    notices.borrow_mut().push(HudNotice::Sector {
                        key: "sector.lost", name: sector_name(context, event.sector()), warning: true,
                    });
                }
                Ok(())
            },
        ));
        let notices = self.native_hud_status.notices.clone();
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorInvasionEvent>::new(
            move |_, context, event| {
                if !context.state.is_menu() {
                    notices.borrow_mut().push(HudNotice::Sector {
                        key: "sector.attacked", name: sector_name(context, event.sector()), warning: true,
                    });
                }
                Ok(())
            },
        ));
    }

    /// The frame owner calls this after simulation and before UI.act/draw. Only
    /// presentation payloads cross that borrow boundary: event predicates and
    /// SpawnGroup.getSpawned have already run on the original event state.
    pub(super) fn update_native_hud_notifications(&mut self) -> io::Result<()> {
        let notices = std::mem::take(&mut *self.native_hud_status.notices.borrow_mut());
        if notices.is_empty() { return Ok(()); }
        self.with_simulation(move |logic, services| {
            for notice in notices {
                let source = services.announcement_text.unwrap();
                let owner = services.announcements.as_ref().unwrap().clone();
                let (icon, text) = match notice {
                    HudNotice::CurrentSectorCaptured => {
                        owner.announce(source.bundle.resolve("@sector.capture.current").to_owned(), 5.0, source);
                        continue;
                    }
                    HudNotice::Guardian { unit_name, waves } => {
                        let message = source.bundle.format(
                            if waves == 1 { "wave.guardianwarn.one" } else { "wave.guardianwarn" },
                            &[&waves.to_string()],
                        );
                        (icon_code("warning").unwrap(), format!("{} {message}", source.icons.unicode_str(&unit_name)))
                    }
                    HudNotice::Sector { key, name, warning } => (
                        icon_code(if warning { "warning" } else { "ok" }).unwrap(),
                        source.bundle.format(key, &[&name]),
                    ),
                };
                let schedule = owner.schedule_notification();
                let task = HudToastTask::with_icon(owner.clone(), icon, text);
                match schedule {
                    ToastSchedule::Immediate => {
                        mindustry::logic::message_runtime::run_hud_toast(task, &mut logic.world.rng, services);
                    }
                    ToastSchedule::Delayed { delay_ticks } => {
                        let timer = logic.world.wall_timers.instance()?;
                        let task = logic.world.wall_timers.task(ApplicationTask::HudToast(task));
                        timer.schedule_task(task, delay_ticks / 60.0, 0.0, 0).map_err(io::Error::other)?;
                        owner.notification_scheduled();
                    }
                }
            }
            Ok(())
        })
    }

    /// Like HudFragment's visible-independent cont.update, these bindings still
    /// work while the HUD is hidden. Console/text fields and dialogs are supplied
    /// by the scene owner; the highest-Z performance window remains a dialog gate.
    pub(super) fn update_native_hud_bindings(
        &mut self,
        scene_has_field: bool,
        scene_has_dialog: bool,
    ) -> io::Result<()> {
        let campaign_closed = std::mem::take(&mut self.native_campaign.binding_closed_this_frame);
        if !self.logic.state.is_game() { return Ok(()); }
        // DesktopInput.update checks the scene and campaign before either tap.
        if !scene_has_dialog && !scene_has_field && self.logic.state.is_campaign()
            && !campaign_closed
        {
            if self.input.tap(&self.bindings, Binding::PlanetMap) {
                self.show_campaign()?;
            }
            if self.input.tap(&self.bindings, Binding::Research) {
                self.show_campaign_research();
            }
        }
        if self.input.tap(&self.bindings, Binding::ToggleMenus)
            && !self.ui.chat.shown && !scene_has_dialog && !scene_has_field
        {
            if self.ui.settings.settings.get_bool_once("ui-hidden") {
                let BindingValue::Key(key) = self.bindings.get(Binding::ToggleMenus) else { unreachable!() };
                let text = self.ui.bundle.format("showui", &[key.display_name(), "11"]);
                self.with_simulation(move |_, services| {
                    services.announcements.as_ref().unwrap()
                        .announce(text, 3.0, services.announcement_text.unwrap());
                    Ok(())
                })?;
            }
            self.ui.hud.toggle_menus();
        }
        if self.input.tap(&self.bindings, Binding::SkipWave)
            && self.ui.hud.can_skip_wave(&self.logic) && !scene_has_dialog && !scene_has_field
        {
            if self.logic.network_client && self.ui.hud.player_admin {
                self.submit_admin_request(
                    self.local_player_id, mindustry::net::packets::AdminAction::Wave, None,
                )?;
            } else {
                self.with_simulation(|logic, services| logic.skip_wave(services))?;
            }
        }
        Ok(())
    }
}
