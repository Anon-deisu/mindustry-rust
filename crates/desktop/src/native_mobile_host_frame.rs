// Source: core/src/mindustry/input/MobileInput.java; core/Control.java.
use crate::{Application, ClientControl, State, UiAction};
use mindustry::{
    arc::math::Vec2, core::runtime_context::UnitFrameContext, input::mobile_input::MobileUpdateView,
};
use std::error::Error;

impl Application {
    pub(super) fn update_mobile_input(
        &mut self,
        delta: f32,
        event_loop: &ClientControl,
    ) -> Result<(), Box<dyn Error>> {
        if !self.logic.state.is_game() {
            return Ok(());
        }
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let (accessible, can_withdraw) = self.inventory_access();
        let scale = self.ui_scale;
        let margins = [
            self.ui.menu.platform.margin_left,
            self.ui.menu.platform.margin_bottom,
        ];
        let projection = self
            .camera
            .pixelated_view
            .unwrap_or_else(|| self.camera.display_view(size.width, size.height));
        let player = self
            .logic
            .players
            .player(self.local_player_id)
            .reference
            .clone();
        self.with_input_simulation(|controller, _, _, _, inventory, _, logic, services| {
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
            inventory.update(
                delta * 60.0,
                &mut frame,
                &player,
                controller.handler_mut(),
                &mut logic.world,
                &mut logic.units,
                accessible,
                can_withdraw,
                scale,
                margins,
                |x, y| {
                    [
                        (0.5 + (x - projection.x) / projection.width) * size.width as f32,
                        (0.5 + (y - projection.y) / projection.height) * size.height as f32,
                    ]
                },
            );
            Ok(())
        })?;
        let visibility = crate::visibility(&self.logic);
        let advanced = crate::advanced_launch_unlocked(&self.logic);
        let overlay_captured = self.performance_overlay_input_captured
            || self.performance_overlay_touch.is_some()
            || self
                .performance_overlay
                .captures_pointer(self.input.pointer);
        let keyboard_captured = self.ui.has_dialog()
            || self.ui.config.has_keyboard_focus()
            || self
                .input_controller
                .handler()
                .plan_config
                .borrow()
                .has_keyboard_focus()
            || self.ui.minimapfrag.shown()
            || self.native_text_focus()
            || self.ui.chat.shown
            || self.ui.console.shown();
        {
            let unlock = mindustry::ctype::RuntimeUnlockContext {
                state: &self.logic.state,
                network_client: self.logic.network_client,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |key| self.unlock_events.push(key),
            };
            self.ui.config.update(
                delta,
                &self.logic.world,
                &unlock,
                &mindustry::ui::fragments::block_config_fragment::BuildingConfigContext {
                    units: &self.logic.units,
                    game: &self.logic.state,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: advanced,
                    planet: self.logic.state.get_planet(),
                    sun: mindustry::content::Planets::SUN,
                },
                scale,
                margins,
                |x, y| {
                    [
                        (0.5 + (x - projection.x) / projection.width) * size.width as f32,
                        (0.5 + (y - projection.y) / projection.height) * size.height as f32,
                    ]
                },
            );
            let core = self
                .logic
                .players
                .player(self.local_player_id)
                .core(&self.logic.state, &self.logic.world, &self.logic.units)
                .and_then(|build| build.items.as_ref());
            let context = mindustry::ui::fragments::placement_fragment::PlacementContext {
                logic: &self.logic,
                unlock: &unlock,
                visibility: &visibility,
                core,
                player_is_builder: self
                    .logic
                    .players
                    .player(self.local_player_id)
                    .is_builder(&self.logic.world, &self.logic.units),
                advanced_launch_pad_unlocked: advanced,
                sun_id: mindustry::content::Planets::SUN,
            };
            self.ui.placement.rebuild(&context);
            self.ui.placement.grid_update(
                &self.input,
                &self.bindings,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_millis() as i64,
                keyboard_captured || self.input_controller.handler().command_mode,
                &mut self.input_controller.handler_mut().block,
                &context,
            );
        }
        let scene_has_field = self.native_text_focus()
            || self.ui.config.has_keyboard_focus()
            || self
                .input_controller
                .handler()
                .plan_config
                .borrow()
                .has_keyboard_focus()
            || self.ui.chat.shown;
        let scene_has_dialog = self.ui.has_dialog() || overlay_captured;
        self.update_native_hud_bindings(scene_has_field, scene_has_dialog)?;
        self.update_native_minimap_input()?;
        // HUD shortcuts can open a dialog, and minimap shortcuts can change
        // keyboard ownership during this same frame.
        let scene_has_field = self.native_text_focus()
            || self.ui.config.has_keyboard_focus()
            || self
                .input_controller
                .handler()
                .plan_config
                .borrow()
                .has_keyboard_focus()
            || self.ui.chat.shown;
        let scene_has_keyboard = scene_has_field
            || self.ui.has_dialog()
            || self.ui.console.shown()
            || overlay_captured
            || self.ui.minimapfrag.shown();
        self.update_native_command_panel_shortcuts(scene_has_keyboard)?;
        let scene_has_field = self.native_text_focus()
            || self.ui.config.has_keyboard_focus()
            || self
                .input_controller
                .handler()
                .plan_config
                .borrow()
                .has_keyboard_focus()
            || self.ui.chat.shown;
        let scene_has_keyboard = scene_has_field
            || self.ui.has_dialog()
            || self.ui.console.shown()
            || overlay_captured
            || self.ui.minimapfrag.shown();
        let scene_has_scroll = self.ui.console.shown()
            || self.native_minimap_has_mouse()
            || if self
                .input_controller
                .handler()
                .plan_config
                .borrow()
                .has_config_mouse(self.input.pointer)
            {
                self.input_controller
                    .handler()
                    .plan_config
                    .borrow()
                    .has_scroll_focus(self.input.pointer)
            } else if self.ui.inventory.has_mouse(self.input.pointer) {
                false
            } else if self.ui.config.has_config_mouse(self.input.pointer) {
                self.ui.config.has_scroll_focus(self.input.pointer)
            } else {
                self.ui.hud.shown() && self.ui.placement.has_scroll_focus(self.input.pointer)
            };
        // NativeMobileInput::update supplies pointer_screen from this same
        // primary-pointer state, including while an unrelated mouse moves.
        let pointer = self.input_controller.as_mobile().unwrap().pointer;
        let cursor = self.camera.world_point(pointer, size.width, size.height);
        let camera_size = self.camera.view(size.width, size.height);
        let mut position = Vec2::new(self.camera.x, self.camera.y);
        let renderer_is_cutscene = self.native_launch.renderer.is_cutscene();
        let chat_shown = self.ui.chat.shown;
        let now = self.logic.time.time;
        let zoom =
            self.with_input_simulation(|controller, input, bindings, _, _, _, logic, services| {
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
                let mut view = MobileUpdateView {
                    input,
                    bindings,
                    pointer_screen: Vec2::ZERO,
                    cursor_world: Vec2::new(cursor[0], cursor[1]),
                    screen_size: Vec2::new(size.width as f32, size.height as f32),
                    camera_size: Vec2::new(camera_size.width, camera_size.height),
                    camera: &mut position,
                    scene_has_field,
                    scene_has_keyboard,
                    scene_has_scroll,
                    chat_shown,
                    touched_primary: false,
                    renderer_is_cutscene,
                    delta: delta * 60.0,
                    now,
                };
                controller.as_mobile_mut().unwrap().update(
                    &mut view,
                    &player,
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    &mut frame,
                    &visibility,
                    advanced,
                    mindustry::content::Planets::SUN,
                )
            })?;
        self.camera.x = position.x;
        self.camera.y = position.y;
        if zoom != 0.0 {
            let bounds = crate::Camera::scale_bounds(
                &self.ui.settings.settings, self.ui_scale, &self.input_controller.handler().cutscene,
            );
            self.camera.zoom(zoom, bounds);
        }
        let config_actions = self
            .ui
            .config
            .take_actions()
            .into_iter()
            .map(UiAction::BuildingConfig)
            .collect();
        self.dispatch_ui_actions(config_actions, event_loop);
        if !self.logic.state.is_paused() {
            self.native_minimap.update_indicators(delta * 60.0);
        }
        self.flush_native_unlock_events()?;
        self.update_control_background_pause()?;
        let scene_has_field = self.native_text_focus()
            || self.ui.config.has_keyboard_focus()
            || self
                .input_controller
                .handler()
                .plan_config
                .borrow()
                .has_keyboard_focus()
            || self.ui.chat.shown;
        let scene_has_dialog = self.ui.has_dialog() || overlay_captured;
        let scene_has_keyboard = scene_has_field
            || scene_has_dialog
            || self.ui.console.shown()
            || self.ui.minimapfrag.shown();
        if !self.net.client()
            && self
                .input
                .tap(&self.bindings, mindustry::input::Binding::Pause)
            && !(self.logic.state.is_campaign() && self.logic.state.after_game_over)
            && !self.native_launch.renderer.is_cutscene()
            && !scene_has_dialog
            && !scene_has_keyboard
            && !self.ui.restart.shown
            && matches!(self.logic.state.get_state(), State::Playing | State::Paused)
        {
            self.toggle_control_pause()?;
        }
        if self.logic.state.is_campaign() && self.logic.state.after_game_over {
            self.with_simulation(|logic, services| logic.set_state(State::Paused, services))?;
        }
        Ok(())
    }
}
