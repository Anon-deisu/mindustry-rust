// Source: core/src/mindustry/{Vars.java,core/Control.java,input/MobileInput.java}
// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
use super::{Application, Camera, client_window::ApplicationEventLoop};
pub(super) use mindustry::input::mobile_input::MobileDriver as NativeMobileInput;
use mindustry::{
    arc::util::Time,
    core::runtime_context::UnitFrameContext,
    input::{
        DesktopInput, Key, MobileAction, MobileCamera, MobileContext, MobileInput, MobileScene,
        TouchEvent, TouchPhase,
    },
    ui::{Ui, UiInput, dialogs::settings_menu_dialog::SettingsMenuDialog},
};
use std::{error::Error, io};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use winit::event::{Touch, TouchPhase as NativePhase};

// The platform controls the scene even when the player chooses the keyboard
// backend. Control.setInput only changes which handler receives game gestures.
pub(super) fn configure_platform(ui: &mut Ui) -> Option<NativeMobileInput> {
    if !ui.settings.platform.mobile {
        return None;
    }
    ui.menu.platform.mobile = true;
    ui.menu.platform.ios = ui.settings.platform.ios;
    let platform = ui.menu.platform;
    ui.hud.set_mobile_platform(platform);
    ui.chat.mobile = true;
    ui.players.mobile = true;
    ui.paused_dialog.mobile = true;
    ui.join.mobile = true;
    ui.database.mobile = true;
    ui.game_data.mobile = true;
    ui.mods.mobile = true;
    ui.mod_browser.mobile = true;
    ui.mod_browser.ios = ui.settings.platform.ios;
    ui.about.ios = ui.settings.platform.ios;
    ui.difficulty_guide.mobile = true;
    ui.research_dialog.mobile = true;
    ui.planet_dialog.loadouts.mobile = true;
    ui.canvas.mobile = true;
    ui.editor.mobile = true;
    mobile_enabled(&ui.settings).then(NativeMobileInput::default)
}

fn mobile_enabled(settings: &SettingsMenuDialog) -> bool {
    settings.platform.mobile && !settings.settings.get_bool("keyboard")
}

// Winit uses arbitrary IDs. AndroidInput and IosInput already supply stable
// Arc slots and must never pass through this desktop conversion.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Mouse,
    Finger(u64),
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[derive(Default)]
pub(super) struct DesktopTouches {
    slots: [Option<Source>; mindustry::input::mobile_input::MAX_TOUCHES],
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl DesktopTouches {
    fn pointer(&mut self, source: Source, phase: TouchPhase) -> Option<usize> {
        if phase == TouchPhase::Down {
            // Ignore a mouse event synthesized for a native finger, or vice versa.
            if self.slots.iter().flatten().any(|&active| {
                active == source || active == Source::Mouse || source == Source::Mouse
            }) {
                return None;
            }
            let slot = self.slots.iter().position(Option::is_none)?;
            self.slots[slot] = Some(source);
            Some(slot)
        } else {
            let slot = self.slots.iter().position(|&p| p == Some(source))?;
            if matches!(phase, TouchPhase::Up | TouchPhase::Cancel) {
                self.slots[slot] = None;
            }
            Some(slot)
        }
    }
}

impl Application {
    pub(super) fn sync_mobile_touch_focus(&mut self) {
        if let Some(mobile) = &mut self.mobile_input {
            if mobile.take_focus_reset() {
                self.release_touch_focus(Time::nanos() as u64);
            } else if self.logic.state.is_menu() && self.touch_focus.finish_world_gesture() {
                mobile.cancel(
                    &mut self.desktop_input.handler,
                    self.logic.players.player_mut(self.local_player_id),
                );
            }
        }
    }

    pub(super) fn cancel_scene_pointer(&mut self) {
        self.mobile_button = None;
        self.cancel_mobile_buttons();
        self.native_hints.cancel_pointer();
        self.desktop_controls.cancel_pointer();
        self.ui.placement.cancel_pointer();
        self.ui.config.cancel_pointer();
        self.ui.inventory.cancel_pointer();
    }

    fn release_touch_focus(&mut self, now_ns: u64) {
        for event in self.touch_focus.cancel(now_ns) {
            self.dialog_touch(event);
        }
        self.touch_pointer = None;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        {
            self.desktop_touches = DesktopTouches::default();
        }
        if self.input.pressed(Key::MouseLeft) {
            self.input.key_up(Key::MouseLeft);
        }
        self.command_gesture = Default::default();
        self.performance_overlay
            .cancel_pointer(&mut self.ui.settings.settings);
        self.ui.tooltips.cancel_touch_focus();
        self.native_minimap.cancel_touch();
        self.ui.minimap.cancel_pointer();
        self.ui.minimapfrag.cancel_pointer();
        self.cancel_scene_pointer();
    }

    pub(super) fn cancel_mobile_input(&mut self) {
        self.cancel_mobile_gestures(Time::nanos() as u64);
    }

    fn cancel_mobile_gestures(&mut self, now_ns: u64) {
        self.release_touch_focus(now_ns);
        if let Some(mobile) = &mut self.mobile_input {
            mobile.cancel(
                &mut self.desktop_input.handler,
                self.logic.players.player_mut(self.local_player_id),
            );
        }
    }

    pub(super) fn switch_mobile_keyboard(&mut self) {
        let mobile = mobile_enabled(&self.ui.settings);
        if mobile == self.mobile_input.is_some() {
            return;
        }
        self.cancel_mobile_input();
        self.input.release_all();
        // Control.setInput retains only the selected block. Its shared holder
        // also connects the new handler to synchronous simulation callbacks.
        let mut desktop = DesktopInput::new(self.ui.menu.platform.mobile);
        desktop.handler.command_units = self.desktop_input.handler.command_units.clone();
        desktop.handler.command_units.borrow_mut().clear();
        // This fade belongs to OverlayRenderer rather than the input handler.
        desktop.build_fade = self.desktop_input.build_fade;
        self.desktop_input = desktop;
        self.ui.inventory.force_hide();
        self.ui.config.force_hide();
        self.mobile_input = mobile.then(NativeMobileInput::default);
        self.sync_native_mobile_ui();
    }

    pub(super) fn input_mobile_button(
        &mut self,
        event: &UiInput,
        event_loop: &dyn ApplicationEventLoop,
    ) -> bool {
        if self.ui.has_dialog() {
            return false;
        }
        match event {
            UiInput::PointerDown => {
                self.mobile_button = self.mobile_hit(self.input.pointer);
                self.mobile_ui.press(self.mobile_button);
                self.mobile_button.is_some()
            }
            UiInput::PointerUp => {
                let Some(button) = self.mobile_button.take() else {
                    return false;
                };
                if self.mobile_hit(self.input.pointer) == Some(button) {
                    match self.activate_mobile_button(button) {
                        Ok(actions) => self.dispatch_ui_actions(actions, event_loop),
                        Err(error) => self.ui.show_error_message(error.to_string()),
                    }
                }
                true
            }
            _ => false,
        }
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(super) fn touch_input(&mut self, touch: &Touch, event_loop: &dyn ApplicationEventLoop) {
        self.sync_mobile_touch_focus();
        let phase = match touch.phase {
            NativePhase::Started => TouchPhase::Down,
            NativePhase::Moved => TouchPhase::Drag,
            NativePhase::Ended => TouchPhase::Up,
            NativePhase::Cancelled => TouchPhase::Cancel,
        };
        let Some(pointer) = self
            .desktop_touches
            .pointer(Source::Finger(touch.id), phase)
        else {
            return;
        };
        let height = self.native.as_ref().unwrap().window.inner_size().height as f32;
        let event = TouchEvent {
            pointer,
            phase,
            position: [touch.location.x as f32, height - touch.location.y as f32],
            time_ns: Time::nanos() as u64,
        };
        if let Err(error) = self.dispatch_touch(event, false, event_loop) {
            self.fail(event_loop, error);
        }
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    pub(super) fn mobile_mouse_event(
        &mut self,
        phase: TouchPhase,
        position: [f32; 2],
        event_loop: &dyn ApplicationEventLoop,
    ) {
        self.sync_mobile_touch_focus();
        let Some(pointer) = self.desktop_touches.pointer(Source::Mouse, phase) else {
            if phase == TouchPhase::Drag && self.desktop_touches.slots.iter().all(Option::is_none) {
                self.input.pointer = position;
                self.ui_input(
                    UiInput::PointerMoved {
                        x: position[0],
                        y: position[1],
                    },
                    event_loop,
                );
            }
            return;
        };
        let event = TouchEvent {
            phase,
            pointer,
            position,
            time_ns: Time::nanos() as u64,
        };
        if let Err(error) = self.dispatch_touch(event, true, event_loop) {
            self.fail(event_loop, error);
        }
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn mobile_touch(&mut self, event: TouchEvent) -> io::Result<()> {
        self.sync_mobile_touch_focus();
        let window = self.native.as_ref().unwrap().window.clone();
        self.dispatch_touch(event, false, window.as_ref())
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn mobile_cancel(&mut self, now_ns: u64) -> io::Result<()> {
        self.cancel_mobile_gestures(now_ns);
        self.input.release_all();
        Ok(())
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn mobile_reset(&mut self, now_ns: u64) -> io::Result<()> {
        self.release_touch_focus(now_ns);
        self.input.release_all();
        let player = self.logic.players.player_mut(self.local_player_id);
        let handler = &mut self.desktop_input.handler;
        if let Some(mobile) = &mut self.mobile_input {
            mobile.reset(handler, player);
            mobile.take_focus_reset();
        } else {
            handler.reset(player);
        }
        Ok(())
    }

    fn dialog_touch(&mut self, event: TouchEvent) {
        let id = event.pointer as u64;
        if self.ui.wave_info.shown {
            self.ui
                .wave_info
                .touch_graph(id, event.phase, event.position, event.time_ns);
        } else if self.ui.research_dialog.shown || self.ui.planet_dialog.shown {
            self.campaign_touch(id, event.phase, event.position, event.time_ns);
        } else if self.ui.editor.shown {
            self.ui
                .editor
                .touch_map_view(id, event.phase, event.position, event.time_ns);
        }
    }

    fn mobile_has_mouse(&mut self, point: [f32; 2]) -> bool {
        !self.logic.state.is_game()
            || self.ui.menu.visible
            || self.ui.chat.shown
            || self.native_world_mouse_captured_at(point)
    }

    /// Android, iOS, winit touchscreens and -testMobile feed the same live
    /// KeyboardDevice, scene and handler. No driver is moved out during a UI
    /// callback: a button can synchronously act on the current plans or switch
    /// the input backend.
    fn dispatch_touch(
        &mut self,
        event: TouchEvent,
        mouse: bool,
        event_loop: &dyn ApplicationEventLoop,
    ) -> io::Result<()> {
        let TouchEvent {
            phase,
            pointer,
            position,
            ..
        } = event;
        if !mouse
            && self.performance_overlay.touch(
                pointer,
                phase,
                position,
                &mut self.ui.settings.settings,
            )
        {
            self.leave_native_tooltips();
            return Ok(());
        }
        let previous = self.input.pointer;
        if !self.touch_focus.begin(event, &mut self.input) {
            return Ok(());
        }
        if !mouse {
            self.dialog_touch(event);
            self.touch_native_tooltips(event);
        }
        let minimap = !mouse && self.touch_native_minimap(event)?;
        let mobile = self.mobile_input.is_some();
        let scene = minimap
            || !mobile
            || (phase == TouchPhase::Down && self.mobile_has_mouse(position));
        let world = self.touch_focus.world(event, scene);
        if pointer != 0 {
            self.input.pointer = previous;
        }
        if minimap {
            return Ok(());
        }
        if !mobile {
            return self.touch_pointer_input(event, event_loop);
        }
        if pointer == 0 {
            if phase == TouchPhase::Cancel {
                self.cancel_scene_pointer();
            } else {
                if previous != position || phase == TouchPhase::Down {
                    self.ui_input(
                        UiInput::PointerMoved {
                            x: position[0],
                            y: position[1],
                        },
                        event_loop,
                    );
                }
                if matches!(phase, TouchPhase::Down | TouchPhase::Up) {
                    let down = phase == TouchPhase::Down;
                    if mouse {
                        self.button_native_tooltips(Key::MouseLeft, down);
                    }
                    self.ui_input(
                        if down {
                            UiInput::PointerDown
                        } else {
                            UiInput::PointerUp
                        },
                        event_loop,
                    );
                }
            }
        }
        if world && self.mobile_input.is_some() {
            let events =
                self.with_mobile_context(position, |mobile, ctx| mobile.touch(event, ctx))?;
            self.handle_input_events(events, event_loop)?;
        }
        Ok(())
    }

    pub(super) fn update_mobile_input(
        &mut self,
        now_ns: u64,
        delta_ticks: f32,
        event_loop: &dyn ApplicationEventLoop,
    ) -> Result<(), Box<dyn Error>> {
        let events = self.with_mobile_context(self.input.pointer, |mobile, ctx| {
            mobile.update(now_ns, delta_ticks, ctx)
        })?;
        Ok(self.handle_input_events(events, event_loop)?)
    }

    pub(super) fn mobile_action(&mut self, action: MobileAction) -> io::Result<()> {
        self.with_mobile_context(self.input.pointer, |mobile, ctx| mobile.action(action, ctx))
    }

    /// Input events, UI buttons and frame updates all borrow the same game
    /// objects and services. The camera changes are applied before the next
    /// event, including multiple native events arriving between redraws.
    fn with_mobile_context<R>(
        &mut self,
        pointer: [f32; 2],
        run: impl FnOnce(&mut MobileInput, &mut MobileContext<'_, '_, '_>) -> io::Result<R>,
    ) -> io::Result<R> {
        let has_field =
            self.native_text_focus() || self.ui.config.has_keyboard_focus() || self.ui.chat.shown;
        let has_dialog = self.ui.has_dialog();
        let scene = MobileScene {
            has_mouse: self.mobile_has_mouse(pointer),
            has_field,
            has_keyboard: has_field || has_dialog || self.ui.minimapfrag.shown(),
            has_dialog,
            has_scroll: self.native_minimap_has_mouse()
                || self.editor_blocks_scroll_focus()
                || self.ui.config.has_scroll_focus(self.input.pointer)
                || self.ui.placement.has_scroll_focus(self.input.pointer),
            chat_shown: self.ui.chat.shown,
            renderer_is_cutscene: self.native_launch.renderer.is_cutscene(),
        };
        let window = &self.native.as_ref().unwrap().window;
        let size = window.inner_size();
        let ui_scale = window.scale_factor() as f32 * self.ui_scale;
        let [min_scale, max_scale] = Camera::scale_bounds(
            ui_scale,
            &self.ui.settings.settings,
            self.desktop_input.handler.logic_cutscene,
        );
        let mut camera = MobileCamera {
            view: self.camera.view(size.width, size.height),
            projection: self.camera.input_view(size.width, size.height),
            screen_size: [size.width as f32, size.height as f32],
            target_scale: self.camera.target_scale,
            ui_scale,
            min_scale,
            max_scale,
        };
        let player = self
            .logic
            .players
            .player(self.local_player_id)
            .reference
            .clone();
        let visibility = super::visibility(&self.logic);
        let advanced_launch_pad_unlocked = super::advanced_launch_unlocked(&self.logic);
        let result = self.with_input_simulation(
            |desktop, mobile, input, bindings, config, _, unlock_events, logic, services| {
                let mut frame = UnitFrameContext {
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                run(
                    &mut mobile.unwrap().input,
                    &mut MobileContext {
                        handler: &mut desktop.handler,
                        player: &player,
                        world: &mut logic.world,
                        units: &mut logic.units,
                        combat: &mut logic.combat,
                        frame: &mut frame,
                        input,
                        bindings,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked,
                        sun_id: mindustry::content::Planets::SUN,
                        config,
                        unlock_events,
                        scene,
                        camera: &mut camera,
                    },
                )
            },
        )?;
        self.camera.x = camera.view.x;
        self.camera.y = camera.view.y;
        self.camera.target_scale = camera.target_scale;
        Ok(result)
    }

    pub(super) fn trace_mobile_input(&self, label: &str) {
        let handler = &self.desktop_input.handler;
        let plans: Vec<_> = handler
            .select_plans
            .iter()
            .map(|plan| {
                let plan = plan.borrow();
                (plan.x, plan.y, plan.rotation, plan.breaking)
            })
            .collect();
        eprintln!(
            "[MobileInputTrace] label={label:?} frame={} mode={:?} command={} selection={plans:?} line={} camera=({},{}) scale={}",
            self.frames,
            self.mobile_input.as_ref().map(|mobile| mobile.input.mode),
            handler.command_mode,
            handler.line_plans.len(),
            self.camera.x,
            self.camera.y,
            self.camera.target_scale
        );
    }
}

#[cfg(all(test, not(any(target_os = "android", target_os = "ios"))))]
mod tests {
    use super::{
        DesktopTouches, NativeMobileInput, SettingsMenuDialog, Source::*, TouchEvent, TouchPhase,
        TouchPhase::*, mobile_enabled,
    };
    use crate::DesktopConfig;
    use mindustry::input::{InputState, Key, mobile_input::TouchFocus};
    use mindustry::{
        arc::settings::SettingValue,
        ui::{Bundle, dialogs::settings_menu_dialog::SettingsPlatform},
    };

    #[test]
    fn test_mobile_uses_mobile_defaults_but_keyboard_switches_only_the_input_backend() {
        let launch = DesktopConfig::parse(["-testMobile".to_owned()]).unwrap();
        assert!(launch.is_mobile());
        assert!(!DesktopConfig::default().test_mobile);
        let mut settings = SettingsMenuDialog::new(&Bundle::default());
        assert!(!mobile_enabled(&settings));
        settings.configure_platform(SettingsPlatform {
            mobile: launch.is_mobile(),
            ..SettingsPlatform::default()
        });
        settings.loaded();
        assert!(settings.settings.get_bool("autotarget"));
        assert!(!settings.settings.get_bool("minimap"));
        assert!(mobile_enabled(&settings));
        settings.change("keyboard", SettingValue::Bool(true));
        assert!(!mobile_enabled(&settings));
        assert!(settings.platform.mobile);
    }

    fn sample(pointer: usize, phase: TouchPhase) -> TouchEvent {
        TouchEvent {
            pointer,
            phase,
            position: [pointer as f32, 4.0],
            time_ns: 1,
        }
    }

    #[test]
    fn scene_focus_and_synthetic_mouse_do_not_leak_into_a_world_gesture() {
        let mut desktop = DesktopTouches::default();
        let mut keys = InputState::default();
        let mut focus = TouchFocus::default();
        let finger = Finger(u64::MAX);
        for phase in [Down, Drag, Up] {
            let event = sample(desktop.pointer(finger, phase).unwrap(), phase);
            assert!(focus.begin(event, &mut keys));
            assert!(!focus.world(event, phase == Down));
            if phase == Down {
                assert_eq!(desktop.pointer(Mouse, Down), None);
            }
        }
        assert_eq!(desktop.pointer(Mouse, Up), None);
        assert_eq!(desktop.pointer(Mouse, Down), Some(0));
        assert_eq!(desktop.pointer(Mouse, Up), Some(0));
    }

    #[test]
    fn pinch_retains_arbitrary_touch_ids_and_cancels_as_one_gesture() {
        let mut desktop = DesktopTouches::default();
        let mut focus = TouchFocus::default();
        let mut keys = InputState::default();
        let mut route = |source, phase, scene| {
            let pointer = desktop.pointer(source, phase)?;
            let event = sample(pointer, phase);
            assert!(focus.begin(event, &mut keys));
            Some((pointer, focus.world(event, scene)))
        };
        assert_eq!(route(Finger(1250), Down, false), Some((0, true)));
        assert_eq!(route(Finger(7), Down, true), Some((1, false)));
        assert_eq!(route(Finger(7), Up, false), Some((1, false)));
        assert_eq!(route(Finger(38), Down, false), Some((1, true)));
        assert_eq!(route(Finger(1250), Up, false), Some((0, true)));
        assert_eq!(route(Finger(38), Drag, false), Some((1, true)));
        assert_eq!(route(Finger(9), Down, false), Some((0, true)));
        assert_eq!(route(Finger(38), Cancel, false), Some((1, true)));
        assert_eq!(route(Finger(9), Up, false), Some((0, false)));
    }

    #[test]
    fn secondary_touch_taps_mouse_left_but_only_zero_releases_it() {
        let mut keys = InputState::default();
        let mut focus = TouchFocus::default();
        assert!(focus.begin(sample(0, Down), &mut keys));
        keys.end_frame();
        assert!(focus.begin(sample(1, Down), &mut keys));
        assert!(keys.tapped(Key::MouseLeft));
        assert_eq!(keys.pointer, sample(0, Down).position);
        assert!(focus.begin(sample(1, Up), &mut keys));
        assert!(keys.pressed(Key::MouseLeft));
        assert!(!keys.released(Key::MouseLeft));
        assert!(focus.begin(sample(0, Up), &mut keys));
        assert!(keys.released(Key::MouseLeft));
        assert!(!keys.pressed(Key::MouseLeft));
    }

    #[test]
    fn resetting_a_world_invalidates_the_old_release_and_clears_manual_fire() {
        use mindustry::{
            entities::comp::Player,
            input::{InputHandler, PlaceMode},
        };
        let mut mobile = NativeMobileInput::default();
        let mut handler = InputHandler::default();
        let mut player = Player::new(1);
        let mut focus = TouchFocus::default();
        let mut keys = InputState::default();
        assert!(focus.begin(sample(0, Down), &mut keys));
        mobile.input.mode = PlaceMode::Breaking;
        mobile.input.manual_shooting = true;
        player.shooting = true;
        mobile.reset(&mut handler, &mut player);
        assert!(mobile.take_focus_reset());
        assert_eq!(focus.cancel(2).count(), 1);
        assert!(!focus.begin(sample(0, Up), &mut keys));
        assert_eq!(mobile.input.mode, PlaceMode::None);
        assert!(!player.shooting);
        assert!(!mobile.input.manual_shooting);
    }
}
