// Source: core/src/mindustry/ui/fragments/HudFragment.java (build event listeners and cont.update)
//! Live HUD notifications and the original wave/menu key bindings.
use mindustry::{
    arc::events::EventListener,
    core::simulation_events::{SimulationEventContext, SimulationEvents},
    game::event_type::{SectorCaptureEvent, SectorInvasionEvent, SectorLoseEvent, WaveEvent},
    input::{Binding, BindingValue},
    type_::SectorRef,
    ui::{announcements::HudToastTask, fonts::icon_code, unlock_runtime::schedule_hud_toast_event},
};
use std::io;

fn guardian_warning(context: &SimulationEventContext<'_>) -> Option<String> {
    let wave = context.state.wave;
    let rules = context.state.rules.borrow();
    let win_wave = if rules.win_wave > 0 { rules.win_wave } else { i32::MAX };
    for index in wave.wrapping_sub(1)..=wave.wrapping_add(10).min(win_wave.wrapping_sub(2)) {
        for group in &rules.spawns {
            let boss = group.borrow().effect.as_ref() == Some(&context.units.boss_status);
            if boss && group.get_spawned(index) > 0 {
                // The first guardian ends the scan even between warning intervals.
                let waves = index.wrapping_add(2).wrapping_sub(wave);
                if !matches!(waves, 1 | 2 | 5 | 10) || context.state.is_menu() {
                    return None;
                }
                let source = context.actions.announcement_text.unwrap();
                let reference = group.unit_type_ref().unwrap();
                let unit = context.units.world.resolve_unit_type(&reference);
                let message = source.bundle.format(
                    if waves == 1 { "wave.guardianwarn.one" } else { "wave.guardianwarn" },
                    &[&waves.to_string()],
                );
                return Some(format!("{} {message}", source.icons.unicode_str(&unit.name)));
            }
        }
    }
    None
}

fn show_toast(context: &mut SimulationEventContext<'_>, icon: &str, text: String) -> io::Result<()> {
    let owner = context.actions.announcements.as_ref().unwrap().clone();
    let task = HudToastTask::with_icon(owner, icon_code(icon).unwrap(), text);
    schedule_hud_toast_event(context, task)
}

fn sector_toast(
    context: &mut SimulationEventContext<'_>, reference: SectorRef, key: &str, icon: &str,
) -> io::Result<()> {
    if context.state.is_menu() { return Ok(()); }
    let planet = &context.planets[reference.key().planet as usize];
    let sector = reference.borrow();
    let name = sector.name(planet, sector.preset.map(|preset| &context.presets[preset as usize]));
    let text = context.actions.announcement_text.unwrap().bundle.format(key, &[&name]);
    show_toast(context, icon, text)
}

impl super::Application {
    /// Reserve each toast in event order, before later unlocks and logic messages.
    pub(super) fn initialize_native_hud_status(&self) {
        self.simulation_events.on(&EventListener::<SimulationEvents, WaveEvent>::new(
            |_, context, _| {
                if let Some(text) = guardian_warning(context) {
                    show_toast(context, "warning", text)?;
                }
                Ok(())
            },
        ));
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorCaptureEvent>::new(
            |_, context, event| {
                let sector = event.sector();
                let current = sector.borrow().is_being_played(context.state, context.net.client());
                if current {
                    let source = context.actions.announcement_text.unwrap();
                    context.actions.announcements.as_ref().unwrap().announce(
                        source.bundle.resolve("@sector.capture.current").to_owned(), 5.0, source,
                    );
                    Ok(())
                } else {
                    sector_toast(context, sector, "sector.capture", "ok")
                }
            },
        ));
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorLoseEvent>::new(
            |_, context, event| sector_toast(context, event.sector(), "sector.lost", "warning"),
        ));
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorInvasionEvent>::new(
            |_, context, event| sector_toast(context, event.sector(), "sector.attacked", "warning"),
        ));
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
        Ok(())
    }

    // HudFragment.cont.update runs in Scene.act, after Logic updates enemies and the wave timer.
    pub(super) fn update_native_wave_binding(&mut self) -> io::Result<()> {
        if !self.logic.state.is_game() || !self.input.tap(&self.bindings, Binding::SkipWave)
            || !self.ui.hud.can_skip_wave(&self.logic)
        {
            return Ok(());
        }
        let scene_has_dialog = self.ui.has_dialog() || self.performance_overlay_input_captured
            || self.performance_overlay_touch.is_some()
            || self.performance_overlay.captures_pointer(self.input.pointer);
        let scene_has_field = self.native_text_focus() || self.ui.config.has_keyboard_focus()
            || self.input_controller.handler().plan_config.borrow().has_keyboard_focus() || self.ui.chat.shown;
        if scene_has_dialog || scene_has_field {
            return Ok(());
        }
        if self.logic.network_client && self.ui.hud.player_admin {
            self.submit_admin_request(
                self.local_player_id, mindustry::net::packets::AdminAction::Wave, None,
            )?;
        } else {
            self.with_simulation(|logic, services| logic.skip_wave(services))?;
        }
        Ok(())
    }
}
