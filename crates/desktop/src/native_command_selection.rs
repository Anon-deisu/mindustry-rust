// Source: core/src/mindustry/input/DesktopInput.java:tap/touchDown
// Source: core/src/mindustry/input/InputHandler.java:add
// Source: Arc arc-core/src/arc/input/GestureDetector.java
use mindustry::{
    arc::math::Vec2,
    core::runtime_context::UnitFrameContext,
    ctype::RuntimeUnlockContext,
    input::{
        Key,
        command_panel_runtime::{apply_command_panel_action, build_command_panel_view},
    },
    ui::fragments::{
        command_panel::CommandPanelAction,
        placement_fragment::PlacementContext,
    },
};
use std::{collections::HashSet, io, time::{Duration, Instant}};
use crate::client_input::ElementState;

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
            || self.last_tap_time.is_some_and(|last| now.duration_since(last) > Duration::from_millis(500))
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
    /// PlacementFragment's command table observes the actual selectedUnits Seq.
    /// The visible rows are refreshed after command-mode/selection changes and
    /// before Scene delivers an input event to the table.
    pub(super) fn refresh_native_command_panel(&mut self) {
        let view = self.input_controller.handler().command_mode.then(|| {
            build_command_panel_view(
                &self.input_controller.handler().command_units,
                &self.logic.world,
                &self.logic.units,
                &self.ui.bundle,
            )
        });
        self.ui.placement.set_command_view(
            view, self.native.as_ref().unwrap().renderer.font_metrics(),
        );
    }

    pub(super) fn apply_native_command_panel_actions(
        &mut self,
        actions: Vec<CommandPanelAction>,
    ) -> io::Result<()> {
        if actions.is_empty() {
            return Ok(());
        }
        let selected = self.input_controller.handler().command_units.clone();
        let player = self.logic.players.player(self.local_player_id).reference.clone();
        self.with_input_simulation(|_, _, _, _, _, _, logic, services| {
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                detached_turrets: Vec::new(),
                weather: &mut logic.weather,
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            for action in actions {
                // Capture the same filtered wire-ID array as the original
                // clicked/shortcut listener before its synchronous Call.
                let request = apply_command_panel_action(
                    &selected, &logic.world, &logic.units, &action,
                );
                for call in request.calls {
                    mindustry::net::input_calls::call_input(
                        &mut frame, &mut logic.world, &mut logic.units,
                        &mut logic.combat, Some(player.id()), call,
                    )?;
                }
                if request.selection_changed {
                    frame.fire_trigger(
                        &mut logic.world, &mut logic.units, &mut logic.combat,
                        mindustry::game::event_type::Trigger::UnitCommandChange,
                    )?;
                }
            }
            Ok(())
        })?;
        self.refresh_native_command_panel();
        Ok(())
    }

    pub(super) fn update_native_command_panel_shortcuts(
        &mut self,
        keyboard_captured: bool,
    ) -> io::Result<()> {
        self.refresh_native_command_panel();
        let actions = self.ui.placement.command_panel_shortcuts(
            &self.input, &self.bindings, keyboard_captured || !self.ui.hud.shown(),
        );
        self.apply_native_command_panel_actions(actions)
    }
    /// Original scene listeners accepting this down, independently of the
    /// scene's hover hit. The matching touch focus is retained by the dispatcher.
    pub(super) fn command_scene_pointer_down_handled(&mut self, button: Key) -> bool {
        self.refresh_native_command_panel();
        if self.ui.has_dialog() || self.native_minimap_pointer_down_handled(button) {
            return true;
        }
        let left = button == Key::MouseLeft;
        if left && self.ui.inventory.consumes_pointer_down(self.input.pointer) {
            return true;
        }
        let visibility = super::visibility(&self.logic);
        let advanced = super::advanced_launch_unlocked(&self.logic);
        let building_context = mindustry::ui::fragments::block_config_fragment::BuildingConfigContext {
            units: &self.logic.units,
            game: &self.logic.state,
            visibility: &visibility,
            advanced_launch_pad_unlocked: advanced,
            planet: self.logic.state.get_planet(),
            sun: mindustry::content::Planets::SUN,
        };
        if self.ui.config.consumes_pointer_down(left, self.input.pointer, &self.logic.world, &building_context) {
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
            core: player.core(&self.logic.state, &self.logic.world, &self.logic.units)
                .and_then(|building| building.items.as_ref()),
            player_is_builder: player.is_builder(&self.logic.world, &self.logic.units),
            advanced_launch_pad_unlocked: advanced,
            sun_id: mindustry::content::Planets::SUN,
        };
        self.ui.hud.shown()
            && self.ui.placement.consumes_pointer_down(left, self.input.pointer, self.input_controller.handler().block.as_ref(), &context)
            || self.ui.hud.shown() && self.ui.hud.editor_blocks.has_scroll_focus(self.input.pointer)
            || left && self.ui.hud.consumes_pointer_down(self.input.pointer, &self.logic)
            || left && self.ui.hints.consumes_pointer_down(self.input.pointer)
    }

    pub(super) fn native_command_pointer_motion(&mut self) {
        if !self.input_controller.is_mobile() && self.command_gesture.scene_focus.is_empty() {
            self.command_gesture.dragged(self.input.pointer);
        }
    }

    pub(super) fn native_command_pointer_button(
        &mut self,
        state: ElementState,
        button: Key,
        scene_handled: bool,
    ) -> io::Result<()> {
        // Mobile command gestures are dispatched by the selected MobileInput.
        if self.input_controller.is_mobile() {
            return Ok(());
        }
        // InputMultiplexer dispatches Scene first. A listener's accepted down
        // owns its matching up and all pointer-zero drags, even outside bounds.
        match state {
            ElementState::Pressed if scene_handled => {
                self.command_gesture.scene_focus.insert(button);
                return Ok(());
            }
            ElementState::Released if self.command_gesture.scene_focus.remove(&button) => {
                return Ok(());
            }
            _ => {}
        }
        let count = match state {
            ElementState::Pressed => {
                self.command_gesture.down(self.input.pointer, button);
                None
            }
            ElementState::Released => self.command_gesture.up(self.input.pointer, button, Instant::now()),
        };
        if !self.input_controller.handler().command_mode || self.native_world_mouse_captured() {
            return Ok(());
        }
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let cursor = self.camera.world_point(self.input.pointer, size.width, size.height);
        let point = Vec2::new(cursor[0], cursor[1]);
        let view = self.camera.view(size.width, size.height);
        let player = self.logic.players.player(self.local_player_id).reference.clone();
        self.with_input_simulation(|controller, _, bindings, _, _, _, logic, services| {
            let desktop = controller.as_desktop_mut().unwrap();
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
                detached_turrets: Vec::new(),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            match state {
                ElementState::Pressed => desktop.command_pointer_down(
                    button, point, &mut logic.world, &mut logic.units, &mut logic.combat,
                    &mut frame, &player, bindings,
                ),
                ElementState::Released => {
                    if let Some(count) = count {
                        desktop.command_tap(
                            count, button, point, view, &mut logic.world,
                            &mut logic.units, &mut logic.combat, &mut frame, &player,
                        )?;
                    }
                    Ok(())
                }
            }
        })
    }
}
