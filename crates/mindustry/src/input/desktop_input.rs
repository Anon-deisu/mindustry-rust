// Source: reference/Mindustry/core/src/mindustry/input/DesktopInput.java
// Source: reference/Mindustry/core/src/mindustry/input/InputHandler.java
use super::{
    Binding, BindingValue, InputState, Key, KeyBindings, PlaceMode, input_handler::InputHandler,
};
use crate::{
    ContentId, EntityId, TilePosition,
    arc::math::{Angles, Mat, Mathf, Vec2},
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentValue, RuntimeUnlockContext, UnlockContext},
    entities::{CombatWorld, UnitWorld, comp::Player, entity_pool::EntityHandle, units::{BuildPlan, BuildPlanRef}},
    game::{SchematicHandle, Teams},
    io::type_io::Object,
    net::input_calls::{InputCall, call_input},
    ui::fragments::block_config_fragment::{BlockConfigFragment, BuildingConfigContext},
    world::{TILE_SIZE, build::{Build, BuildEnvironment}, meta::VisibilityContext},
};
use std::{cell::RefCell, io, rc::Rc};

#[derive(Clone, Debug)]
pub enum DesktopInputEvent {
    TappedBuilding(crate::world::BuildingRef),
    ShowInventory(EntityId),
    HideInventory,
    ShowPlanConfig(BuildPlanRef),
    HidePlanConfig,
    LineConfirmed,
    BuildingPaused(bool),
}
pub struct DesktopInput {
    pub handler: InputHandler,
    pub(crate) payload_input: super::payload_input::PayloadInput,
    pub mode: PlaceMode,
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub raw_cursor_world: Vec2,
    camera_inv: Mat,
    pub select_x: i32,
    pub select_y: i32,
    pub schem_x: i32,
    pub schem_y: i32,
    pub schematic_x: i32,
    pub schematic_y: i32,
    pub last_schematic: Option<SchematicHandle>,
    pub(crate) schematic_save_pressed: bool,
    pub(super) schematic_hint: String,
    pub selected_plan: Option<BuildPlanRef>,
    pub double_tap_mine: bool,
    pub detached_camera: bool,
    pub panning: bool,
    pub should_shoot: bool,
    pub pan_scale: f32,
    pub pan_speed: f32,
    pub pan_boost_speed: f32,
    pub camera_target: Vec2,
    pub(crate) last_ctrl_group: usize,
    pub(crate) last_ctrl_group_select_millis: i64,
    last_line_x: i32,
    last_line_y: i32,
    previous_selected: Option<TilePosition>,
    select_millis: i64,
    build_plan_mouse_offset: Vec2,
    moved_plan: bool,
    deleting: bool,
    build_hint: String,
    build_hint_alpha: f32,
    build_hint_label: Option<crate::ui::element::Bounds>,
}
impl Default for DesktopInput {
    fn default() -> Self {
        Self {
            handler: InputHandler::default(),
            payload_input: super::payload_input::PayloadInput::default(),
            mode: PlaceMode::None,
            cursor_x: 0,
            cursor_y: 0,
            raw_cursor_world: Vec2::new(0.0, 0.0),
            camera_inv: Mat::new(),
            select_x: -1,
            select_y: -1,
            schem_x: -1,
            schem_y: -1,
            schematic_x: 0,
            schematic_y: 0,
            last_schematic: None,
            schematic_save_pressed: false,
            schematic_hint: String::new(),
            selected_plan: None,
            double_tap_mine: false,
            detached_camera: false,
            panning: false,
            should_shoot: false,
            pan_scale: 0.005,
            pan_speed: 4.5,
            pan_boost_speed: 15.0,
            camera_target: Vec2::new(0.0, 0.0),
            last_ctrl_group: 0,
            last_ctrl_group_select_millis: 0,
            last_line_x: -1,
            last_line_y: -1,
            previous_selected: None,
            select_millis: 0,
            build_plan_mouse_offset: Vec2::new(0.0, 0.0),
            moved_plan: false,
            deleting: false,
            build_hint: String::new(),
            build_hint_alpha: 0.0,
            build_hint_label: None,
        }
    }
}
impl DesktopInput {
    // InputHandler.reset and DesktopInput.reset discard the previous world's
    // queue and the left-drag gesture that cancels demolition plans.
    pub fn reset_builder_plans(&mut self) {
        self.handler.last_unit = None;
        self.handler.last_plans.clear();
        self.deleting = false;
    }

    // InputHandler.update runs before pollInputPlayer. Keep the actual queue
    // references so moving a plan also moves its preview between snapshots.
    pub fn update_builder_plans(&mut self, player: &Player, world: &mut World, units: &mut UnitWorld) {
        if !player.is_builder(world, units) {
            return;
        }
        let plans = &mut player.unit_mut(world, units).unwrap().plans;
        let last = &mut self.handler.last_plans;
        if self.handler.last_unit != player.unit && plans.len() <= 1 {
            plans.extend(last.iter().cloned());
        }
        if last.len() != plans.len()
            || last.first().zip(plans.front()).is_some_and(|(a, b)| !a.ptr_eq(b))
        {
            last.clear();
            last.extend(plans.iter().cloned());
        }
    }

    // PlayerComp.unit clears the local input block on a new non-null unit.
    pub(crate) fn sync_player_unit(&mut self, player: &Player) {
        if self.handler.last_unit != player.unit {
            self.handler.last_unit.clone_from(&player.unit);
            if player.unit.is_some() {
                self.handler.block = None;
            }
        }
    }

    /// DesktopInput.updateState drops the drag and schematic actors on menu
    /// entry, before a later world can reuse the same tile coordinates.
    pub fn update_state(&mut self, state: &crate::game::GameState) {
        self.handler.update_state(state);
        if state.is_menu() {
            self.reset_builder_plans();
            self.build_hint_label = None;
            self.handler.dropping_item = false;
            self.mode = PlaceMode::None;
            self.handler.select_block(None);
            self.selected_plan = None;
            self.clear_schematic();
        }
    }

    // Table is childrenOnly. Only its Label participates in Scene.hasMouse.
    pub fn build_hint_has_mouse(&self, pointer: [f32; 2]) -> bool {
        self.build_hint_label.is_some_and(|label| label.contains(pointer[0], pointer[1]))
    }

    // DesktopInput.buildUI keeps the last label while the bottom table fades out.
    pub fn draw_build_hint(
        &mut self, logic: &crate::core::Logic, player_id: EntityId,
        bindings: &KeyBindings, settings: &crate::arc::settings::Settings,
        hud_shown: bool, width: f32, scale: f32, bundle: &crate::ui::Bundle,
        metrics: &impl crate::ui::element::TextMetrics, draw: &mut crate::graphics::DrawList,
    ) {
        use crate::{arc::{graphics::Color, math::Mathf}, graphics::{FontKind, Layer, draw::align}};

        let player = logic.players.player(player_id);
        let mut show = false;
        if hud_shown && settings.get_bool("hints") && self.handler.select_plans.is_empty()
            && !player.dead(&logic.world, &logic.units)
        {
            let unit = player.unit(&logic.world, &logic.units).unwrap();
            let building = self.handler.is_building;
            let enable = !building && !settings.get_bool("buildautopause");
            show = enable || unit.is_building() || !unit.spawned_by_core;
            if show {
                let hint = |key: &str, binding| {
                    let BindingValue::Key(bound) = bindings.get(binding) else { unreachable!() };
                    bundle.format(key, &[bound.display_name()])
                };
                self.build_hint.clear();
                if unit.is_building() {
                    let action = if building { "pausebuilding" } else { "resumebuilding" };
                    self.build_hint.push_str(&hint(action, Binding::PauseBuilding));
                    self.build_hint.push('\n');
                    self.build_hint.push_str(&hint("cancelbuilding", Binding::ClearBuilding));
                    self.build_hint.push('\n');
                    self.build_hint.push_str(&hint("selectschematic", Binding::SchematicSelect));
                } else if enable {
                    self.build_hint.push_str(&hint("enablebuilding", Binding::PauseBuilding));
                }
                if !unit.spawned_by_core {
                    if !self.build_hint.is_empty() {
                        self.build_hint.push('\n');
                    }
                    self.build_hint.push_str(&hint("respawn", Binding::Respawn));
                }
            }
        }
        self.build_hint_alpha = Mathf::lerp_delta(
            self.build_hint_alpha, if show { 1.0 } else { 0.0 }, 0.15, logic.time.delta,
        );
        if self.build_hint_alpha <= 0.001 {
            self.build_hint_label = None;
            return;
        }
        let margin = 10.0 * scale;
        let w = metrics.width(&self.build_hint, FontKind::Outline, scale);
        let h = metrics.wrapped_height(&self.build_hint, FontKind::Outline, scale, f32::INFINITY);
        let panel_width = (w + 2.0 * margin).round();
        let panel_height = (h + 2.0 * margin).round();
        let x = ((width - w - 2.0 * margin) / 2.0).round();
        let label = crate::ui::element::Bounds::new(
            x + margin.round(), panel_height - margin.round() - h.round(), w.round(), h.round(),
        );
        self.build_hint_label = Some(label);
        draw.reset();
        draw.z = Layer::MAX;
        draw.color = Color::new(0.0, 0.0, 0.0, 0.6 * self.build_hint_alpha);
        draw.rect(x, 0.0, panel_width, panel_height);
        draw.color = Color::new(1.0, 1.0, 1.0, self.build_hint_alpha);
        draw.text(&self.build_hint, [label.x, label.y + label.height / 2.0], scale, 0.0, align::LEFT, FontKind::Outline);
        draw.reset();
    }

    // DesktopInput.drawTop calls InputHandler.drawBreakSelection with useSelectPlans=false.
    pub fn draw_break_selection(
        &self, logic: &crate::core::Logic, player_id: EntityId, input: &InputState,
        bindings: &KeyBindings, cursor: Vec2, regions: &impl crate::graphics::draw::RegionSource,
        draw: &mut crate::graphics::DrawList,
    ) {
        use super::placement::Placement;
        use crate::{arc::math::Rect, content::Blocks, graphics::{Drawf, Layer, Pal}};

        if self.mode != PlaceMode::Breaking {
            return;
        }
        let world = &logic.world;
        let player = logic.players.player(player_id);
        if player.dead(world, &logic.units) {
            return;
        }
        let limit = if input.down(bindings, Binding::SchematicSelect)
            && self.schem_x != -1 && self.schem_y != -1
        {
            Self::SCHEMATIC_SELECTION_LIMIT
        } else {
            InputHandler::MAX_LENGTH
        };
        let (x, y) = self.handler.tile_position(world, cursor.x, cursor.y, true);
        let area = Placement::normalize_area(
            self.select_x, self.select_y, x, y, self.handler.rotation, false, limit,
        );
        let outline = Placement::normalize_draw_area(
            world.resolve_block(&world.block_ref(Blocks::AIR)),
            self.select_x, self.select_y, x, y, false, limit, 1.0,
        );
        let bounds = Rect::new(outline.x, outline.y, outline.x2 - outline.x, outline.y2 - outline.y);
        let z = draw.z;
        draw.reset();
        draw.z = Layer::OVERLAY_UI;
        let region = regions.region("block-select");
        let mut select = |x, y, block: &crate::world::Block| {
            Drawf::selected(draw, x, y, block.size, block.offset, Pal::REMOVE, &region);
        };
        let rules = logic.state.rules.borrow();
        for tx in area.x..=area.x2 {
            for ty in area.y..=area.y2 {
                let Some(tile) = world.tile_building(tx, ty) else { continue };
                let (x, y) = (tile.x as i32, tile.y as i32);
                if Build::valid_break_with_rules(world, &rules, player.team, x, y) {
                    select(x, y, world.resolve_block(&tile.block));
                }
            }
        }
        for reference in &player.unit(world, &logic.units).unwrap().plans {
            let plan = reference.borrow();
            if !plan.breaking && plan.bounds(world).overlaps(bounds) {
                select(plan.x, plan.y, world.resolve_block(plan.block.as_ref().unwrap()));
            }
        }
        if let Some(team) = logic.state.teams.get(player.team) {
            for reference in team.plans.borrow().iter() {
                let plan = reference.borrow();
                let block = world.resolve_block(&plan.block);
                let (x, y) = (plan.x as i32, plan.y as i32);
                if Build::bounds(block, x, y).overlaps(bounds) {
                    select(x, y, block);
                }
            }
        }
        // Arc Lines.rect uses four inward-facing strips for each outline.
        for (y, color) in [(bounds.y - 1.0, Pal::REMOVE_BACK), (bounds.y, Pal::REMOVE)] {
            draw.color = color;
            draw.rect(bounds.x, y, bounds.width, 2.0);
            draw.rect(bounds.x, y + bounds.height, bounds.width, -2.0);
            draw.rect(outline.x2, y, -2.0, bounds.height);
            draw.rect(bounds.x, y, 2.0, bounds.height);
        }
        draw.reset();
        draw.z = z;
    }

    /// DesktopInput.panCamera: the native host writes this position to the actual camera.
    pub fn pan_camera(&mut self, position: Vec2, renderer_is_cutscene: bool) -> Option<Vec2> {
        if self.handler.locked(renderer_is_cutscene) { return None; }
        self.panning = true;
        self.camera_target = position;
        Some(position)
    }

    /// InputHandler.spectate retains the actual Unit; the native host applies the returned position.
    pub fn spectate(&mut self, reference: crate::entities::unit_ref::UnitRef, world: &World, units: &UnitWorld) -> Vec2 {
        let unit = units.resolve_ref(world, &reference, None);
        let position = Vec2::new(unit.x, unit.y);
        self.handler.spectating = Some(reference);
        position
    }

    /// InputHandler.update observes the final CutsceneI state for this tick.
    pub fn update_logic_camera(
        &mut self, mut position: Vec2, renderer_is_cutscene: bool, delta: f32,
    ) -> Option<Vec2> {
        let cutscene = &self.handler.cutscene;
        if cutscene.active() && !renderer_is_cutscene {
            position.lerp_delta(cutscene.pan(), cutscene.speed(), delta);
            self.camera_target = position;
            Some(position)
        } else {
            cutscene.set_zoom(-1.0);
            None
        }
    }

    /// Desktop input and ordinary camera motion precede the native simulation pass.
    /// Uses the lock state already sampled by begin_command_selection.
    pub fn update_camera(
        &mut self, input: &InputState, bindings: &KeyBindings,
        scene_has_field: bool, scene_has_dialog: bool, scene_has_mouse: bool, chat_shown: bool,
        delta: f32, screen_size: [f32; 2], camera: &mut Vec2, cursor_world: Vec2,
        player: &Player, world: &mut World, units: &mut UnitWorld,
        state: &mut crate::game::GameState, settings: &mut crate::arc::settings::Settings,
        locked: bool,
    ) {
        let mut pan_camera = false;
        let speed = if input.down(bindings, Binding::Boost) { self.pan_boost_speed } else { self.pan_speed } * delta;
        let mut detached = settings.get_bool_or("detach-camera", false);
        if !scene_has_field && !scene_has_dialog {
            if input.tap(bindings, Binding::DebugHitboxes) { settings.toggle("drawhitboxes"); }
            if input.tap(bindings, Binding::TeleportCursor)
                && (state.rules.borrow().editor || state.rules.borrow().infinite_resources) && !units.network_client {
                if player.dead(world, units) { *camera = cursor_world; } else {
                    let unit = player.unit_mut(world, units).unwrap();
                    unit.x = cursor_world.x;
                    unit.y = cursor_world.y;
                }
            }
            if input.tap(bindings, Binding::DetachCamera) {
                detached = !detached;
                settings.put("detach-camera", crate::arc::settings::SettingValue::Bool(detached));
                if !detached { self.panning = false; }
                self.handler.spectating = None;
            }
            if input.down(bindings, Binding::Pan) {
                pan_camera = true;
                self.panning = true;
                self.handler.spectating = None;
            }
            if input.axis(bindings, Binding::MoveX).abs() > 0.0
                || input.axis(bindings, Binding::MoveY).abs() > 0.0
                || input.down(bindings, Binding::MouseMove) {
                self.panning = false;
                self.handler.spectating = None;
            }
        }
        self.detached_camera = detached;
        self.panning |= detached;
        if !locked {
            if (player.dead(world, units) || state.is_paused() || detached)
                && !chat_shown && !scene_has_field && !scene_has_dialog {
                if input.down(bindings, Binding::MouseMove) { pan_camera = true; }
                let mut movement = Vec2::new(input.axis(bindings, Binding::MoveX), input.axis(bindings, Binding::MoveY));
                movement.nor().scl(speed);
                camera.add(movement);
            } else if (!player.dead(world, units) || self.handler.spectating.is_some()) && !self.panning {
                let team = if state.won { state.rules.borrow().wave_team } else { player.team };
                let core = if state.game_over && !state.rules.borrow().pvp {
                    state.teams.get_mut(team).last_core.as_ref()
                } else { None };
                let target = if let Some(reference) = core {
                    let building = world.resolve_building_ref(units, reference, None);
                    Vec2::new(building.x, building.y)
                } else if let Some(reference) = &self.handler.spectating {
                    let unit = units.resolve_ref(world, reference, None);
                    Vec2::new(unit.x, unit.y)
                } else { Vec2::new(player.x, player.y) };
                camera.lerp_delta(target, if settings.get_bool("smoothcamera") { 0.08 } else { 1.0 }, delta);
            }
            if pan_camera {
                camera.x += ((input.pointer[0] - screen_size[0] / 2.0) * self.pan_scale).clamp(-1.0, 1.0) * speed;
                camera.y += ((input.pointer[1] - screen_size[1] / 2.0) * self.pan_scale).clamp(-1.0, 1.0) * speed;
            }
        }
        // The detached movement branch follows this same actual camera position.
        self.camera_target = *camera;
        self.should_shoot = !scene_has_mouse && !locked && !state.is_editor();
        if state.is_game() && !scene_has_dialog && !scene_has_field {
            if input.tap(bindings, Binding::ToggleBlockStatus) {
                settings.toggle("blockstatus");
            }
            if input.tap(bindings, Binding::TogglePowerLines) {
                use crate::arc::settings::SettingValue;
                let opacity = settings.get_int("lasersopacity");
                if opacity == 0 {
                    let preferred = settings.get_int_or("preferredlaseropacity", 100);
                    settings.put("lasersopacity", SettingValue::Int(preferred));
                } else {
                    settings.put("preferredlaseropacity", SettingValue::Int(opacity));
                    settings.put("lasersopacity", SettingValue::Int(0));
                }
            }
        }
    }

    /// Arc Camera.update leaves this inverse in effect until the next world draw,
    /// including after the renderer restores shake and pixel snapping.
    pub fn update_camera_projection(&mut self, view: crate::graphics::Viewport) {
        self.camera_inv.set_ortho(
            view.x - view.width / 2.0, view.y - view.height / 2.0, view.width, view.height,
        ).inv();
    }

    /// Keep Camera.unproject's operation order at half-tile boundaries.
    pub fn sample_mouse_world(&mut self, pointer: [f32; 2], width: u32, height: u32) -> [f32; 2] {
        self.raw_cursor_world.set(
            2.0 * pointer[0] / width as f32 - 1.0,
            2.0 * pointer[1] / height as f32 - 1.0,
        ).mul(&self.camera_inv);
        [self.raw_cursor_world.x, self.raw_cursor_world.y]
    }

    fn release(input: &InputState, bindings: &KeyBindings, binding: Binding) -> bool {
        match bindings.get(binding) {
            BindingValue::Key(key) => input.released(key),
            BindingValue::Axis(a, b) => input.released(a) || input.released(b),
        }
    }
    fn axis_tap(input: &InputState, bindings: &KeyBindings, binding: Binding) -> f32 {
        match bindings.get(binding) {
            // KeyboardDevice.getAxis only records the wheel for single keys.
            BindingValue::Key(Key::Scroll) => input.scroll,
            BindingValue::Key(_) => 0.0,
            // Arc Input.axisTap checks min first, unlike the continuous axis.
            BindingValue::Axis(min, max) => {
                if input.tapped(min) { -1.0 } else if input.tapped(max) { 1.0 } else { 0.0 }
            }
        }
    }
    /// DesktopInput.update camera branch, after its menu/dialog early return.
    /// Scroll ownership is distinct from mouse ownership: category buttons and
    /// configuration controls without a ScrollPane do not capture wheel zoom.
    pub fn camera_zoom_amount(
        &self,
        input: &InputState,
        bindings: &KeyBindings,
        scene_has_dialog: bool,
        scene_has_scroll: bool,
        wheel_zoom: f32,
        chat_shown: bool,
        player_is_builder: bool,
        block_rotates: bool,
    ) -> f32 {
        if scene_has_dialog {
            return 0.0;
        }
        let diagonal = input.down(bindings, Binding::DiagonalPlacement);
        let zoom = match bindings.get(Binding::Zoom) {
            BindingValue::Key(Key::Scroll) => wheel_zoom,
            _ if scene_has_scroll && !diagonal => return 0.0,
            _ => Self::axis_tap(input, bindings, Binding::Zoom),
        };
        if !chat_shown
            && zoom.abs() > 0.0
            && !input.down(bindings, Binding::RotatePlaced)
            && (diagonal
                || bindings.get(Binding::Zoom) != bindings.get(Binding::Rotate)
                || ((!player_is_builder || !self.handler.is_placing() || !block_rotates)
                    && self.handler.select_plans.is_empty()))
        {
            zoom
        } else {
            0.0
        }
    }
    pub fn update(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        cursor_world: Vec2,
        mouse_captured: bool,
        scene_has_field: bool,
        scene_has_keyboard: bool,
        minimap_shown: bool,
        scene_has_dialog: bool,
        command_rect_has_dialog: bool,
        locked: bool,
        delta: f32,
        player_handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        visibility: &VisibilityContext,
        advanced_launch_pad_unlocked: bool,
        sun_id: ContentId,
        config: &mut BlockConfigFragment,
        unlocked_event: impl FnMut(ContentValue),
    ) -> io::Result<Vec<DesktopInputEvent>> {
        let mut indexed_plans = InputHandler::placement_index(
            frame.players.resolve_handle(player_handle), world, units,
        );
        if !mouse_captured && !locked && frame.state.rules.borrow().possession_allowed
            && input.down(bindings, Binding::Control) && input.tap(bindings, Binding::Select)
        {
            let player = frame.players.resolve_handle(player_handle);
            let selected = self.handler.selected_unit(
                cursor_world.x, cursor_world.y, player, world, units, &frame.state.rules.borrow(),
            )?;
            let building = self.handler.selected_control_build(
                cursor_world.x, cursor_world.y, player, world, units, frame.state,
            )?;
            if let Some(unit) = selected {
                super::remote_control::call_unit_control(
                    frame, world, units, combat, Some(player_handle.id()), Some(&unit),
                )?;
                self.should_shoot = false;
                self.handler.recent_respawn_timer = 1.0;
            } else if let Some(building) = building {
                super::remote_control::call_building_control_select(
                    frame, world, units, combat, Some(player_handle.id()), Some(&building),
                )?;
                self.handler.recent_respawn_timer = 1.0;
            }
        }
        // Keep DesktopInput.updateMovement before tile taps and placement;
        // payload input and respawn then observe this same movement phase.
        let paused = frame.state.is_paused();
        {
            let player = frame.players.resolve_handle_mut(player_handle);
            if !player.dead(world, units) {
                let reference = player.unit.clone().unwrap();
                units.with_unit_ref_mut_access(world, &reference, |unit, world, units| {
                    let definition = units.resolve_unit_type(unit.type_ref());
                    if !scene_has_field && !locked && !paused {
                        let speed =
                            unit.speed(definition, unit.floor_speed_multiplier(definition, world));
                        let mut movement = Vec2::new(
                            input.axis(bindings, Binding::MoveX),
                            input.axis(bindings, Binding::MoveY),
                        );
                        movement.nor().scl(speed);
                        if self.detached_camera {
                            movement
                                .set(
                                    self.camera_target.x - player.x,
                                    self.camera_target.y - player.y,
                                )
                                .limit(speed);
                            if Mathf::within(
                                player.x, player.y, self.camera_target.x, self.camera_target.y, 15.0,
                            ) {
                                movement.set(0.0, 0.0);
                                unit.vel.approach(
                                    Vec2::new(0.0, 0.0),
                                    speed * definition.accel / 2.0 * delta,
                                );
                            }
                        } else if input.down(bindings, Binding::MouseMove) {
                            let mut pointer = cursor_world;
                            pointer.sub_xy(player.x, player.y).scl(1.0 / 25.0 * speed);
                            movement.add(pointer).limit(speed);
                        }
                        let boosted = definition.constructor
                            == crate::type_::unit_type::UnitEntityKind::Mech
                            && unit.is_flying();
                        let angle = if definition.omni_movement
                            && player.shooting
                            && !definition.weapons.is_empty()
                            && definition.face_target
                            && !boosted
                        {
                            Angles::angle(cursor_world.x - unit.x, cursor_world.y - unit.y)
                        } else {
                            unit.pref_rotation(definition, world)
                        };
                        unit.look_at(angle, definition, delta);
                        unit.move_pref(movement, definition, delta);
                        unit.aim(cursor_world.x, cursor_world.y, definition, true);
                        unit.control_weapons(true, player.shooting && !boosted, definition);
                        player.boosting = input.down(bindings, Binding::Boost);
                        player.mouse_x = unit.aim_x;
                        player.mouse_y = unit.aim_y;
                    }
                });
            }
        }
        if !scene_has_field && !locked && !paused
            && !frame.players.resolve_handle(player_handle).dead(world, units)
        {
            self.update_payload_input(input, bindings, player_handle, world, units, combat, frame)?;
        }
        // The source dispatches tileTap before polling player/rectangle input,
        // including taps while dead or cutscene-locked. This is the actual RPC
        // path and TapEvent, not the building configuration click below.
        if !scene_has_dialog && !mouse_captured && input.tap(bindings, Binding::Select) {
            if let Some(tile) = world.tile_world(cursor_world.x, cursor_world.y).map(|tile| tile.pos()) {
                call_input(frame, world, units, combat, Some(player_handle.id()),
                    InputCall::TileTap { tile: Some(tile) })?;
            }
        }
        // Gesture callbacks have already marked tappedOne before the original
        // key-release rectangle phase. They retain the original selection.
        if !command_rect_has_dialog && Self::release(input, bindings, Binding::Select)
            && self.handler.command_rect
        {
            self.select_units_rect(cursor_world, world, units, combat, frame, player_handle)?;
        }
        let player = frame.players.resolve_handle_mut(player_handle);
        // Possession and respawn can switch the unit before the same tap reaches placement.
        self.sync_player_unit(player);
        // Placement and unlock queries borrow the canonical Frame only until
        // the synchronous inventory-transfer phase below.
        let build_environment = BuildEnvironment {
            state: frame.state,
            fog: frame.fog,
            visibility,
            advanced_launch_pad_unlocked,
            sun_id,
        };
        let environment = &build_environment;
        let build_auto_pause = frame.services.settings.get_bool("buildautopause");
        let unlock_context = RuntimeUnlockContext {
            state: frame.state,
            network_client: units.network_client,
            settings: frame.services.settings,
            unlocked_event,
        };
        let unlocks = &unlock_context;
        let mut events = Vec::new();
        self.raw_cursor_world = cursor_world;
        (self.cursor_x, self.cursor_y) = self.handler.tile_position(
            world,
            cursor_world.x,
            cursor_world.y,
            self.mode == PlaceMode::Breaking,
        );
        // Desktop input receives raw frame ticks before Logic publishes Arc's Time.delta.
        self.handler.item_deposit_cooldown -= Mathf::clamp_range(delta, 0.0001, 4.0) / 60.0;
        if !player.is_builder(world, units) {
            self.handler.line_plans.clear();
            self.mode = PlaceMode::None;
        }
        if !locked && !scene_has_dialog {
        if player.dead(world, units) {
            // pollInputNoPlayer has no hasField gate; it never touches unit plans or shooting.
            if input.tap(bindings, Binding::Select) && !mouse_captured {
                self.handler.tapped_one = false;
                if self.handler.command_mode {
                    self.handler.command_rect = true;
                    self.handler.command_rect_x = cursor_world.x;
                    self.handler.command_rect_y = cursor_world.y;
                } else {
                if let Some(tile) = world.tile_world(cursor_world.x, cursor_world.y) {
                    let building = tile.build_id();
                    self.tile_tapped(building, player, world, config, unlocks,
                        &BuildingConfigContext {
                            units, game: environment.state, visibility: environment.visibility,
                            advanced_launch_pad_unlocked: environment.advanced_launch_pad_unlocked,
                            planet: environment.state.get_planet(), sun: environment.sun_id,
                        }, input.pointer, &mut events)?;
                }
                }
            }
        } else if !scene_has_field {
            if build_auto_pause && self.handler.is_building
                && !player.unit(world, units).unwrap().is_building()
            {
                self.handler.is_building = false;
                self.handler.build_was_auto_paused = true;
            }
            self.move_schematic(cursor_world);
            if input.tap(bindings, Binding::Deselect)
                && !minimap_shown
                && !self.handler.is_placing()
                && !self.handler.command_mode
                && !player.dead(world, units)
            {
                let unit = player.unit_mut(world, units).unwrap();
                if unit.plans.is_empty() {
                    unit.mine_tile = None;
                }
            }
            // A rebuild selection released this frame appends to the cleared queue.
            let clear_building = input.tap(bindings, Binding::ClearBuilding);
            if clear_building {
                player.unit_mut(world, units).unwrap().clear_building();
            }
            if (input.tap(bindings, Binding::SchematicSelect)
                || input.tap(bindings, Binding::RebuildSelect))
                && !scene_has_keyboard
                && self.mode != PlaceMode::Breaking
            {
                self.schem_x = World::to_tile(cursor_world.x);
                self.schem_y = World::to_tile(cursor_world.y);
            }
            if clear_building || self.handler.is_placing() {
                self.clear_schematic();
            }
            if !scene_has_keyboard
                && self.select_x == -1
                && self.select_y == -1
                && self.schem_x != -1
                && self.schem_y != -1
            {
                if Self::release(input, bindings, Binding::SchematicSelect) {
                    let schematic =
                        self.capture_schematic(cursor_world, player, world, environment)?;
                    self.use_schematic(
                        &schematic,
                        cursor_world,
                        world,
                        environment,
                        unlocks.is_client(),
                        true,
                    );
                    self.last_schematic =
                        (!self.handler.select_plans.is_empty()).then(|| Rc::new(RefCell::new(schematic)));
                    if !input.down(bindings, Binding::RebuildSelect) {
                        self.schem_x = -1;
                        self.schem_y = -1;
                    }
                } else if Self::release(input, bindings, Binding::RebuildSelect) {
                    self.rebuild_selection(
                        cursor_world,
                        player,
                        world,
                        units,
                        environment,
                        unlocks.is_client(),
                    )?;
                    if !input.down(bindings, Binding::SchematicSelect) {
                        self.schem_x = -1;
                        self.schem_y = -1;
                    }
                }
            }
            if input.tap(bindings, Binding::SchematicFlipX) {
                self.flip_schematic(world, true)?;
            }
            if input.tap(bindings, Binding::SchematicFlipY) {
                self.flip_schematic(world, false)?;
            }
            if let Some(plan) = &self.selected_plan {
                let mut plan = plan.borrow_mut();
                let x = World::to_tile(cursor_world.x + self.build_plan_mouse_offset.x);
                let y = World::to_tile(cursor_world.y + self.build_plan_mouse_offset.y);
                if plan.x != x || plan.y != y {
                    plan.x = x;
                    plan.y = y;
                    self.moved_plan = true;
                }
            }
        
        if input.tap(bindings, Binding::PauseBuilding) {
            self.handler.is_building = !self.handler.is_building;
            self.handler.build_was_auto_paused = false;
            if self.handler.is_building {
                player.shooting = false;
            }
            events.push(DesktopInputEvent::BuildingPaused(!self.handler.is_building));
        }

        if self.mode == PlaceMode::Placing
            && self.handler.is_placing()
            && (self.cursor_x != self.last_line_x
                || self.cursor_y != self.last_line_y
                || input.tap(bindings, Binding::DiagonalPlacement)
                || Self::release(input, bindings, Binding::DiagonalPlacement))
        {
            self.update_line(world, units, environment, player.team, input, bindings, unlocks.settings);
        }
        // DesktopInput.pollInputPlayer promotes only plans that existed before the
        // tap and line flush. The new endpoint must keep its place in the line.
        if Self::release(input, bindings, Binding::Select) && !mouse_captured && !self.moved_plan {
            if let Some(plan) = self.handler
                .plan_at(player, units, world, self.cursor_x, self.cursor_y, 1)
                .cloned()
            {
                let plans = &mut player.unit_mut(world, units).unwrap().plans;
                if let Some(index) = plans.iter().position(|other| other.ptr_eq(&plan)) {
                    let plan = plans.remove(index).unwrap();
                    plans.push_front(plan);
                }
            }
        }
        if !mouse_captured && input.tap(bindings, Binding::Select) {
            self.handler.tapped_one = false;
            let plan = self
                .handler
                .plan_at(player, units, world, self.cursor_x, self.cursor_y, 1)
                .cloned();
            let selected = world
                .tile_world(cursor_world.x, cursor_world.y)
                .map(|tile| tile.pos());
            let now_millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            if input.down(bindings, Binding::BreakBlock) {
                self.mode = PlaceMode::None;
            } else if !self.handler.select_plans.is_empty() {
                self.handler.flush_indexed_plans(
                    &self.handler.select_plans,
                    false,
                    player,
                    world,
                    units,
                    environment,
                    &mut indexed_plans,
                );
                self.moved_plan = true;
            } else if self.handler.is_placing() && player.is_builder(world, units) {
                self.select_x = self.cursor_x;
                self.select_y = self.cursor_y;
                self.mode = PlaceMode::Placing;
                self.update_line(world, units, environment, player.team, input, bindings, unlocks.settings);
            } else if plan.as_ref().is_some_and(|plan| {
                let plan = plan.borrow();
                !plan.breaking && !plan.initialized && plan.progress <= 0.0
            }) && self.mode == PlaceMode::None
            {
                let plan = plan.unwrap();
                self.moved_plan = false;
                self.build_plan_mouse_offset = Vec2::new(
                    plan.borrow().x as f32 * TILE_SIZE - cursor_world.x,
                    plan.borrow().y as f32 * TILE_SIZE - cursor_world.y,
                );
                self.selected_plan = Some(plan);
            } else if plan.as_ref().is_some_and(|plan| plan.borrow().breaking) {
                self.deleting = true;
            } else if self.handler.command_mode {
                self.handler.command_rect = true;
                self.handler.command_rect_x = cursor_world.x;
                self.handler.command_rect_y = cursor_world.y;
            } else if selected.is_some()
                && !self.try_repair_derelict(selected, player, world, units, environment, unlocks)?
            {
                if !self.handler.try_tap_player(
                    cursor_world.x, cursor_world.y, player, world, units,
                ) {
                    let building = world.build_world(cursor_world.x, cursor_world.y).map(|build| build.id);
                    if !self.tile_tapped(
                        building,
                        player,
                        world,
                        config,
                        unlocks,
                        &BuildingConfigContext {
                            units,
                            game: environment.state,
                            visibility: environment.visibility,
                            advanced_launch_pad_unlocked: environment.advanced_launch_pad_unlocked,
                            planet: environment.state.get_planet(),
                            sun: environment.sun_id,
                        },
                        input.pointer,
                        &mut events,
                    )? {
                        self.shoot_or_mine(selected, now_millis, scene_has_keyboard, player, world, units, environment);
                    }
                }
            } else if !scene_has_keyboard {
                player.shooting = self.should_shoot;
            }
            self.select_millis = now_millis;
            self.previous_selected = selected;
        } else if input.tap(bindings, Binding::Deselect) && self.handler.is_placing() {
            self.handler.select_block(None);
            self.mode = PlaceMode::None;
        } else if input.tap(bindings, Binding::Deselect) && !self.handler.select_plans.is_empty() {
            self.clear_schematic();
        } else if !mouse_captured
            && input.tap(bindings, Binding::BreakBlock)
            && player.is_builder(world, units)
            && !self.handler.command_mode
        {
            self.mode = PlaceMode::Breaking;
            self.deleting = false;
            (self.select_x, self.select_y) = (
                World::to_tile(cursor_world.x),
                World::to_tile(cursor_world.y),
            );
            self.schem_x = World::to_tile(cursor_world.x);
            self.schem_y = World::to_tile(cursor_world.y);
        }
        if input.down(bindings, Binding::Select)
            && self.mode == PlaceMode::None
            && !self.handler.is_placing()
            && self.deleting
        {
            if let Some(plan) = self
                .handler
                .plan_at(player, units, world, self.cursor_x, self.cursor_y, 1)
                .cloned()
            {
                if plan.borrow().breaking {
                    let plans = &mut player.unit_mut(world, units).unwrap().plans;
                    if let Some(index) = plans.iter().position(|other| other.ptr_eq(&plan)) {
                        plans.remove(index);
                    }
                }
            }
        } else {
            self.deleting = false;
        }
        // DesktopInput captures the drag direction before adding this tick's
        // manual rotation. The override remains active until leaving placement.
        if self.mode == PlaceMode::Placing && self.handler.block.is_some() {
            if !self.handler.override_line_rotation
                && !input.down(bindings, Binding::DiagonalPlacement)
                && (self.select_x != self.cursor_x || self.select_y != self.cursor_y)
                && Self::axis_tap(input, bindings, Binding::Rotate) as i32 != 0
            {
                self.handler.rotation = ((Angles::angle(
                    (self.cursor_x - self.select_x) as f32,
                    (self.cursor_y - self.select_y) as f32,
                ) + 45.0) / 90.0) as i32 % 4;
                self.handler.override_line_rotation = true;
            }
        } else {
            self.handler.override_line_rotation = false;
        }
        if Self::release(input, bindings, Binding::Select)
            || Self::release(input, bindings, Binding::BreakBlock)
        {
            if Self::release(input, bindings, Binding::BreakBlock)
                && input.down(bindings, Binding::SchematicSelect)
                && self.mode == PlaceMode::Breaking
            {
                self.last_schematic =
                    Some(Rc::new(RefCell::new(self.capture_schematic(cursor_world, player, world, environment)?)));
                self.schem_x = -1;
                self.schem_y = -1;
            }
            let mut removed = Vec::new();
            match self.mode {
                PlaceMode::Placing if self.handler.is_placing() => {
                    self.handler.flush_indexed_plans(
                        &self.handler.line_plans,
                        input.down(bindings, Binding::Boost),
                        player,
                        world,
                        units,
                        environment,
                        &mut indexed_plans,
                    );
                    self.handler.line_plans.clear();
                    events.push(DesktopInputEvent::LineConfirmed);
                }
                PlaceMode::Breaking => {
                    (_, removed) = self.handler.remove_selection_with_max(
                        self.select_x,
                        self.select_y,
                        self.cursor_x,
                        self.cursor_y,
                        player,
                        world,
                        units,
                        environment,
                        if input.down(bindings, Binding::SchematicSelect) {
                            Self::SCHEMATIC_SELECTION_LIMIT
                        } else {
                            InputHandler::MAX_LENGTH
                        },
                    );
                    if let Some(schematic) = self.last_schematic.take() {
                        self.use_schematic(
                            &schematic.borrow(),
                            cursor_world,
                            world,
                            environment,
                            unlocks.is_client(),
                            true,
                        );
                    }
                }
                _ => {}
            }
            self.mode = PlaceMode::None;
            self.select_x = -1;
            self.select_y = -1;
            player.shooting = false;
            let building = world
                .build_world(cursor_world.x, cursor_world.y)
                .map(|building| building.id);
            let paused = environment.state.is_paused();
            // No query view survives while transfer handlers synchronously
            // dispatch events that can mutate GameState or Settings.
            drop(unlock_context);
            drop(build_environment);
            if !removed.is_empty() && frame.services.net.active() {
                call_input(frame, world, units, combat, Some(player_handle.id()),
                    InputCall::DeletePlans { positions: removed })?;
            }
            self.handler.try_drop_items(
                building,
                cursor_world.x,
                cursor_world.y,
                player_handle,
                world,
                units,
                combat,
                frame,
                paused,
            )?;
            let player = frame.players.resolve_handle_mut(player_handle);
            if let Some(plan) = self.selected_plan.take() {
                if self.handler.overlaps_moved_plan(player, units, world, &plan) {
                    // Queue.remove(plan, true) removes one occurrence by identity.
                    let plans = &mut player.unit_mut(world, units).unwrap().plans;
                    if let Some(index) = plans.iter().position(|other| other.ptr_eq(&plan)) {
                        plans.remove(index);
                    }
                }
                let ctrl = if cfg!(target_os = "macos") {
                    input.pressed(Key::Sym)
                } else {
                    input.pressed(Key::ControlLeft) || input.pressed(Key::ControlRight)
                };
                if ctrl {
                    events.push(DesktopInputEvent::ShowPlanConfig(plan));
                } else {
                    events.push(DesktopInputEvent::HidePlanConfig);
                }
            }
        }
        }
        }
        // The source applies wheel rotation after its release/flush phase.
        // Reborrow the actual frame here: dropping items can synchronously
        // change state before a new placement query is made.
        if !locked && !scene_has_dialog && !scene_has_field
            && !frame.players.resolve_handle(player_handle).dead(world, units)
        {
            let rotation = Self::axis_tap(input, bindings, Binding::Rotate) as i32;
            if rotation != 0 && !input.down(bindings, Binding::DiagonalPlacement) {
                self.handler.rotation = (self.handler.rotation + rotation).rem_euclid(4);
                if let Some(plan) = &self.selected_plan {
                    let mut plan = plan.borrow_mut();
                    plan.rotation = (plan.rotation + rotation).rem_euclid(4);
                }
                if self.mode == PlaceMode::Placing && self.handler.is_placing() {
                    let environment = BuildEnvironment {
                        state: frame.state,
                        fog: frame.fog,
                        visibility,
                        advanced_launch_pad_unlocked,
                        sun_id,
                    };
                    let team = frame.players.resolve_handle(player_handle).team;
                    self.update_line(world, units, &environment, team, input, bindings, frame.services.settings);
                } else if !self.handler.select_plans.is_empty() {
                    self.rotate_schematic(world, rotation.signum())?;
                }
            }
        }
        if !locked && !scene_has_dialog && !scene_has_field
            && !frame.players.resolve_handle(player_handle).dead(world, units)
            && !self.handler.is_placing() && input.down(bindings, Binding::RotatePlaced)
            && Self::axis_tap(input, bindings, Binding::Rotate) != 0.0
        {
            let player = frame.players.resolve_handle(player_handle);
            let building = world.build_world(cursor_world.x, cursor_world.y).filter(|building| {
                let block = world.resolve_block(&building.block);
                Teams::can_interact(player.team, building.team) && block.rotate && block.quick_rotate
            }).map(|building| building.reference.clone());
            if let Some(building) = building {
                call_input(frame, world, units, combat, Some(player_handle.id()),
                    InputCall::RotateBlock {
                        build: Some(building),
                        direction: Self::axis_tap(input, bindings, Binding::Rotate) > 0.0,
                    })?;
            }
        }
        if !locked && !scene_has_dialog && !scene_has_field && !mouse_captured
            && !frame.players.resolve_handle(player_handle).dead(world, units) && self.handler.command_mode
            && world.tile_world(cursor_world.x, cursor_world.y).is_some()
            && !self.handler.command_units.borrow().is_empty()
            && input.tap(bindings, Binding::CommandQueue)
            && !matches!(bindings.get(Binding::CommandQueue), BindingValue::Key(key) if key.key_type() == super::binding::KeyType::Mouse)
        {
            self.command_tap_position(cursor_world, true, world, units, combat, frame, player_handle)?;
        }
        let player = frame.players.resolve_handle_mut(player_handle);
        if !locked && !scene_has_dialog && !scene_has_field && !player.dead(world, units) {
            if !self.handler.is_placing() && self.mode == PlaceMode::Placing {
                self.mode = PlaceMode::None;
            }
            if player.shooting {
                let unit = player.unit(world, units).unwrap();
                let definition = units.resolve_unit_type(unit.type_ref());
                let can_shoot = self.handler.block.is_none() && !self.handler.dropping_item
                    && !unit.actively_building(definition, world, &frame.state.rules.borrow(), frame.state.is_editor())
                    && !(unit.entity_kind == crate::type_::UnitEntityKind::Mech && unit.is_flying())
                    && !unit.mining(definition, world, &frame.state.rules.borrow(), frame.state.is_editor())
                    && !self.handler.command_mode;
                if !can_shoot { player.shooting = false; }
            }
        }
        if scene_has_dialog {
            if !input.down(bindings, Binding::Select) { player.shooting = false; }
            if self.mode == PlaceMode::Breaking && !input.down(bindings, Binding::BreakBlock) { self.mode = PlaceMode::None; }
            if self.mode == PlaceMode::Placing && !input.down(bindings, Binding::Select) { self.mode = PlaceMode::None; }
        }
        // A cancelled placement must not participate in the next preview's
        // allPlans/allSelectLines queries, even when a block is still selected.
        if self.handler.block.is_none() || self.mode != PlaceMode::Placing {
            self.handler.line_plans.clear();
        }
        if Self::release(input, bindings, Binding::Select) { player.shooting = false; }
        player.selected_block = self.handler.block.clone();
        player.selected_rotation = self.handler.rotation;
        if !player.dead(world, units) {
            player.unit_mut(world, units).unwrap().update_building = self.handler.is_building;
        }
        self.handler
            .update_controlled_type(player, world, units, delta);
        Ok(events)
    }
    /// InputHandler.tileTapped: selected building arbitration precedes opening
    /// another actor, inventory selection, mining, and shooting.
    fn tile_tapped(
        &mut self,
        building: Option<EntityId>,
        player: &Player,
        world: &World,
        config: &mut BlockConfigFragment,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
        pointer: [f32; 2],
        events: &mut Vec<DesktopInputEvent>,
    ) -> io::Result<bool> {
        self.handler.plan_config.borrow_mut().hide();
        let Some(id) = building else {
            events.push(DesktopInputEvent::HideInventory);
            config.hide_config();
            self.handler.command_buildings.clear();
            return Ok(false);
        };
        let building = &world.buildings[&id];
        let block = world.resolve_block(&building.block);
        let interactable = Teams::can_interact(player.team, building.team);
        let mut consumed = false;
        if block.configurable && interactable {
            consumed = true;
            if !config.is_shown() || config.on_configure_build_tapped(world, id, context) {
                config.show_config_tapped(world, id, unlocks, context)?;
            }
        } else if !config.has_config_mouse(pointer) {
            if config.is_shown() && config.on_configure_build_tapped(world, id, context) {
                consumed = true;
                config.hide_config();
            }
            consumed |= config.is_shown();
        }
        if !consumed && interactable {
            events.push(DesktopInputEvent::TappedBuilding(
                building.reference.clone(),
            ));
        }
        let mut showed_inventory = false;
        if interactable && block.consumes_tap {
            consumed = true;
        } else if interactable
            && block.synthetic()
            && (!consumed || block.allow_config_inventory)
            && block.has_items
            && building
                .items
                .as_ref()
                .is_some_and(|items| items.total() > 0)
        {
            events.push(DesktopInputEvent::ShowInventory(id));
            consumed = true;
            showed_inventory = true;
        }
        if !showed_inventory {
            events.push(DesktopInputEvent::HideInventory);
        }
        Ok(consumed)
    }
    fn shoot_or_mine(
        &mut self,
        selected: Option<TilePosition>,
        now_millis: i64,
        scene_has_keyboard: bool,
        player: &mut Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) {
        if selected.is_none() {
            player.shooting = self.should_shoot;
            return;
        }
        let building = player.unit(world, units).is_some_and(|unit| {
            unit.actively_building(
                units.resolve_unit_type(unit.type_ref()),
                world,
                &environment.state.rules.borrow(),
                environment.state.is_editor(),
            )
        });
        if !building
            && !self.handler.dropping_item
            && !(self
                .handler
                .try_stop_mine_at(selected, player, world, units)
                || (!self.double_tap_mine
                    || (selected == self.previous_selected
                        && now_millis - self.select_millis < 500))
                    && self.handler.try_begin_mine(
                        selected,
                        player,
                        world,
                        units,
                        false,
                        self.double_tap_mine,
                    ))
            && !scene_has_keyboard
        {
            player.shooting = self.should_shoot;
        }
    }
    /// InputHandler.tryRepairDerelict uses the clicked building's canonical
    /// block/configuration and the same player build queue as normal placement.
    fn try_repair_derelict(
        &self,
        selected: Option<TilePosition>,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
        unlocks: &impl UnlockContext,
    ) -> io::Result<bool> {
        let Some(building) = selected.and_then(|position| world.build_at(position)) else {
            return Ok(false);
        };
        let block = world.resolve_block(&building.block);
        if environment.state.rules.borrow().editor || player.team == crate::game::team::DERELICT
            || building.team != crate::game::team::DERELICT
            || !block.unlocked_now_host(unlocks)
            || !Build::valid_place(&environment.context(world, units), &building.block,
                player.team, building.tile_x(), building.tile_y(), building.rotation, true, true)
        {
            return Ok(false);
        }
        let config = world.building_configuration(building.id).map_err(io::Error::other)?;
        let plan = BuildPlan::configured(
            building.tile_x(), building.tile_y(), building.rotation, block,
            if matches!(config, Object::Null) { None } else { Some(Rc::new(config)) },
        );
        let reference = player.unit.as_ref().unwrap();
        units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
            let definition = units.resolve_unit_type(unit.type_ref());
            unit.add_build(plan, true, definition, world);
        });
        Ok(true)
    }
    fn update_line(
        &mut self,
        world: &World,
        units: &UnitWorld,
        environment: &BuildEnvironment<'_>,
        team: crate::TeamId,
        input: &InputState,
        bindings: &KeyBindings,
        settings: &crate::arc::settings::Settings,
    ) {
        self.handler.update_line(
            world,
            units,
            environment,
            team,
            self.select_x,
            self.select_y,
            self.cursor_x,
            self.cursor_y,
            input.down(bindings, Binding::DiagonalPlacement),
            false, // DesktopInput is not the mobile input handler.
            false, // The swapdiagonal preference is consulted only on mobile.
            settings.get_bool("conveyorpathfinding"),
            settings.get_bool("blockreplace"),
        );
        self.last_line_x = self.cursor_x;
        self.last_line_y = self.cursor_y;
    }
}
