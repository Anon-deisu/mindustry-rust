// Source: core/src/mindustry/ui/{Minimap.java,fragments/MinimapFragment.java}
// Source: core/src/mindustry/core/Control.java (indicators)
// Source: core/src/mindustry/input/DesktopInput.java (minimap binding)
use super::Application;
use crate::native_draw_group;
use mindustry::{
    arc::{
        events::EventListener,
        graphics::Color,
        math::{Mathf, Vec2, geom::Rect},
    },
    core::simulation_events::{SimulationEventBus, SimulationEvents},
    game::{
        AttackIndicators,
        event_type::{BuildDamageEvent, ResetEvent},
        objective_markers::{MarkerKind, ObjectiveMarker, TextureReference},
    },
    graphics::{
        Layer,
        draw::{DrawList, FontKind, align},
        minimap_renderer::{MinimapDrawContext, MinimapRegion},
    },
    input::{Binding, Key},
    ui::{
        UiInput,
        fragments::minimap_fragment::MinimapAction as FullAction,
        minimap::{Minimap, MinimapAction},
    },
};
use std::{cell::RefCell, collections::BTreeMap, error::Error, io, rc::Rc, time::Instant};

struct TouchPoint {
    current: [f32; 2],
    initial: [f32; 2],
    tap: bool,
    slot: u8,
}
#[derive(Default)]
pub(super) struct NativeMinimapState {
    indicators: Rc<RefCell<AttackIndicators>>,
    touches: BTreeMap<u64, TouchPoint>,
    pinch_distance: Option<f32>,
    mini_touch: Option<u64>,
    last_tap: Option<(Instant, [f32; 2], u8)>,
    tap_count: usize,
}
impl NativeMinimapState {
    pub(super) fn update_indicators(&self, delta: f32) {
        self.indicators.borrow_mut().update(delta);
    }
}

/// Objective markers share the minimap world transform, so their geometry can
/// be submitted directly to the overlay list. Texture and quad markers are
/// atlas dependent; named texture markers still resolve through Sprite while
/// unsupported dynamic holders remain absent instead of becoming placeholders.
fn draw_minimap_marker(
    marker: &ObjectiveMarker,
    draw: &mut DrawList,
    global_time: f32,
    logic: &mindustry::core::Logic,
    regions: &dyn mindustry::graphics::draw::RegionSource,
    planets: &[mindustry::type_::Planet],
    presets: &[mindustry::type_::SectorPreset],
) {
    draw.z = marker.common.draw_layer;
    match &marker.kind {
        MarkerKind::ShapeText(value) => {
            draw_marker_polygon(
                draw,
                value.pos.x,
                value.pos.y,
                value.sides,
                value.radius,
                value.rotation,
                value.color,
                false,
            );
            if value.font_size != 0.0 {
                draw.color = value.color;
                let text = value.fetched_text.as_deref().unwrap_or(&value.text);
                draw.text(
                    text,
                    [value.pos.x, value.pos.y + value.radius + value.text_height],
                    value.font_size,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
        }
        MarkerKind::Point(value) => {
            let fin = 1.0 - (1.0 - (global_time / 100.0) % 1.0).powi(2);
            draw_marker_polygon(
                draw,
                value.pos.x,
                value.pos.y,
                11,
                value.radius * mindustry::world::TILE_SIZE * fin,
                0.0,
                value.color,
                false,
            );
        }
        MarkerKind::Shape(value) => {
            let sides = value.sides.max(3);
            if value.fill {
                let mut points = vec![[value.pos.x, value.pos.y]];
                let span = value.end_angle - value.start_angle;
                for i in 0..=sides {
                    let angle = value.rotation + value.start_angle + span * i as f32 / sides as f32;
                    points.push([
                        value.pos.x + Mathf::cos_deg(angle) * value.radius,
                        value.pos.y + Mathf::sin_deg(angle) * value.radius,
                    ]);
                }
                draw.color = value.color;
                draw.push(mindustry::graphics::draw::Primitive::Polygon(points));
            } else {
                draw_marker_polygon(
                    draw,
                    value.pos.x,
                    value.pos.y,
                    sides,
                    value.radius,
                    value.rotation + value.start_angle,
                    value.color,
                    true,
                );
            }
        }
        MarkerKind::Text(value) => {
            if value.font_size != 0.0 {
                draw.color = Color::WHITE;
                let text = value.fetched_text.as_deref().unwrap_or(&value.text);
                draw.text(
                    text,
                    [value.pos.x, value.pos.y],
                    value.font_size,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
        }
        MarkerKind::Line(value) => {
            draw.color = value.color1;
            draw.stroke = value.stroke.max(1.0);
            draw.line(
                [value.pos.x, value.pos.y],
                [value.end_pos.x, value.end_pos.y],
            );
        }
        MarkerKind::Texture(value) => {
            draw.color = value.color;
            let mut resolve = |texture: &TextureReference| {
                native_draw_group::resolve_marker_texture(logic, regions, planets, presets, texture)
            };
            marker.draw_world_with_resolver(draw, 1.0, global_time, &mut resolve);
        }
        MarkerKind::Quad(_) => {
            let mut resolve = |texture: &TextureReference| {
                native_draw_group::resolve_marker_texture(logic, regions, planets, presets, texture)
            };
            marker.draw_world_with_resolver(draw, 1.0, global_time, &mut resolve);
        }
        MarkerKind::Light(value) => {
            draw_marker_polygon(
                draw,
                value.pos.x,
                value.pos.y,
                16,
                value.radius,
                0.0,
                value.color,
                true,
            );
        }
    }
    draw.reset();
}

fn draw_marker_polygon(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    sides: i32,
    radius: f32,
    rotation: f32,
    color: Color,
    outline: bool,
) {
    let sides = sides.max(3).min(200);
    let mut points = Vec::with_capacity(sides as usize);
    for i in 0..sides {
        let angle = rotation + 360.0 * i as f32 / sides as f32;
        points.push([
            x + Mathf::cos_deg(angle) * radius,
            y + Mathf::sin_deg(angle) * radius,
        ]);
    }
    draw.color = color;
    if outline {
        draw.stroke = 1.0;
        for i in 0..points.len() {
            draw.line(points[i], points[(i + 1) % points.len()]);
        }
    } else {
        draw.push(mindustry::graphics::draw::Primitive::Polygon(points));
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
        if !self.logic.state.is_game() {
            return false;
        }
        if self.ui.minimapfrag.shown() {
            return true;
        }
        let (_, scale, _, _) = self.minimap_screen();
        self.mini_visible()
            && Minimap::bounds(self.mini_screen(), scale)
                .contains(self.input.pointer[0], self.input.pointer[1])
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
    }
    fn minimap_pan_camera(&mut self, position: Vec2) {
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
    pub(super) fn update_native_minimap_input(&mut self) -> io::Result<()> {
        if !self.logic.state.is_game() {
            return Ok(());
        }
        let field =
            self.native_text_focus() || self.ui.config.has_keyboard_focus() || self.ui.chat.shown;
        if !self.ui.has_dialog() && !field && self.input.tap(&self.bindings, Binding::Minimap) {
            self.toggle_native_minimap();
        }
        if self.ui.minimapfrag.shown() && self.input.tap(&self.bindings, Binding::Menu) {
            self.ui.minimapfrag.hide();
        }
        if self.ui.minimapfrag.shown()
            && !self.ui.has_dialog()
            && !field
            && !self.ui.chat.shown
            && self.input.tap(&self.bindings, Binding::Ping)
        {
            let (screen, scale, world, margins) = self.minimap_screen();
            let p = self
                .ui
                .minimapfrag
                .convert(self.input.pointer, screen, scale, world, margins);
            if self.input.pressed(Key::ControlLeft) || self.input.pressed(Key::ControlRight) {
                let text = self.ui.bundle.resolve("@ping.text").to_owned();
                self.submit_location_ping(p.x, p.y, &text)?;
            } else {
                self.submit_location_ping(p.x, p.y, "")?;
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
            if matches!(event, UiInput::KeyEscape)
                && (self.ui.chat.shown || self.native_text_focus())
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
    pub(super) fn touch_native_minimap(&mut self, touch: &winit::event::Touch) -> io::Result<bool> {
        use winit::event::TouchPhase;
        let owned = self.native_minimap.touches.contains_key(&touch.id);
        let existing_focus = owned || self.native_minimap.mini_touch == Some(touch.id);
        if !existing_focus && (!self.logic.state.is_game() || self.ui.has_dialog()) {
            return Ok(false);
        }
        let (screen, scale, world, margins) = self.minimap_screen();
        let point = [touch.location.x as f32, screen[1] - touch.location.y as f32];
        let mini_owned = self.native_minimap.mini_touch == Some(touch.id);
        if mini_owned || (!self.ui.minimapfrag.shown() && !owned) {
            if !mini_owned
                && (!self.mini_visible()
                    || touch.phase != TouchPhase::Started
                    || self.native_minimap.mini_touch.is_some())
            {
                return Ok(false);
            }
            let event = match touch.phase {
                TouchPhase::Started => UiInput::PointerDown,
                TouchPhase::Ended => UiInput::PointerUp,
                TouchPhase::Moved => UiInput::PointerMoved {
                    x: point[0],
                    y: point[1],
                },
                TouchPhase::Cancelled => {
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
            if touch.phase != TouchPhase::Moved {
                self.ui.minimap.pointer_position(point);
            }
            let (consumed, action) =
                self.ui
                    .minimap
                    .input(&event, screen, scale, world, uv, self.ui.hud.mobile);
            if touch.phase == TouchPhase::Started && consumed {
                self.native_minimap.mini_touch = Some(touch.id);
            }
            if touch.phase == TouchPhase::Ended {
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
        if touch.phase == TouchPhase::Started && self.native_minimap.touches.len() == 2 {
            return Ok(false);
        }
        if touch.phase != TouchPhase::Started && !owned {
            return Ok(false);
        }
        match touch.phase {
            TouchPhase::Started => {
                let slot = if self.native_minimap.touches.values().any(|p| p.slot == 0) {
                    1
                } else {
                    0
                };
                self.native_minimap.touches.insert(
                    touch.id,
                    TouchPoint {
                        current: point,
                        initial: point,
                        tap: true,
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
            TouchPhase::Moved => {
                let p = self.native_minimap.touches.get_mut(&touch.id).unwrap();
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
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let p = self.native_minimap.touches.remove(&touch.id).unwrap();
                self.native_minimap.pinch_distance = None;
                if touch.phase == TouchPhase::Cancelled {
                    self.ui.minimapfrag.cancel_pointer();
                } else {
                    self.ui
                        .minimapfrag
                        .input(&UiInput::PointerUp, screen, scale, world, margins);
                }
                if let Some(remaining) = self.native_minimap.touches.values().next() {
                    self.ui.minimapfrag.resume_pan(remaining.current);
                }
                if touch.phase == TouchPhase::Ended && p.tap {
                    let now = Instant::now();
                    let repeated =
                        self.native_minimap
                            .last_tap
                            .is_some_and(|(time, previous, id)| {
                                id == p.slot
                                    && now.duration_since(time).as_secs_f32() <= 0.4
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
                        self.submit_location_ping(p.x, p.y, "")?;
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
            let objectives = self.logic.state.rules.objectives.all();
            let running_objectives: Vec<usize> = objectives
                .iter()
                .enumerate()
                .filter_map(|(index, reference)| {
                    let objective = reference.borrow();
                    (!objective.is_completed()
                        && objective
                            .parents
                            .iter()
                            .all(|parent| parent.borrow().is_completed()))
                    .then_some(index)
                })
                .collect();
            let global_time = self.logic.time.global_time;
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
                    .prepare_minimap_entities(&context, |marker, _, draw, regions| {
                        draw_minimap_marker(
                            marker,
                            draw,
                            global_time,
                            &self.logic,
                            regions,
                            planets,
                            presets,
                        );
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
