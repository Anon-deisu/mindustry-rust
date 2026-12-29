// Source: core/src/mindustry/ui/{Minimap.java,fragments/MinimapFragment.java}
// Source: core/src/mindustry/core/Control.java (indicators)
// Source: core/src/mindustry/input/DesktopInput.java (minimap binding)
use super::Application;
use crate::native_draw_group;
use mindustry::{
    arc::{
        events::EventListener,
        graphics::Color,
        math::{Vec2, geom::Rect},
    },
    core::simulation_events::{SimulationEventBus, SimulationEvents},
    game::{
        AttackIndicators, MarkerChannel,
        event_type::{BuildDamageEvent, ResetEvent},
    },
    graphics::{
        Layer,
        draw::{FontKind, align},
        minimap_renderer::{MinimapDrawContext, MinimapRegion},
    },
    input::{Binding, Key, TouchEvent, TouchPhase},
    ui::{
        UiInput,
        fragments::minimap_fragment::{MinimapAction as FullAction, MinimapFragment},
        minimap::{Minimap, MinimapAction},
    },
};
use std::{cell::RefCell, collections::BTreeMap, error::Error, io, rc::Rc};

struct TouchPoint {
    current: [f32; 2],
    initial: [f32; 2],
    tap: bool,
    slot: u8,
}
#[derive(Default)]
pub(super) struct NativeMinimapState {
    indicators: Rc<RefCell<AttackIndicators>>,
    touches: BTreeMap<usize, TouchPoint>,
    pinch_distance: Option<f32>,
    mini_touch: Option<usize>,
    last_tap: Option<(u64, [f32; 2], u8)>,
    tap_count: usize,
}
impl NativeMinimapState {
    pub(super) fn cancel_touch(&mut self) {
        self.touches.clear();
        self.pinch_distance = None;
        self.mini_touch = None;
        self.last_tap = None;
        self.tap_count = 0;
    }

    pub(super) fn update_indicators(&self, delta: f32) {
        self.indicators.borrow_mut().update(delta);
    }
}

pub(super) fn register_control_indicators(events: &SimulationEventBus, state: &NativeMinimapState) {
    let indicators = Rc::clone(&state.indicators);
    events.on(&EventListener::<SimulationEvents, BuildDamageEvent>::new(
        move |_, context, event| {
            let build = context.building(event.build.as_ref().unwrap());
            if build.team
                == context
                    .players
                    .player(context.local_player_id.unwrap())
                    .team
            {
                indicators.borrow_mut().add(build.tile_x(), build.tile_y());
            }
            Ok(())
        },
    ));
    let indicators = Rc::clone(&state.indicators);
    events.on(&EventListener::<SimulationEvents, ResetEvent>::new(
        move |_, _, _| {
            indicators.borrow_mut().clear();
            Ok(())
        },
    ));
}

impl Application {
    fn minimap_screen(&self) -> ([f32; 2], f32, [i32; 2], [f32; 2]) {
        let window = &self.native.as_ref().unwrap().window;
        let size = window.inner_size();
        (
            [size.width as f32, size.height as f32],
            window.scale_factor() as f32 * self.ui_scale,
            [self.logic.world.width(), self.logic.world.height()],
            [
                self.ui.menu.platform.margin_left,
                self.ui.menu.platform.margin_bottom,
            ],
        )
    }
    fn mini_screen(&self) -> [f32; 2] {
        let (screen, _, _, _) = self.minimap_screen();
        [
            screen[0] - self.ui.menu.platform.margin_right,
            screen[1] - self.ui.menu.platform.margin_top,
        ]
    }
    fn mini_visible(&self) -> bool {
        self.logic.state.is_game()
            && self.ui.hud.shown()
            && self.ui.settings.settings.get_bool("minimap")
    }
    pub(super) fn native_minimap_has_mouse(&self) -> bool {
        self.native_minimap_contains(self.input.pointer)
    }
    pub(super) fn native_minimap_contains(&self, point: [f32; 2]) -> bool {
        if !self.logic.state.is_game() {
            return false;
        }
        if self.ui.minimapfrag.shown() {
            return true;
        }
        let (_, scale, _, _) = self.minimap_screen();
        self.mini_visible()
            && Minimap::bounds(self.mini_screen(), scale)
                .contains(point[0], point[1])
    }
    pub(super) fn native_minimap_pointer_down_handled(&self, button: Key) -> bool {
        if !self.logic.state.is_game() {
            return false;
        }
        if self.ui.minimapfrag.shown() {
            return true;
        }
        if !self.mini_visible() {
            return false;
        }
        let (_, scale, _, _) = self.minimap_screen();
        let b = match button {
            Key::MouseLeft => Minimap::bounds(self.mini_screen(), scale),
            Key::MouseRight => Minimap::image_bounds(self.mini_screen(), scale),
            _ => return false,
        };
        b.contains(self.input.pointer[0], self.input.pointer[1])
    }
    fn toggle_native_minimap(&mut self) {
        let (screen, scale, world, _) = self.minimap_screen();
        let player = self.logic.players.player(self.local_player_id);
        let center = if player.dead(&self.logic.world, &self.logic.units) {
            [self.camera.x, self.camera.y]
        } else {
            [player.x, player.y]
        };
        let available = self
            .native
            .as_ref()
            .unwrap()
            .renderer
            .minimap_texture()
            .is_some();
        self.ui
            .minimapfrag
            .toggle(available, screen, scale, world, center);
        self.ui.minimapfrag.pointer_position(self.input.pointer);
    }
    pub(super) fn minimap_pan_camera(&mut self, position: Vec2) {
        let cutscene = self.native_launch.renderer.is_cutscene();
        let target = if self.mobile_input.is_some() {
            (!self.desktop_input.handler.locked(cutscene)).then_some(position)
        } else {
            self.desktop_input.pan_camera(position, cutscene)
        };
        if let Some(position) = target {
            self.camera.x = position.x;
            self.camera.y = position.y;
        }
    }
    pub(super) fn send_pointer_ping(
        &mut self,
        map_position: Option<[f32; 2]>,
        text: Option<&str>,
    ) -> io::Result<()> {
        let [x, y] = map_position.unwrap_or_else(|| {
            let size = self.native.as_ref().unwrap().window.inner_size();
            self.camera
                .world_point(self.input.pointer, size.width, size.height)
        });
        self.submit_location_ping(x, y, text)
    }
    pub(super) fn update_native_minimap_input(&mut self, mouse_captured: bool) -> io::Result<()> {
        if !self.logic.state.is_game() {
            return Ok(());
        }
        let field =
            self.native_text_focus() || self.ui.config.has_keyboard_focus() || self.ui.chat.shown;
        if self.mobile_input.is_none()
            && !self.ui.has_dialog()
            && !field
            && self.input.tap(&self.bindings, Binding::Minimap)
        {
            self.toggle_native_minimap();
        }
        if self.ui.minimapfrag.shown() && self.input.tap(&self.bindings, Binding::Menu) {
            self.ui.minimapfrag.hide();
        }
        if !self.ui.has_dialog()
            && !field
            && (self.ui.minimapfrag.shown() || self.mobile_input.is_none() && !mouse_captured)
            && self.input.tap(&self.bindings, Binding::Ping)
        {
            let map_position = self.ui.minimapfrag.shown().then(|| {
                let (screen, scale, world, margins) = self.minimap_screen();
                let p = self
                    .ui
                    .minimapfrag
                    .convert(self.input.pointer, screen, scale, world, margins);
                [p.x, p.y]
            });
            if self.input.ctrl() {
                self.ui.menus.ping_text_input(map_position);
            } else {
                self.send_pointer_ping(map_position, None)?;
            }
        }
        Ok(())
    }
    pub(super) fn input_native_minimap(&mut self, event: &UiInput) -> io::Result<bool> {
        if !self.logic.state.is_game() || self.ui.has_dialog() {
            return Ok(false);
        }
        let (screen, scale, world, margins) = self.minimap_screen();
        if self.ui.minimapfrag.shown() {
            if matches!(event, UiInput::KeyEscape | UiInput::Scroll { .. })
                && (self.ui.chat.shown
                    || self.native_text_focus()
                    || self.ui.config.has_keyboard_focus())
            {
                return Ok(false);
            }
            if let Some(action) = self
                .ui
                .minimapfrag
                .input(event, screen, scale, world, margins)
            {
                match action {
                    FullAction::PanCamera(p) => self.minimap_pan_camera(p),
                }
            }
            return Ok(matches!(
                event,
                UiInput::PointerMoved { .. }
                    | UiInput::PointerDown
                    | UiInput::PointerUp
                    | UiInput::PointerRightDown
                    | UiInput::PointerRightUp
                    | UiInput::Scroll { .. }
                    | UiInput::KeyEscape
            ));
        }
        if !self.mini_visible() {
            return Ok(false);
        }
        let screen = self.mini_screen();
        let uv = self
            .native
            .as_mut()
            .unwrap()
            .renderer
            .minimap
            .get_region(&self.logic.world, [self.camera.x, self.camera.y])
            .map(|r| r.uv);
        let (consumed, action) =
            self.ui
                .minimap
                .input(event, screen, scale, world, uv, self.ui.hud.mobile);
        match action {
            Some(MinimapAction::Toggle) => self.toggle_native_minimap(),
            Some(MinimapAction::PanCamera(p)) => self.minimap_pan_camera(p),
            Some(MinimapAction::ZoomBy(amount)) => self
                .native
                .as_mut()
                .unwrap()
                .renderer
                .minimap
                .zoom_by(amount, &self.logic.world),
            Some(MinimapAction::SetZoom(amount)) => self
                .native
                .as_mut()
                .unwrap()
                .renderer
                .minimap
                .set_zoom(amount, &self.logic.world),
            None => {}
        }
        Ok(consumed)
    }
    pub(super) fn touch_native_minimap(&mut self, touch: TouchEvent) -> io::Result<bool> {
        let owned = self.native_minimap.touches.contains_key(&touch.pointer);
        let existing_focus = owned || self.native_minimap.mini_touch == Some(touch.pointer);
        if !existing_focus && (!self.logic.state.is_game() || self.ui.has_dialog()) {
            return Ok(false);
        }
        let (screen, scale, world, margins) = self.minimap_screen();
        let point = touch.position;
        let mini_owned = self.native_minimap.mini_touch == Some(touch.pointer);
        if mini_owned || (!self.ui.minimapfrag.shown() && !owned) {
            if !mini_owned
                && (!self.mini_visible()
                    || touch.phase != TouchPhase::Down
                    || self.native_minimap.mini_touch.is_some())
            {
                return Ok(false);
            }
            let event = match touch.phase {
                TouchPhase::Down => UiInput::PointerDown,
                TouchPhase::Up => UiInput::PointerUp,
                TouchPhase::Drag => UiInput::PointerMoved {
                    x: point[0],
                    y: point[1],
                },
                TouchPhase::Cancel => {
                    self.ui.minimap.cancel_pointer();
                    self.native_minimap.mini_touch = None;
                    return Ok(true);
                }
            };
            let screen = self.mini_screen();
            let uv = self
                .native
                .as_mut()
                .unwrap()
                .renderer
                .minimap
                .get_region(&self.logic.world, [self.camera.x, self.camera.y])
                .map(|r| r.uv);
            if touch.phase != TouchPhase::Drag {
                self.ui.minimap.pointer_position(point);
            }
            let (consumed, action) =
                self.ui
                    .minimap
                    .input(&event, screen, scale, world, uv, self.ui.hud.mobile);
            if touch.phase == TouchPhase::Down && consumed {
                self.native_minimap.mini_touch = Some(touch.pointer);
            }
            if touch.phase == TouchPhase::Up {
                self.native_minimap.mini_touch = None;
            }
            match action {
                Some(MinimapAction::Toggle) => self.toggle_native_minimap(),
                Some(MinimapAction::PanCamera(p)) => self.minimap_pan_camera(p),
                Some(MinimapAction::SetZoom(amount)) => self
                    .native
                    .as_mut()
                    .unwrap()
                    .renderer
                    .minimap
                    .set_zoom(amount, &self.logic.world),
                Some(MinimapAction::ZoomBy(amount)) => self
                    .native
                    .as_mut()
                    .unwrap()
                    .renderer
                    .minimap
                    .zoom_by(amount, &self.logic.world),
                None => {}
            }
            return Ok(consumed);
        }
        if touch.phase == TouchPhase::Down && self.native_minimap.touches.len() == 2 {
            return Ok(false);
        }
        if touch.phase != TouchPhase::Down && !owned {
            return Ok(false);
        }
        match touch.phase {
            TouchPhase::Down => {
                let slot = if self.native_minimap.touches.values().any(|p| p.slot == 0) {
                    1
                } else {
                    0
                };
                self.native_minimap.touches.insert(
                    touch.pointer,
                    TouchPoint {
                        current: point,
                        initial: point,
                        tap: !MinimapFragment::back_bounds(screen, scale)
                            .contains(point[0], point[1]),
                        slot,
                    },
                );
                if self.native_minimap.touches.len() == 2 {
                    let mut points = self.native_minimap.touches.values_mut();
                    let a = points.next().unwrap();
                    a.tap = false;
                    let a = a.current;
                    let b = points.next().unwrap();
                    b.tap = false;
                    self.native_minimap.pinch_distance =
                        Some((a[0] - b.current[0]).hypot(a[1] - b.current[1]));
                } else {
                    self.ui.minimapfrag.input(
                        &UiInput::PointerMoved {
                            x: point[0],
                            y: point[1],
                        },
                        screen,
                        scale,
                        world,
                        margins,
                    );
                    self.ui
                        .minimapfrag
                        .input(&UiInput::PointerDown, screen, scale, world, margins);
                }
            }
            TouchPhase::Drag => {
                let p = self.native_minimap.touches.get_mut(&touch.pointer).unwrap();
                p.current = point;
                if (point[0] - p.initial[0]).abs() >= 20.0
                    || (point[1] - p.initial[1]).abs() >= 20.0
                {
                    p.tap = false;
                }
                if let Some(initial) = self.native_minimap.pinch_distance {
                    let mut points = self.native_minimap.touches.values();
                    let a = points.next().unwrap().current;
                    let b = points.next().unwrap().current;
                    self.ui
                        .minimapfrag
                        .pinch(initial, (a[0] - b[0]).hypot(a[1] - b[1]));
                } else {
                    self.ui.minimapfrag.input(
                        &UiInput::PointerMoved {
                            x: point[0],
                            y: point[1],
                        },
                        screen,
                        scale,
                        world,
                        margins,
                    );
                }
            }
            TouchPhase::Up | TouchPhase::Cancel => {
                let p = self.native_minimap.touches.remove(&touch.pointer).unwrap();
                self.native_minimap.pinch_distance = None;
                if touch.phase == TouchPhase::Cancel {
                    self.ui.minimapfrag.cancel_pointer();
                } else {
                    self.ui.minimapfrag.pointer_position(point);
                    self.ui
                        .minimapfrag
                        .input(&UiInput::PointerUp, screen, scale, world, margins);
                }
                if let Some(remaining) = self.native_minimap.touches.values().next() {
                    self.ui.minimapfrag.resume_pan(remaining.current);
                }
                if touch.phase == TouchPhase::Up
                    && p.tap
                    && (point[0] - p.initial[0]).abs() < 20.0
                    && (point[1] - p.initial[1]).abs() < 20.0
                {
                    let now = touch.time_ns;
                    let repeated =
                        self.native_minimap
                            .last_tap
                            .is_some_and(|(time, previous, id)| {
                                id == p.slot
                                    && now - time <= 400_000_000
                                    && (previous[0] - point[0]).abs() < 20.0
                                    && (previous[1] - point[1]).abs() < 20.0
                            });
                    self.native_minimap.tap_count = if repeated {
                        self.native_minimap.tap_count + 1
                    } else {
                        1
                    };
                    self.native_minimap.last_tap = Some((now, point, p.slot));
                    if self.ui.hud.mobile && self.native_minimap.tap_count == 2 {
                        let p = self.ui.minimapfrag.convert(
                            [point[0] - margins[0], point[1] - margins[1]],
                            screen,
                            scale,
                            world,
                            margins,
                        );
                        self.submit_location_ping(p.x, p.y, None)?;
                    }
                }
            }
        }
        Ok(true)
    }
    pub(super) fn draw_native_minimap(&mut self) -> Result<(), Box<dyn Error>> {
        if !self.logic.state.is_game() {
            return Ok(());
        }
        // Primitive::Minimap stores an index into the renderer-owned submission
        // table. The DrawList is rebuilt every frame, so retain only this
        // frame's submissions before assigning the first index.
        self.native
            .as_mut()
            .unwrap()
            .renderer
            .clear_minimap_submissions();
        let (screen, scale, world, _) = self.minimap_screen();
        let full = self.ui.minimapfrag.shown();
        if !full && !self.mini_visible() {
            return Ok(());
        }
        self.draw_list.reset();
        self.draw_list.z = Layer::MAX + 1.0;
        let bounds = if full {
            self.draw_list.color = Color::BLACK;
            self.draw_list.rect(0.0, 0.0, screen[0], screen[1]);
            self.draw_list.color = Color::WHITE;
            self.ui.minimapfrag.bounds(screen, scale, world)
        } else {
            let b = Minimap::bounds(self.mini_screen(), scale);
            self.draw_list.nine_patch("pane", b.rect(), scale);
            let b = Minimap::image_bounds(self.mini_screen(), scale);
            Rect::new(b.x, b.y, b.width, b.height)
        };
        let region = if full {
            self.native
                .as_ref()
                .unwrap()
                .renderer
                .minimap_texture()
                .map(|_| MinimapRegion {
                    uv: [0.0, 0.0, 1.0, 1.0],
                })
        } else {
            self.native
                .as_mut()
                .unwrap()
                .renderer
                .minimap
                .get_region(&self.logic.world, [self.camera.x, self.camera.y])
        };
        if let Some(region) = region {
            let view = self.camera.view(screen[0] as u32, screen[1] as u32);
            let spawn_icon = self.native.as_ref().unwrap().renderer.icon_region("units");
            let running_objectives = native_draw_group::prepare_markers(
                &mut self.logic,
                &self.native.as_ref().unwrap().renderer,
                &self.ui,
                MarkerChannel::Minimap,
                &self.planets.all,
                &self.sector_presets.all,
            );
            let planets = &self.planets.all;
            let presets = &self.sector_presets.all;
            let frame = {
                let indicators = self.native_minimap.indicators.borrow();
                let context = MinimapDrawContext {
                    logic: &self.logic,
                    player_team: self.logic.players.player(self.local_player_id).team,
                    camera: [self.camera.x, self.camera.y],
                    camera_bounds: Rect::new(
                        view.x - view.width / 2.0,
                        view.y - view.height / 2.0,
                        view.width,
                        view.height,
                    ),
                    bounds,
                    full_view: full,
                    ui_scale: scale,
                    network_active: self.net.active(),
                    show_pings: self.ui.settings.settings.get_bool_or("showpings", true),
                    mobile: self.ui.hud.mobile,
                    time: self.logic.time.time,
                    global_time: self.logic.time.global_time,
                    indicators: indicators.list(),
                    spawn_icon: &spawn_icon,
                    running_objectives: &running_objectives,
                };
                self.native
                    .as_mut()
                    .unwrap()
                    .renderer
                    .prepare_minimap_entities(&context, |marker, _, draw, assets| {
                        native_draw_group::MarkerScene {
                            logic: &self.logic,
                            assets,
                            planets,
                            presets,
                            camera_scale: self.camera.scale,
                            pixelate: self.ui.settings.settings.get_bool("pixelate"),
                        }
                        .draw(marker, MarkerChannel::Minimap, draw);
                    })
            };
            if !full {
                self.draw_list
                    .push_clip([bounds.x, bounds.y, bounds.width, bounds.height]);
            }
            self.native.as_mut().unwrap().renderer.submit_minimap(
                region,
                [bounds.x, bounds.y, bounds.width, bounds.height],
                frame,
                &mut self.draw_list,
            );
            if !full {
                self.draw_list.pop_clip();
            }
        }
        if full {
            let icon_size = self.native.as_ref().unwrap().renderer.glyph_min_size(
                mindustry::ui::fonts::icon_code("leftOpen").unwrap(),
                FontKind::Icon,
            );
            self.ui.minimapfrag.draw_controls(
                &mut self.draw_list,
                screen,
                scale,
                &self.ui.bundle,
                &self.ui.styles,
                icon_size,
            );
        } else {
            let show_position = self.ui.settings.settings.get_bool("position");
            let show_mouse = self.ui.settings.settings.get_bool("mouseposition");
            if show_position || show_mouse {
                let player = self.logic.players.player(self.local_player_id);
                let mut text = String::new();
                if show_position {
                    text.push_str(&format!(
                        "{},{}\n",
                        mindustry::core::World::to_tile(player.x),
                        mindustry::core::World::to_tile(player.y)
                    ));
                }
                if show_mouse {
                    let point = self.camera.world_point(
                        self.input.pointer,
                        screen[0] as u32,
                        screen[1] as u32,
                    );
                    text.push_str(&format!(
                        "[lightgray]{},{}",
                        mindustry::core::World::to_tile(point[0]),
                        mindustry::core::World::to_tile(point[1])
                    ));
                }
                let b = Minimap::bounds(self.mini_screen(), scale);
                self.draw_list.text(
                    text,
                    [b.x + b.width / 2.0, b.y],
                    scale,
                    0.0,
                    align::TOP,
                    FontKind::Outline,
                );
            }
        }
        self.draw_list.reset();
        Ok(())
    }
}
