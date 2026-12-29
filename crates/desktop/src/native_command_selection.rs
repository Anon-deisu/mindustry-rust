// Source: core/src/mindustry/input/DesktopInput.java:tap/touchDown
// Source: core/src/mindustry/input/InputHandler.java:add
// Source: core/src/mindustry/ui/fragments/PlacementFragment.java:447-667
// Source: Arc arc-core/src/arc/input/GestureDetector.java
use mindustry::{
    arc::math::Vec2,
    core::runtime_context::UnitFrameContext,
    ctype::RuntimeUnlockContext,
    input::Key,
    ui::{
        UiInput,
        fragments::placement_fragment::{PlacementCommand, PlacementContext},
    },
};
use std::{
    collections::HashSet,
    io,
    time::{Duration, Instant},
};

/// The desktop mouse is GestureDetector's pointer zero. The selection listener
/// does not override longPress, pan or fling, so only its original tap state is
/// retained here. Movement is delivered per native event, not once per frame.
#[derive(Default)]
pub(super) struct CommandGesture {
    /// Native Scene touch focus established by the actual handled down route.
    scene_focus: HashSet<Key>,
    pressed: HashSet<Key>,
    in_tap_rectangle: bool,
    center: [f32; 2],
    tap_count: i32,
    last_tap_time: Option<Instant>,
    last_tap: [f32; 2],
    last_tap_button: Option<Key>,
}

impl CommandGesture {
    fn within(point: [f32; 2], center: [f32; 2]) -> bool {
        (point[0] - center[0]).abs() < 20.0 && (point[1] - center[1]).abs() < 20.0
    }

    fn down(&mut self, point: [f32; 2], button: Key) {
        self.pressed.insert(button);
        self.center = point;
        self.in_tap_rectangle = true;
    }

    fn dragged(&mut self, point: [f32; 2]) {
        if !self.pressed.is_empty() && self.in_tap_rectangle && !Self::within(point, self.center) {
            self.in_tap_rectangle = false;
        }
    }

    fn up(&mut self, point: [f32; 2], button: Key, now: Instant) -> Option<i32> {
        self.pressed.remove(&button);
        if self.in_tap_rectangle && !Self::within(point, self.center) {
            self.in_tap_rectangle = false;
        }
        if !self.in_tap_rectangle {
            return None;
        }
        if self.last_tap_button != Some(button)
            || self
                .last_tap_time
                .is_some_and(|last| now.duration_since(last) > Duration::from_millis(500))
            || !Self::within(point, self.last_tap)
        {
            self.tap_count = 0;
        }
        self.tap_count = self.tap_count.wrapping_add(1);
        self.last_tap_time = Some(now);
        self.last_tap = point;
        self.last_tap_button = Some(button);
        Some(self.tap_count)
    }
}

impl super::Application {
    pub(super) fn input_desktop_command_panel(&mut self, event: &UiInput) -> bool {
        if self.ui.menu.platform.mobile {
            return false;
        }
        if let Some((action, remove_type)) =
            self.ui.placement.command_click(event, self.input.pointer)
        {
            if let Err(error) = self.apply_placement_command(action, remove_type) {
                self.ui.show_error_message(error.to_string());
            } else if !matches!(action, PlacementCommand::Unit(_))
                && let Some(audio) = &mut self.audio
            {
                audio.borrow_mut().play_ui("uiButton");
            }
            return true;
        }
        matches!(
            event,
            UiInput::PointerDown | UiInput::PointerRightDown
                | UiInput::PointerUp | UiInput::PointerRightUp
        ) && self.ui.placement.command_panel_contains(self.input.pointer)
    }

    pub(super) fn update_command_bindings(&mut self) -> io::Result<()> {
        if self.logic.state.is_game() && self.desktop_input.handler.command_mode {
            for command in self
                .ui
                .placement
                .command_shortcuts(&self.input, &self.bindings)
            {
                self.apply_placement_command(command, false)?;
            }
        }
        Ok(())
    }

    /// Original scene listeners accepting this down, independently of the
    /// scene's hover hit. The matching touch focus is retained by the dispatcher.
    pub(super) fn command_scene_pointer_down_handled(&mut self, button: Key) -> bool {
        if self.ui.has_dialog() {
            return true;
        }
        if self.ui.menu.platform.mobile && self.mobile_hit(self.input.pointer).is_some() {
            return true;
        }
        if self.ui.placement.command_button_at(button, self.input.pointer).is_some() {
            return true;
        }
        if button == Key::MouseRight && self.logic.state.is_editor() && self.ui.hud.shown()
            && self.ui.hud.editor_blocks.clickable_at(self.input.pointer)
        {
            return true;
        }
        let left = button == Key::MouseLeft;
        if left && self.ui.inventory.consumes_pointer_down(self.input.pointer) {
            return true;
        }
        let visibility = super::visibility(&self.logic);
        let advanced = super::advanced_launch_unlocked(&self.logic);
        let building_context =
            mindustry::ui::fragments::block_config_fragment::BuildingConfigContext {
                units: &self.logic.units,
                game: &self.logic.state,
                visibility: &visibility,
                advanced_launch_pad_unlocked: advanced,
                planet: self.logic.state.get_planet(),
                sun: mindustry::content::Planets::SUN,
            };
        if self.ui.config.consumes_pointer_down(
            left,
            self.input.pointer,
            &self.logic.world,
            &building_context,
        ) {
            return true;
        }
        let unlock = RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.logic.network_client,
            settings: &mut self.ui.settings.settings,
            unlocked_event: |key| self.unlock_events.push(key),
        };
        let player = self.logic.players.player(self.local_player_id);
        let context = PlacementContext {
            logic: &self.logic,
            unlock: &unlock,
            visibility: &visibility,
            core: player
                .core(&self.logic.state, &self.logic.world, &self.logic.units)
                .and_then(|building| building.items.as_ref()),
            player_is_builder: player.is_builder(&self.logic.world, &self.logic.units),
            advanced_launch_pad_unlocked: advanced,
            sun_id: mindustry::content::Planets::SUN,
        };
        self.ui.placement.consumes_pointer_down(
            left,
            self.input.pointer,
            self.desktop_input.handler.block().as_ref(),
            &context,
        ) || left
            && self
                .ui
                .hud
                .consumes_pointer_down(self.input.pointer, &self.logic)
    }

    pub(super) fn native_command_pointer_motion(&mut self) {
        if self.command_gesture.scene_focus.is_empty() {
            self.command_gesture.dragged(self.input.pointer);
        }
    }

    pub(super) fn native_command_pointer_button(
        &mut self,
        down: bool,
        button: Key,
        scene_handled: bool,
    ) -> io::Result<()> {
        // InputMultiplexer dispatches Scene first. A listener's accepted down
        // owns its matching up and all pointer-zero drags, even outside bounds.
        match down {
            true if scene_handled => {
                self.command_gesture.scene_focus.insert(button);
                return Ok(());
            }
            false if self.command_gesture.scene_focus.remove(&button) => {
                return Ok(());
            }
            _ => {}
        }
        let count = match down {
            true => {
                self.command_gesture.down(self.input.pointer, button);
                None
            }
            false => {
                self.command_gesture
                    .up(self.input.pointer, button, Instant::now())
            }
        };
        if !self.desktop_input.handler.command_mode || self.native_world_mouse_captured() {
            return Ok(());
        }
        let size = self.native.as_ref().unwrap().window.inner_size();
        let cursor = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        let point = Vec2::new(cursor[0], cursor[1]);
        let view = self.camera.view(size.width, size.height);
        let player = self
            .logic
            .players
            .player(self.local_player_id)
            .reference
            .clone();
        self.with_input_simulation(|desktop, _, _, bindings, _, _, _, logic, services| {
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
            match down {
                true => desktop.command_pointer_down(
                    button,
                    point,
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    &mut frame,
                    &player,
                    bindings,
                ),
                false => {
                    if let Some(count) = count {
                        desktop.command_tap(
                            count,
                            button,
                            point,
                            view,
                            &mut logic.world,
                            &mut logic.units,
                            &mut frame,
                            &player,
                        )?;
                    }
                    Ok(())
                }
            }
        })
    }
}
