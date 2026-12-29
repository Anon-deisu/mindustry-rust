// Source: core/src/mindustry/{Vars.java,core/Control.java,input/MobileInput.java}
// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
use super::{Application, Camera};
use mindustry::{
    arc::util::Time,
    core::runtime_context::UnitFrameContext,
    entities::comp::player_comp::Player,
    input::{
        InputHandler, InputState, Key, MobileAction, MobileCamera, MobileContext, MobileInput,
        MobileScene, PlaceMode, TouchEvent, TouchPhase,
    },
    ui::{Ui, UiInput, dialogs::settings_menu_dialog::SettingsMenuDialog},
};
use std::{error::Error, io};
use winit::{
    event::{ElementState, MouseButton, Touch, TouchPhase as NativePhase},
    event_loop::ActiveEventLoop,
};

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
    NativeMobileInput::enabled(&ui.settings).then(NativeMobileInput::default)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Mouse,
    Finger(u64),
}

#[derive(Clone, Copy)]
struct Contact {
    source: Source,
    world: bool,
}

/// Winit IDs are arbitrary. Arc keeps the same slot until a finger lifts;
/// in particular, lifting zero during a pinch must not renumber finger one.
#[derive(Default)]
pub(super) struct NativeMobileInput {
    pub(super) input: MobileInput,
    contacts: [Option<Contact>; mindustry::input::mobile_input::MAX_TOUCHES],
    reset_touch_focus: bool,
}

impl NativeMobileInput {
    fn enabled(settings: &SettingsMenuDialog) -> bool {
        settings.platform.mobile && !settings.settings.get_bool("keyboard")
    }

    fn route(&mut self, source: Source, phase: TouchPhase, scene: bool) -> Option<(usize, bool)> {
        let slot =
            if phase == TouchPhase::Down {
                // Desktop platforms may synthesize mouse events for a native touch.
                if self.contacts.iter().flatten().any(|p| {
                    p.source == source || p.source == Source::Mouse || source == Source::Mouse
                }) {
                    return None;
                }
                let pointer = self.contacts.iter().position(Option::is_none)?;
                // A secondary UI touch must not turn a one-finger pan into a pinch.
                if pointer > 0 && (scene || !self.contacts[0].unwrap().world) {
                    return None;
                }
                self.contacts[pointer] = Some(Contact {
                    source,
                    world: !scene,
                });
                pointer
            } else {
                self.contacts
                    .iter()
                    .position(|p| p.is_some_and(|p| p.source == source))?
            };
        let world = self.contacts[slot].unwrap().world;
        if phase == TouchPhase::Cancel && world {
            self.contacts.fill(None);
        } else if matches!(phase, TouchPhase::Up | TouchPhase::Cancel) {
            self.contacts[slot] = None;
        }
        Some((slot, world))
    }

    pub(super) fn reset(&mut self, handler: &mut InputHandler, player: &mut Player) {
        // World reset can occur in a save/network callback with no borrow of
        // the window or Scene. Invalidate IDs now and release Scene focus at
        // the next input boundary, before a new touch can reuse slot zero.
        self.reset_touch_focus |= self.contacts.iter().any(Option::is_some);
        self.contacts.fill(None);
        self.input.reset(handler, player);
        // A direct map switch can skip the menu update entirely.
        self.input.mode = PlaceMode::None;
        self.input.queue_command_mode = false;
        self.input.schematic_mode = false;
        self.input.rebuild_mode = false;
        self.input.target = None;
        self.input.last_target = None;
        self.input.payload_target = None;
        self.input.unit_tapped = None;
        self.input.building_tapped = None;
        self.input.removals.clear();
        self.input.last_block = None;
        self.input.last_placed = None;
        self.input.last_schematic = None;
        handler.block = None;
        handler.command_mode = false;
        handler.controlled_type = None;
        handler.spectating = None;
        handler.select_plans.clear();
    }

    // Arc KeyboardDevice handles mouseLeft before Scene. Secondary downs
    // also tap the button, but a secondary up must not release the primary.
    fn keyboard(input: &mut InputState, pointer: usize, phase: TouchPhase) {
        match phase {
            TouchPhase::Down => input.key_down(Key::MouseLeft),
            TouchPhase::Up | TouchPhase::Cancel if pointer == 0 => input.key_up(Key::MouseLeft),
            _ => {}
        }
    }
}

impl Application {
    pub(super) fn sync_mobile_touch_focus(&mut self) {
        if self.mobile_input.as_ref().is_some_and(|mobile| {
            mobile.reset_touch_focus
                || (self.logic.state.is_menu()
                    && mobile
                        .contacts
                        .iter()
                        .flatten()
                        .any(|contact| contact.world))
        }) {
            self.cancel_mobile_input();
        }
    }

    pub(super) fn cancel_mobile_input(&mut self) {
        self.mobile_button = None;
        if self.ui.menu.platform.mobile {
            self.cancel_mobile_buttons();
            self.ui.placement.cancel_pointer();
            self.ui.config.cancel_pointer();
            self.ui.inventory.cancel_pointer();
            self.ui.minimap.cancel_pointer();
            self.ui.minimapfrag.cancel_pointer();
        }
        if let Some(mobile) = &mut self.mobile_input {
            if self.input.pressed(Key::MouseLeft) {
                self.input.key_up(Key::MouseLeft);
            }
            mobile.reset_touch_focus = false;
            mobile.contacts.fill(None);
            mobile.input.cancel(&mut self.desktop_input.handler);
            self.logic.players.player_mut(self.local_player_id).shooting = false;
        }
    }

    pub(super) fn switch_mobile_keyboard(&mut self) {
        let mobile = NativeMobileInput::enabled(&self.ui.settings);
        if mobile == self.mobile_input.is_some() {
            return;
        }
        self.cancel_mobile_input();
        self.touch_pointer = None;
        self.input.release_all();
        self.command_gesture = Default::default();
        let desktop = &mut self.desktop_input;
        desktop.mode = PlaceMode::None;
        desktop.panning = false;
        desktop.should_shoot = false;
        desktop.selected_plan = None;
        desktop.last_schematic = None;
        let handler = &mut desktop.handler;
        // Keep the selected block and the live command-selection handle used by
        // RuntimeServices. No queued gesture should outlive its old backend.
        handler.command_mode = false;
        handler.command_rect = false;
        handler.command_units.borrow_mut().clear();
        handler.command_buildings.clear();
        handler.line_plans.clear();
        handler.select_plans.clear();
        handler.dropping_item = false;
        self.mobile_input = mobile.then(NativeMobileInput::default);
        self.sync_native_mobile_ui();
    }

    pub(super) fn input_mobile_button(
        &mut self,
        event: &UiInput,
        event_loop: &ActiveEventLoop,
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

    pub(super) fn touch_input(&mut self, touch: &Touch, event_loop: &ActiveEventLoop) {
        let height = self.native.as_ref().unwrap().window.inner_size().height as f32;
        let point = [touch.location.x as f32, height - touch.location.y as f32];
        if self.performance_overlay.touch(
            touch.id, touch.phase, point, &mut self.ui.settings.settings,
        ) {
            self.leave_native_tooltips();
            return;
        }
        if self.ui.wave_info.shown {
            self.ui.wave_info.touch_graph(
                touch.id,
                native_touch_phase(touch.phase),
                point,
                Time::nanos() as u64,
            );
        } else if self.ui.editor.shown {
            self.ui.editor.touch_map_view(
                touch.id,
                native_touch_phase(touch.phase),
                point,
                Time::nanos() as u64,
            );
        }
        self.sync_mobile_touch_focus();
        let primary = self.input.pointer;
        self.touch_native_tooltips(touch);
        let position = self.input.pointer;
        if self.mobile_input.is_some() {
            self.input.pointer = primary;
        }
        match self.touch_native_minimap(touch) {
            Ok(true) if self.mobile_input.is_some() => {
                let phase = native_touch_phase(touch.phase);
                if let Some((pointer, _)) =
                    self.mobile_input
                        .as_mut()
                        .unwrap()
                        .route(Source::Finger(touch.id), phase, true)
                {
                    NativeMobileInput::keyboard(&mut self.input, pointer, phase);
                    if pointer == 0 {
                        self.input.pointer = position;
                    }
                }
            }
            Ok(true) => {}
            Ok(false) if self.mobile_input.is_some() => {
                let phase = native_touch_phase(touch.phase);
                if let Err(error) =
                    self.mobile_pointer(Source::Finger(touch.id), phase, position, event_loop)
                {
                    self.fail(event_loop, error);
                }
            }
            Ok(false) => self.touch_pointer_input(touch, event_loop),
            Err(error) => self.fail(event_loop, error),
        }
    }

    pub(super) fn mobile_mouse_event(
        &mut self,
        phase: TouchPhase,
        position: [f32; 2],
        event_loop: &ActiveEventLoop,
    ) {
        self.sync_mobile_touch_focus();
        if let Err(error) = self.mobile_pointer(Source::Mouse, phase, position, event_loop) {
            self.fail(event_loop, error);
        }
    }

    fn mobile_has_mouse(&mut self) -> bool {
        !self.logic.state.is_game()
            || self.ui.menu.visible
            || self.ui.chat.shown
            || self.native_minimap_has_mouse()
            || self.native_world_mouse_captured()
    }

    fn mobile_pointer(
        &mut self,
        source: Source,
        phase: TouchPhase,
        position: [f32; 2],
        event_loop: &ActiveEventLoop,
    ) -> Result<(), Box<dyn Error>> {
        let time_ns = Time::nanos() as u64;
        // Test the actual touch position without replacing Arc's pointer-zero
        // coordinates with a second finger during a pinch.
        let primary = self.input.pointer;
        self.input.pointer = position;
        let scene = phase == TouchPhase::Down && self.mobile_has_mouse();
        self.input.pointer = primary;
        let mobile = self.mobile_input.as_mut().unwrap();
        let route = mobile.route(source, phase, scene);
        if let Some((pointer, _)) = route {
            NativeMobileInput::keyboard(&mut self.input, pointer, phase);
        }
        let hovering = source == Source::Mouse
            && phase == TouchPhase::Drag
            && mobile.contacts.iter().all(Option::is_none);
        if matches!(route, Some((0, _))) || hovering {
            let moved = self.input.pointer != position;
            self.input.pointer = position;
            if moved || phase == TouchPhase::Down {
                self.ui_input(
                    UiInput::PointerMoved {
                        x: position[0],
                        y: position[1],
                    },
                    event_loop,
                );
            }
        }
        let Some((pointer, world)) = route else {
            return Ok(());
        };
        if phase == TouchPhase::Cancel {
            self.cancel_mobile_input();
            return Ok(());
        }
        if pointer == 0 {
            match phase {
                TouchPhase::Down => {
                    if source == Source::Mouse {
                        self.button_native_tooltips(ElementState::Pressed, MouseButton::Left);
                    }
                    self.ui_input(UiInput::PointerDown, event_loop);
                }
                TouchPhase::Up => {
                    if source == Source::Mouse {
                        self.button_native_tooltips(ElementState::Released, MouseButton::Left);
                    }
                    self.ui_input(UiInput::PointerUp, event_loop);
                }
                TouchPhase::Drag | TouchPhase::Cancel => {}
            }
        }
        if world {
            let event = TouchEvent {
                phase,
                pointer,
                position,
                time_ns,
            };
            let events = self.with_mobile_context(|mobile, ctx| mobile.touch(event, ctx))?;
            self.handle_input_events(events, event_loop)?;
        }
        Ok(())
    }

    pub(super) fn update_mobile_input(
        &mut self,
        delta_ticks: f32,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), Box<dyn Error>> {
        let now = Time::nanos() as u64;
        let events =
            self.with_mobile_context(|mobile, ctx| mobile.update(now, delta_ticks, ctx))?;
        self.handle_input_events(events, event_loop)
    }

    pub(super) fn mobile_action(&mut self, action: MobileAction) -> io::Result<()> {
        self.with_mobile_context(|mobile, ctx| mobile.action(action, ctx))
    }

    /// Input events, UI buttons and frame updates all borrow the same game
    /// objects and services. The camera changes are applied before the next
    /// event, including multiple native events arriving between redraws.
    fn with_mobile_context<R>(
        &mut self,
        run: impl FnOnce(&mut MobileInput, &mut MobileContext<'_, '_, '_>) -> io::Result<R>,
    ) -> io::Result<R> {
        let has_field =
            self.native_text_focus() || self.ui.config.has_keyboard_focus() || self.ui.chat.shown;
        let has_dialog = self.ui.has_dialog();
        let scene = MobileScene {
            has_mouse: self.mobile_has_mouse(),
            has_field,
            has_keyboard: has_field || has_dialog,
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
                    mobile.unwrap(),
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

fn native_touch_phase(phase: NativePhase) -> TouchPhase {
    match phase {
        NativePhase::Started => TouchPhase::Down,
        NativePhase::Moved => TouchPhase::Drag,
        NativePhase::Ended => TouchPhase::Up,
        NativePhase::Cancelled => TouchPhase::Cancel,
    }
}

#[cfg(test)]
mod tests {
    use super::{NativeMobileInput, SettingsMenuDialog, Source::*, TouchPhase::*};
    use crate::DesktopConfig;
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
        assert!(!NativeMobileInput::enabled(&settings));
        settings.configure_platform(SettingsPlatform {
            mobile: launch.is_mobile(),
            ..SettingsPlatform::default()
        });
        settings.loaded();
        assert!(settings.settings.get_bool("autotarget"));
        assert!(!settings.settings.get_bool("minimap"));
        assert!(NativeMobileInput::enabled(&settings));
        settings.change("keyboard", SettingValue::Bool(true));
        assert!(!NativeMobileInput::enabled(&settings));
        assert!(settings.platform.mobile);
    }

    #[test]
    fn scene_focus_and_synthetic_mouse_do_not_leak_into_a_world_gesture() {
        let mut mobile = NativeMobileInput::default();
        let finger = Finger(u64::MAX);
        assert_eq!(mobile.route(finger, Down, true), Some((0, false)));
        assert_eq!(mobile.route(finger, Drag, false), Some((0, false)));
        assert_eq!(mobile.route(Mouse, Down, false), None);
        assert_eq!(mobile.route(finger, Up, false), Some((0, false)));
        assert_eq!(mobile.route(Mouse, Up, false), None);
        assert_eq!(mobile.route(Mouse, Down, false), Some((0, true)));
        assert_eq!(mobile.route(Mouse, Up, true), Some((0, true)));
    }

    #[test]
    fn pinch_retains_arbitrary_touch_ids_and_cancels_as_one_gesture() {
        let mut mobile = NativeMobileInput::default();
        assert_eq!(mobile.route(Finger(1250), Down, false), Some((0, true)));
        assert_eq!(mobile.route(Finger(7), Down, true), None);
        assert_eq!(mobile.route(Finger(38), Down, false), Some((1, true)));
        assert_eq!(mobile.route(Finger(1250), Up, false), Some((0, true)));
        assert_eq!(mobile.route(Finger(38), Drag, false), Some((1, true)));
        assert_eq!(mobile.route(Finger(9), Down, false), Some((0, true)));
        assert_eq!(mobile.route(Finger(38), Cancel, false), Some((1, true)));
        assert_eq!(mobile.route(Finger(9), Up, false), None);
        assert_eq!(mobile.route(Finger(7), Up, false), None);
    }

    #[test]
    fn secondary_touch_taps_mouse_left_but_only_zero_releases_it() {
        use mindustry::input::{InputState, Key};
        let mut keys = InputState::default();
        NativeMobileInput::keyboard(&mut keys, 0, Down);
        keys.end_frame();
        NativeMobileInput::keyboard(&mut keys, 1, Down);
        assert!(keys.tapped(Key::MouseLeft));
        NativeMobileInput::keyboard(&mut keys, 1, Up);
        assert!(keys.pressed(Key::MouseLeft));
        assert!(!keys.released(Key::MouseLeft));
        NativeMobileInput::keyboard(&mut keys, 0, Up);
        assert!(keys.released(Key::MouseLeft));
        assert!(!keys.pressed(Key::MouseLeft));
    }

    #[test]
    fn resetting_a_world_invalidates_the_old_release_and_clears_manual_fire() {
        use super::{InputHandler, PlaceMode, Player};
        let mut mobile = NativeMobileInput::default();
        let mut handler = InputHandler::default();
        let mut player = Player::new(1);
        mobile.route(Finger(12), Down, false);
        mobile.input.mode = PlaceMode::Breaking;
        mobile.input.manual_shooting = true;
        player.shooting = true;
        mobile.reset(&mut handler, &mut player);
        assert!(mobile.reset_touch_focus);
        assert_eq!(mobile.route(Finger(12), Up, false), None);
        assert_eq!(mobile.input.mode, PlaceMode::None);
        assert!(!player.shooting);
        assert!(!mobile.input.manual_shooting);
    }
}
