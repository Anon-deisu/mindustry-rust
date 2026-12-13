// Source: core/src/mindustry/input/MobileInput.java; Arc input/GestureDetector.java.
// Native host dispatch around the one selected controller and canonical frame.
use crate::{Application, ClientControl, UiInput, UiAction, client_input::{Touch, TouchPhase},
    mobile_gestures::MobileGesture, native_mobile_input::MobileGestureView};
use mindustry::{arc::math::Vec2, core::runtime_context::UnitFrameContext,
    graphics::draw::FontKind, input::{Binding, mobile_input::MobileUiView}};
use std::{error::Error, time::Instant};

impl Application {
    pub(super) fn mobile_ui_view(&self) -> MobileUiView {
        let native = self.native.as_ref().unwrap();
        let scale = self.ui_scale;
        MobileUiView {
            scale,
            placement_origin: self.ui.placement.mobile_controls_origin(),
            placement_visible: self.ui.hud.shown() && self.ui.placement.mobile_controls_visible(),
            margin_bottom: self.ui.menu.platform.margin_bottom,
            console_shown: self.ui.console.shown(),
            logic_hide_hud: self.input_controller.handler().cutscene.hide_hud(),
            editor_blocks_shown: self.ui.editor.shown,
            editor: self.logic.state.rules.borrow().editor,
            command_icon_size: native.renderer.glyph_min_size(mindustry::ui::fonts::icon_code("units").unwrap(), FontKind::Icon),
            queue_icon_size: native.renderer.glyph_min_size(mindustry::ui::fonts::icon_code("rightOpen").unwrap(), FontKind::Icon),
        }
    }
    pub(super) fn mark_mobile_ui_consumed(&mut self) {
        if let Some(mobile) = self.input_controller.as_mobile_mut() {
            mobile.cancel_world_gesture();
            self.mobile_ui_consumed = true;
        }
    }
    pub(super) fn cancel_mobile_input(&mut self) {
        self.ui.planet_dialog.cancel_touch();
        self.ui.editor.pinch.cancel();
        self.ui.wave_info.graph.cancel_touch_focus();
        if let Some(mobile) = self.input_controller.as_mobile_mut() {
            mobile.focus_lost();
        }
        self.mobile_ui_consumed = false;
    }
    pub(super) fn poll_mobile_long_press(&mut self) -> Result<(), Box<dyn Error>> {
        let gesture = self.input_controller.as_mobile_mut()
            .and_then(|mobile| mobile.poll_long_press(Instant::now()));
        if let Some(gesture) = gesture {
            if !self.mobile_ui_consumed { self.dispatch_mobile_gesture(gesture)?; }
        }
        Ok(())
    }
    pub(super) fn touch_mobile(&mut self, touch: Touch, control: &ClientControl) -> Result<(), Box<dyn Error>> {
        self.poll_mobile_long_press()?;
        let height = self.native.as_ref().unwrap().surface.inner_size().height as f32;
        let gestures = self.input_controller.as_mobile_mut().unwrap().touch(touch, height, Instant::now());
        // NativeMobileInput is the sole native-ID/Y-coordinate translator.
        // Scene receives primary input first, then world listeners see its ownership.
        for gesture in &gestures {
            let campaign = self.ui.planet_dialog.shown && !self.ui.research_dialog.shown
                && !self.ui.content_info.shown && !self.ui.database.shown && !self.ui.settings.shown
                && !self.ui.loading.captures_input() && self.ui.error_message.text.is_none()
                && !self.ui.menus.shown() && !self.ui.full_text.shown && !self.ui.difficulty_guide.shown;
            if campaign && self.ui.planet_dialog.accepts_map_touches() {
                let dialog = &mut self.ui.planet_dialog;
                let planet = &self.planets.all[dialog.state.planet as usize];
                match *gesture {
                    MobileGesture::TouchDown { pointer, point } if pointer < 2 => {
                        dialog.touch_down(pointer, point);
                    }
                    MobileGesture::TouchDragged { pointer, point } if pointer < 2 => {
                        if dialog.touch_dragged(pointer, point, planet) {
                            if pointer == 0 {
                                self.input.pointer = point;
                                self.input_controller.as_mobile_mut().unwrap().pointer = point;
                            }
                            continue;
                        }
                    }
                    MobileGesture::TouchUp { pointer, point, cancelled, .. } if pointer < 2 => {
                        if cancelled {
                            dialog.cancel_touch();
                        } else {
                            dialog.touch_up(pointer, point, planet);
                        }
                    }
                    _ => {}
                }
            }
            let wave = self.ui.wave_info.shown && !self.ui.loading.captures_input()
                && self.ui.error_message.text.is_none() && !self.ui.menus.shown()
                && !self.ui.logic_dialog.shown && !self.ui.content_info.shown;
            if wave || self.ui.editor_scene_active() {
                let pinch = if wave { &mut self.ui.wave_info.graph.pinch } else { &mut self.ui.editor.pinch };
                match *gesture {
                    MobileGesture::TouchDown { pointer, point } if pointer < 2 => pinch.down(pointer, point),
                    MobileGesture::TouchDragged { pointer, point } if pointer < 2 => {
                        if let Some((initial, distance)) = pinch.drag(pointer, point) {
                            let primary = self.input_controller.as_mobile().unwrap().pointer;
                            let zoomed = if wave {
                                self.ui.wave_info.graph.pinch_drag(initial, distance, primary)
                            } else {
                                self.ui.editor.pinch_zoom(initial, distance, primary)
                            };
                            if zoomed {
                                self.input.pointer = primary;
                                continue;
                            }
                        }
                    }
                    MobileGesture::TouchUp { pointer, cancelled, .. } if pointer < 2 => {
                        if cancelled {
                            pinch.cancel();
                        } else if pinch.up(pointer) && wave {
                            self.ui.wave_info.graph.touch_up();
                        }
                    }
                    _ => {}
                }
            }
            let (point, event) = match *gesture {
                MobileGesture::TouchDown {pointer: 0, point} => {
                    self.mobile_ui_consumed = false;
                    (point, Some(UiInput::PointerDown))
                }
                MobileGesture::TouchDragged {pointer: 0, point} => (point, Some(UiInput::PointerMoved {x:point[0],y:point[1]})),
                MobileGesture::TouchUp {pointer: 0, point, cancelled: false, ..} => (point, Some(UiInput::PointerUp)),
                MobileGesture::TouchUp {pointer: 0, point, cancelled: true, ..} => {
                    self.cancel_performance_overlay_pointer();
                    self.cancel_plan_config_pointer();
                    self.ui.cancel_menu_pointer();
                    self.input_controller.as_mobile_mut().unwrap().controller.cancel_ui_touch();
                    self.touch_native_minimap_at(&touch, point)?;
                    (point, None)
                }
                MobileGesture::TouchDown {point, ..}
                | MobileGesture::TouchDragged {point, ..}
                | MobileGesture::TouchUp {point, ..} if self.mobile_ui_consumed => {
                    self.touch_native_minimap_at(&touch, point)?;
                    continue;
                }
                _ => continue,
            };
            self.input.pointer = point;
            self.input_controller.as_mobile_mut().unwrap().pointer = point;
            if let Some(event) = event {
                if self.input_performance_overlay(&event) {
                    if event == UiInput::PointerDown { self.mark_mobile_ui_consumed(); }
                } else if self.touch_native_minimap_at(&touch, point)? {
                    if event == UiInput::PointerDown { self.mark_mobile_ui_consumed(); }
                } else if self.logic.state.is_menu() && !self.ui.has_dialog() {
                    use mindustry::ui::menu_builder::PaneTouchPhase;
                    let phase = match touch.phase {
                        TouchPhase::Started => PaneTouchPhase::Started,
                        TouchPhase::Moved => PaneTouchPhase::Moved,
                        TouchPhase::Ended => PaneTouchPhase::Ended,
                        TouchPhase::Cancelled => PaneTouchPhase::Cancelled,
                    };
                    self.mark_mobile_ui_consumed();
                    self.ui.prepare(self.native.as_ref().unwrap().renderer.font_metrics());
                    let actions = self.ui.input_menu_touch(touch.id, point, phase);
                    self.dispatch_ui_actions(actions, control);
                    self.sync_native_text_focus();
                } else {
                    if (campaign || wave || self.ui.editor.shown)
                        && matches!(event, UiInput::PointerDown | UiInput::PointerUp)
                    {
                        self.ui_input_unhandled(UiInput::PointerMoved { x: point[0], y: point[1] }, control);
                    }
                    self.ui_input_unhandled(event, control);
                }
                self.touch_native_tooltips_at(touch, point);
            }
        }
        // Keep ownership through the entire ordered detector + raw TouchUp batch.
        for gesture in gestures {
            if !self.mobile_ui_consumed { self.dispatch_mobile_gesture(gesture)?; }
        }
        let actions = self.ui.config.take_actions().into_iter().map(UiAction::BuildingConfig).collect();
        self.dispatch_ui_actions(actions, control);
        self.flush_native_unlock_events()?;
        if !self.input_controller.as_mobile().unwrap().touched_primary() {
            self.mobile_ui_consumed = false;
        }
        Ok(())
    }
    fn dispatch_mobile_gesture(&mut self, gesture: MobileGesture) -> Result<(), Box<dyn Error>> {
        if !self.logic.state.is_game() { return Ok(()); }
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let projection = self.camera.pixelated_view
            .unwrap_or_else(|| self.camera.display_view(size.width, size.height));
        let camera_size = self.camera.view(size.width, size.height);
        let mut camera = Vec2::new(self.camera.x, self.camera.y);
        let scene_has_mouse = self.mobile_ui_consumed || self.performance_overlay.captures_pointer(self.input.pointer)
            || self.native_world_mouse_captured();
        let scene_has_dialog = self.ui.has_dialog() || self.ui.minimapfrag.shown();
        let scene_has_keyboard = scene_has_dialog || self.native_text_focus() || self.ui.chat.shown
            || self.ui.console.shown() || self.ui.config.has_keyboard_focus()
            || self.input_controller.handler().plan_config.borrow().has_keyboard_focus();
        let mut view = MobileGestureView {
            camera: &mut camera, camera_size: Vec2::new(camera_size.width, camera_size.height),
            projection, screen_size: Vec2::new(size.width as f32, size.height as f32),
            renderer_scale: self.camera.target_scale,
            scene_has_mouse, scene_has_dialog, scene_has_keyboard,
            renderer_is_cutscene: self.native_launch.renderer.is_cutscene(),
            double_tap_mine: self.ui.settings.settings.get_bool("doubletapmine"),
            diagonal: self.input.down(&self.bindings, Binding::DiagonalPlacement),
            swap_diagonal: self.ui.settings.settings.get_bool("swapdiagonal"),
            conveyor_pathfinding: self.ui.settings.settings.get_bool("conveyorpathfinding"),
            block_replace: self.ui.settings.settings.get_bool("blockreplace"),
        };
        let visibility = crate::visibility(&self.logic);
        let advanced = crate::advanced_launch_unlocked(&self.logic);
        let player = self.logic.players.player(self.local_player_id).reference.clone();
        let output = self.with_input_simulation(|controller, _, _, config, inventory, unlock_events, logic, services| {
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                detached_turrets: Vec::new(), weather: &mut logic.weather, state: &mut logic.state,
                paths: &mut logic.pathfinder, fog: &mut logic.fog, players: &mut logic.players,
                effects: &mut logic.effects, spawner: &mut logic.spawner, unit_physics: &mut logic.physics, services,
            };
            controller.as_mobile_mut().unwrap().dispatch(gesture, &mut view, &player,
                &mut logic.world, &mut logic.units, &mut logic.combat, &mut frame,
                &visibility, advanced, mindustry::content::Planets::SUN, config, inventory, unlock_events)
        })?;
        self.camera.x = camera.x;
        self.camera.y = camera.y;
        if let Some(scale) = output.renderer_scale {
            let settings = &self.ui.settings.settings;
            let (min, max) = if self.input_controller.handler().cutscene.active() {
                (1.5 * self.ui_scale, mindustry::arc::math::Mathf::round(6.0 * self.ui_scale) as f32)
            } else {
                (1.5 / settings.get_float_or("minzoomingamemultiplier", 1.0) * self.ui_scale,
                 mindustry::arc::math::Mathf::round(6.0 * settings.get_float_or("maxzoomingamemultiplier", 1.0) * self.ui_scale) as f32)
            };
            self.camera.target_scale = mindustry::arc::math::Mathf::clamp_range(scale, min, max);
        }
        for point in output.pings { self.submit_location_ping_optional(point.x, point.y, None)?; }
        Ok(())
    }
}
