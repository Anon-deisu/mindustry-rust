// Source: reference/Mindustry/core/src/mindustry/input/DesktopInput.java
// Source: reference/Mindustry/core/src/mindustry/input/InputHandler.java
use super::{
    Binding, BindingValue, InputState, Key, KeyBindings, PlaceMode, input_handler::InputHandler,
};
use crate::{
    ContentId, EntityId, TilePosition,
    arc::math::{Angles, Vec2},
    core::{World, runtime_context::UnitFrameContext},
    ctype::{ContentValue, RuntimeUnlockContext, UnlockContext},
    entities::{
        CombatWorld, UnitWorld, comp::Player, entity_pool::EntityHandle, units::BuildPlanRef,
    },
    game::{Schematic, Teams},
    net::{
        input_calls::{InputCall, call_input},
        net::now_millis,
    },
    ui::fragments::block_config_fragment::{BlockConfigFragment, BuildingConfigContext},
    world::{TILE_SIZE, build::BuildEnvironment, meta::VisibilityContext},
};
use std::io;

#[derive(Clone, Debug)]
pub enum DesktopInputEvent {
    TappedBuilding(crate::world::BuildingRef),
    ShowInventory(EntityId),
    HideInventory,
    LineConfirmed,
    BuildingPaused(bool),
}
pub struct DesktopInput {
    pub handler: InputHandler,
    /// OverlayRenderer.buildFade is advanced during the native top-overlay pass.
    pub build_fade: f32,
    pub mode: PlaceMode,
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub raw_cursor_world: Vec2,
    pub select_x: i32,
    pub select_y: i32,
    pub schem_x: i32,
    pub schem_y: i32,
    pub schematic_x: i32,
    pub schematic_y: i32,
    pub last_schematic: Option<Schematic>,
    pub selected_plan: Option<BuildPlanRef>,
    pub conveyor_pathfinding: bool,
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
    last_payload_key_tap_millis: i64,
    last_payload_key_hold_millis: i64,
    build_plan_mouse_offset: Vec2,
    moved_plan: bool,
    deleting: bool,
}
impl Default for DesktopInput {
    fn default() -> Self {
        Self {
            handler: InputHandler::default(),
            build_fade: 0.0,
            mode: PlaceMode::None,
            cursor_x: 0,
            cursor_y: 0,
            raw_cursor_world: Vec2::new(0.0, 0.0),
            select_x: -1,
            select_y: -1,
            schem_x: -1,
            schem_y: -1,
            schematic_x: 0,
            schematic_y: 0,
            last_schematic: None,
            selected_plan: None,
            conveyor_pathfinding: true,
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
            last_payload_key_tap_millis: 0,
            last_payload_key_hold_millis: 0,
            build_plan_mouse_offset: Vec2::new(0.0, 0.0),
            moved_plan: false,
            deleting: false,
        }
    }
}
impl DesktopInput {
    /// DesktopInput.panCamera: the native host writes this position to the actual camera.
    pub fn pan_camera(&mut self, position: Vec2, renderer_is_cutscene: bool) -> Option<Vec2> {
        if self.handler.locked(renderer_is_cutscene) {
            return None;
        }
        self.panning = true;
        self.camera_target = position;
        Some(position)
    }

    /// InputHandler.spectate retains the actual Unit; the native host applies the returned position.
    pub fn spectate(
        &mut self,
        reference: crate::entities::unit_ref::UnitRef,
        world: &World,
        units: &UnitWorld,
    ) -> Vec2 {
        let unit = units.resolve_ref(world, &reference, None);
        let position = Vec2::new(unit.x, unit.y);
        self.handler.spectating = Some(reference);
        position
    }

    /// The original super.update camera/lock statements followed by DesktopInput's camera phase.
    /// Returns that phase's single locked() sample, shared by its remaining input branches.
    pub fn update_camera(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        scene_has_field: bool,
        scene_has_dialog: bool,
        scene_has_mouse: bool,
        chat_shown: bool,
        delta: f32,
        screen_size: [f32; 2],
        camera: &mut Vec2,
        cursor_world: Vec2,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        state: &mut crate::game::GameState,
        settings: &mut crate::arc::settings::Settings,
        renderer_is_cutscene: bool,
    ) -> bool {
        self.validate_command_buildings(player.team, world, units, &state.rules);
        if !self.handler.command_mode {
            self.handler.command_rect = false;
        }
        if let Some(reference) = &self.handler.spectating {
            let unit = units.resolve_ref(world, reference, None);
            if !unit.is_valid() || unit.team != player.team {
                self.handler.spectating = None;
            }
        }
        if self.handler.logic_cutscene && !renderer_is_cutscene {
            camera.lerp_delta(
                self.handler.logic_cam_pan,
                self.handler.logic_cam_speed,
                delta,
            );
        } else {
            self.handler.logic_cutscene_zoom = -1.0;
        }
        // InputHandler.update and DesktopInput.update each query the predicates.
        if self.handler.locked(renderer_is_cutscene) {
            self.handler.block = None;
        }
        let locked = self.handler.locked(renderer_is_cutscene);
        let mut pan_camera = false;
        let speed = if input.down(bindings, Binding::Boost) {
            self.pan_boost_speed
        } else {
            self.pan_speed
        } * delta;
        let mut detached = settings.get_bool_or("detach-camera", false);
        if !scene_has_field && !scene_has_dialog {
            if input.tap(bindings, Binding::DebugHitboxes) {
                settings.toggle("drawhitboxes");
            }
            if input.tap(bindings, Binding::TeleportCursor)
                && (state.rules.editor || state.rules.infinite_resources)
                && !units.network_client
            {
                if player.dead(world, units) {
                    *camera = cursor_world;
                } else {
                    let unit = player.unit_mut(world, units).unwrap();
                    unit.x = cursor_world.x;
                    unit.y = cursor_world.y;
                }
            }
            if input.tap(bindings, Binding::DetachCamera) {
                detached = !detached;
                settings.put(
                    "detach-camera",
                    crate::arc::settings::SettingValue::Bool(detached),
                );
                if !detached {
                    self.panning = false;
                }
                self.handler.spectating = None;
            }
            if input.down(bindings, Binding::Pan) {
                pan_camera = true;
                self.panning = true;
                self.handler.spectating = None;
            }
            if input.axis(bindings, Binding::MoveX).abs() > 0.0
                || input.axis(bindings, Binding::MoveY).abs() > 0.0
                || input.down(bindings, Binding::MouseMove)
            {
                self.panning = false;
                self.handler.spectating = None;
            }
        }
        self.detached_camera = detached;
        self.panning |= detached;
        if !locked {
            if (player.dead(world, units) || state.is_paused() || detached)
                && !chat_shown
                && !scene_has_field
                && !scene_has_dialog
            {
                if input.down(bindings, Binding::MouseMove) {
                    pan_camera = true;
                }
                let mut movement = Vec2::new(
                    input.axis(bindings, Binding::MoveX),
                    input.axis(bindings, Binding::MoveY),
                );
                movement.nor().scl(speed);
                camera.add(movement);
            } else if (!player.dead(world, units) || self.handler.spectating.is_some())
                && !self.panning
            {
                let team = if state.won {
                    state.rules.wave_team
                } else {
                    player.team
                };
                let core = if state.game_over && !state.rules.pvp {
                    state.teams.get_mut(team).last_core.as_ref()
                } else {
                    None
                };
                let target = if let Some(reference) = core {
                    let building = world.resolve_building_ref(units, reference, None);
                    Vec2::new(building.x, building.y)
                } else if let Some(reference) = &self.handler.spectating {
                    let unit = units.resolve_ref(world, reference, None);
                    Vec2::new(unit.x, unit.y)
                } else {
                    Vec2::new(player.x, player.y)
                };
                camera.lerp_delta(
                    target,
                    if settings.get_bool("smoothcamera") {
                        0.08
                    } else {
                        1.0
                    },
                    delta,
                );
            }
            if pan_camera {
                camera.x += ((input.pointer[0] - screen_size[0] / 2.0) * self.pan_scale)
                    .clamp(-1.0, 1.0)
                    * speed;
                camera.y += ((input.pointer[1] - screen_size[1] / 2.0) * self.pan_scale)
                    .clamp(-1.0, 1.0)
                    * speed;
            }
        }
        // The detached movement branch follows this same actual camera position.
        self.camera_target = *camera;
        self.should_shoot = !scene_has_mouse && !locked && !state.is_editor();
        let binding_key = |binding| match bindings.get(binding) {
            BindingValue::Key(key) => Some(key),
            BindingValue::Axis(_, _) => None,
        };
        // KeyBind.Axis has no single `key`; Java's comparison therefore only
        // disables command mode when both bindings are actual identical keys.
        let boost_conflict = !player.dead(world, units)
            && units
                .unit_type(player.unit(world, units).unwrap().type_id)
                .can_boost
            && matches!(
                (binding_key(Binding::CommandMode), binding_key(Binding::Boost)),
                (Some(command), Some(boost)) if command == boost
            );
        if !locked
            && self.handler.block.is_none()
            && !scene_has_field
            && !scene_has_dialog
            && !boost_conflict
        {
            if settings.get_bool("commandmodehold") {
                self.handler.command_mode = input.down(bindings, Binding::CommandMode);
            } else if input.tap(bindings, Binding::CommandMode) {
                self.handler.command_mode = !self.handler.command_mode;
            }
        } else {
            self.handler.command_mode = false;
        }
        locked
    }

    fn release(input: &InputState, bindings: &KeyBindings, binding: Binding) -> bool {
        match bindings.get(binding) {
            BindingValue::Key(key) => input.released(key),
            BindingValue::Axis(a, b) => input.released(a) || input.released(b),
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
        chat_shown: bool,
        player_is_builder: bool,
        block_rotates: bool,
    ) -> f32 {
        if scene_has_dialog {
            return 0.0;
        }
        let diagonal = input.down(bindings, Binding::DiagonalPlacement);
        let zoom = input.axis_tap(bindings, Binding::Zoom);
        if (!scene_has_scroll || diagonal)
            && !chat_shown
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
        scene_has_dialog: bool,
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
        mut unlocked_event: impl FnMut(ContentValue),
    ) -> io::Result<Vec<DesktopInputEvent>> {
        if frame.state.is_menu() {
            self.update_state(frame.state);
        }
        let player = frame.players.resolve_handle_mut(player_handle);
        self.handler.item_deposit_cooldown -= delta / 60.0;
        self.handler.sync_plans(player, world, units);
        if player.dead(world, units) {
            self.handler.dropping_item = false;
        }
        if player.is_builder(world, units) {
            player.unit_mut(world, units).unwrap().update_building = self.handler.is_building;
        }
        player.selected_block = self.handler.block.clone();
        player.selected_rotation = self.handler.rotation;
        self.handler.was_shooting = player.shooting;
        self.handler.update_controlled_type(player, world, units, delta);
        if !mouse_captured
            && !locked
            && frame.state.rules.possession_allowed
            && input.down(bindings, Binding::Control)
            && input.tap(bindings, Binding::Select)
        {
            let player = frame.players.resolve_handle(player_handle);
            let selected = self.handler.selected_unit(
                cursor_world.x,
                cursor_world.y,
                player,
                world,
                units,
                &frame.state.rules,
            )?;
            let building = self.handler.selected_control_build(
                cursor_world.x,
                cursor_world.y,
                player,
                world,
                units,
                frame.state,
            )?;
            if let Some(unit) = selected {
                super::remote_control::call_unit_control(
                    frame,
                    world,
                    units,
                    combat,
                    Some(player_handle.id()),
                    Some(&unit),
                )?;
                self.should_shoot = false;
                self.handler.recent_respawn_timer = 1.0;
            } else if let Some(building) = building {
                super::remote_control::call_building_control_select(
                    frame,
                    world,
                    units,
                    combat,
                    Some(player_handle.id()),
                    Some(&building),
                )?;
                self.handler.recent_respawn_timer = 1.0;
            }
        }

        // Movement and payload requests precede respawn and placement polling.
        if !locked
            && !scene_has_field
            && !frame.state.is_paused()
            && !frame.players.resolve_handle(player_handle).dead(world, units)
        {
            let player = frame.players.resolve_handle_mut(player_handle);
            let reference = player.unit.clone().unwrap();
            let definition = units.unit_type_ref(player.unit(world, units).unwrap().type_id);
            units.with_unit_ref_mut(world, &reference, |unit, world| {
                let speed =
                    unit.speed(&definition, unit.floor_speed_multiplier(&definition, world));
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
                    if (player.x - self.camera_target.x).powi(2)
                        + (player.y - self.camera_target.y).powi(2)
                        <= 225.0
                    {
                        movement.set(0.0, 0.0);
                        unit.vel.approach(
                            Vec2::new(0.0, 0.0),
                            speed * definition.accel / 2.0 * delta,
                        );
                    }
                } else if input.down(bindings, Binding::MouseMove) {
                    movement
                        .add_xy(
                            (cursor_world.x - player.x) / 25.0 * speed,
                            (cursor_world.y - player.y) / 25.0 * speed,
                        )
                        .limit(speed);
                }
                let boosted = definition.constructor
                    == crate::type_::unit_type::UnitEntityKind::Mech
                    && unit.is_flying();
                let angle = if definition.omni_movement
                    && player.shooting
                    && definition.has_weapons()
                    && definition.face_target
                    && !boosted
                {
                    Angles::angle(cursor_world.x - unit.x, cursor_world.y - unit.y)
                } else {
                    unit.pref_rotation(&definition, world)
                };
                unit.look_at(angle, &definition, delta);
                unit.move_pref(movement, &definition, delta);
                unit.aim(cursor_world.x, cursor_world.y, &definition, true);
                unit.control_weapons(true, player.shooting && !boosted, &definition);
                player.boosting = input.down(bindings, Binding::Boost);
                player.mouse_x = unit.aim_x;
                player.mouse_y = unit.aim_y;
            });
            let unit = units.resolve_ref(world, &reference, None);
            if unit.is_payload_carrier() {
                // WeaponsComp.aim leaves this offset in Tmp.v1 for canDropPayload.
                let aim_offset = Vec2::new(unit.aim_x - unit.x, unit.aim_y - unit.y);
                self.update_payload_keys(
                    input,
                    bindings,
                    &reference,
                    aim_offset,
                    &mut super::payload_input::PayloadInput {
                        player: player_handle,
                        world,
                        units,
                        combat,
                        frame,
                        visibility,
                        advanced_launch_pad_unlocked,
                        sun_id,
                    },
                )?;
            }
            if input.tap(bindings, Binding::Respawn) {
                self.handler.controlled_type = None;
                self.handler.recent_respawn_timer = 1.0;
                self.handler.dropping_item = false;
                super::remote_control::call_unit_clear(
                    frame,
                    world,
                    units,
                    combat,
                    Some(player_handle.id()),
                )?;
            }
        }
        if !scene_has_dialog && !mouse_captured && input.tap(bindings, Binding::Select) {
            if let Some(tile) = world.tile_world(cursor_world.x, cursor_world.y) {
                let position = tile.pos();
                call_input(
                    frame,
                    world,
                    units,
                    combat,
                    Some(player_handle.id()),
                    InputCall::TileTap { tile: Some(position) },
                )?;
            }
        }
        // Gesture callbacks have already marked tappedOne before the original
        // key-release rectangle phase. They retain the original selection.
        if !scene_has_dialog
            && Self::release(input, bindings, Binding::Select)
            && self.handler.command_rect
        {
            self.select_units_rect(cursor_world, world, units, frame, player_handle)?;
        }
        let build_autopause = frame.services.settings.get_bool("buildautopause");
        let player = frame.players.resolve_handle_mut(player_handle);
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
        self.conveyor_pathfinding = frame.services.settings.get_bool("conveyorpathfinding");
        let block_replace = frame.services.settings.get_bool("blockreplace");
        let unlock_context = RuntimeUnlockContext {
            state: frame.state,
            network_client: units.network_client,
            settings: frame.services.settings,
            unlocked_event: &mut unlocked_event,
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
        // Match DesktopInput.pollInputPlayer's buildautopause transition.  The
        // flag is retained so tapping a construct resumes the queue once.
        if build_autopause
            && !locked
            && !scene_has_field
            && !scene_has_dialog
            && self.handler.is_building
            && !player.dead(world, units)
            && player.unit(world, units).is_some_and(|unit| !unit.is_building())
        {
            self.handler.is_building = false;
            self.handler.build_was_auto_paused = true;
        }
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
                            self.handler.tile_tapped(
                                building,
                                player,
                                world,
                                config,
                                unlocks,
                                &BuildingConfigContext {
                                    units,
                                    game: environment.state,
                                    visibility: environment.visibility,
                                    advanced_launch_pad_unlocked: environment
                                        .advanced_launch_pad_unlocked,
                                    planet: environment.state.get_planet(),
                                    sun: environment.sun_id,
                                },
                                input.pointer,
                                &mut events,
                            );
                        }
                    }
                }
            } else if !scene_has_field {
                self.move_schematic(cursor_world);
                if (input.tap(bindings, Binding::SchematicSelect)
                    || input.tap(bindings, Binding::RebuildSelect))
                    && self.mode != PlaceMode::Breaking
                {
                    self.schem_x = World::to_tile(cursor_world.x);
                    self.schem_y = World::to_tile(cursor_world.y);
                }
                if input.tap(bindings, Binding::ClearBuilding) || self.handler.is_placing() {
                    self.clear_schematic();
                }
                if self.select_x == -1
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
                            (!self.handler.select_plans.is_empty()).then_some(schematic);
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
                let mut deselected = false;

                if input.tap(bindings, Binding::Deselect) && self.handler.is_placing() {
                    self.handler.select_block(None);
                    self.mode = PlaceMode::None;
                    deselected = true;
                } else if input.tap(bindings, Binding::Deselect)
                    && !self.handler.select_plans.is_empty()
                {
                    self.clear_schematic();
                    deselected = true;
                }
                if input.tap(bindings, Binding::Deselect)
                    && !deselected
                    && !self.handler.command_mode
                    && !player.dead(world, units)
                {
                    let unit = player.unit_mut(world, units).unwrap();
                    if unit.plans.is_empty() {
                        unit.mine_tile = None;
                    }
                }
                if input.tap(bindings, Binding::ClearBuilding) && !player.dead(world, units) {
                    player.unit_mut(world, units).unwrap().clear_building();
                }

                // Reprioritize the existing plan under the cursor before release
                // flushes a new line or finishes dragging the selected plan.
                if Self::release(input, bindings, Binding::Select)
                    && !mouse_captured
                    && !self.moved_plan
                {
                    if let Some(plan) = self
                        .handler
                        .plan_at(player, units, world, self.cursor_x, self.cursor_y, 1)
                        .cloned()
                    {
                        let plans = &mut player.unit_mut(world, units).unwrap().plans;
                        let matching = plans.iter().position(|other| other.ptr_eq(&plan));
                        if let Some(index) = matching {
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
                        self.handler.flush_plans(
                            &self.handler.select_plans,
                            false,
                            player,
                            world,
                            units,
                            environment,
                        );
                        self.moved_plan = true;
                    } else if self.handler.is_placing() && player.is_builder(world, units) {
                        self.select_x = self.cursor_x;
                        self.select_y = self.cursor_y;
                        self.mode = PlaceMode::Placing;
                        self.update_line(
                            world,
                            units,
                            environment,
                            player.team,
                            input,
                            bindings,
                            block_replace,
                        );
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
                    } else if !self.handler.try_tap_player(
                        cursor_world.x,
                        cursor_world.y,
                        player,
                        world,
                        units,
                    ) {
                        let building = world
                            .build_world(cursor_world.x, cursor_world.y)
                            .map(|build| build.id);
                        if !self.handler.tile_tapped(
                            building,
                            player,
                            world,
                            config,
                            unlocks,
                            &BuildingConfigContext {
                                units,
                                game: environment.state,
                                visibility: environment.visibility,
                                advanced_launch_pad_unlocked: environment
                                    .advanced_launch_pad_unlocked,
                                planet: environment.state.get_planet(),
                                sun: environment.sun_id,
                            },
                            input.pointer,
                            &mut events,
                        ) {
                            self.shoot_or_mine(
                                selected,
                                now_millis,
                                player,
                                world,
                                units,
                                environment,
                            );
                        }
                    }
                    self.select_millis = now_millis;
                    self.previous_selected = selected;
                }
                if !mouse_captured
                    && !deselected
                    && input.tap(bindings, Binding::BreakBlock)
                    && player.is_builder(world, units)
                    && !self.handler.command_mode
                    && !self.handler.is_placing()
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
                            player
                                .unit_mut(world, units)
                                .unwrap()
                                .plans
                                .retain(|other| !other.ptr_eq(&plan));
                        }
                    }
                } else {
                    self.deleting = false;
                }
                if self.mode == PlaceMode::Placing
                    && self.handler.is_placing()
                    && (self.cursor_x != self.last_line_x
                        || self.cursor_y != self.last_line_y
                        || input.tap(bindings, Binding::DiagonalPlacement)
                        || Self::release(input, bindings, Binding::DiagonalPlacement))
                {
                    self.update_line(
                        world,
                        units,
                        environment,
                        player.team,
                        input,
                        bindings,
                        block_replace,
                    );
                }
                // DesktopInput captures the drag direction before adding this tick's
                // manual rotation. The override remains active until leaving placement.
                if self.mode == PlaceMode::Placing && self.handler.block.is_some() {
                    if !self.handler.override_line_rotation
                        && !input.down(bindings, Binding::DiagonalPlacement)
                        && (self.select_x != self.cursor_x || self.select_y != self.cursor_y)
                        && input.axis_tap(bindings, Binding::Rotate) as i32 != 0
                    {
                        self.handler.rotation = ((Angles::angle(
                            (self.cursor_x - self.select_x) as f32,
                            (self.cursor_y - self.select_y) as f32,
                        ) + 45.0)
                            / 90.0) as i32
                            % 4;
                        self.handler.override_line_rotation = true;
                    }
                } else {
                    self.handler.override_line_rotation = false;
                }
                if Self::release(input, bindings, Binding::Select)
                    || Self::release(input, bindings, Binding::BreakBlock)
                {
                    // Keep the mode and drag bounds before the release phase
                    // clears them below.  The desktop deconstruction path also
                    // removes this team's pending rebuild plans; those plans
                    // must be removed with the same rectangle as the local
                    // queue, before any schematic is reapplied.
                    let was_breaking = self.mode == PlaceMode::Breaking;
                    let released_select_x = self.select_x;
                    let released_select_y = self.select_y;
                    let released_cursor_x = self.cursor_x;
                    let released_cursor_y = self.cursor_y;
                    if Self::release(input, bindings, Binding::BreakBlock)
                        && input.down(bindings, Binding::SchematicSelect)
                        && self.mode == PlaceMode::Breaking
                    {
                        self.last_schematic = Some(self.capture_schematic(
                            cursor_world,
                            player,
                            world,
                            environment,
                        )?);
                        self.schem_x = -1;
                        self.schem_y = -1;
                    }
                    match self.mode {
                        PlaceMode::Placing => {
                            self.handler.flush_plans(
                                &self.handler.line_plans,
                                input.down(bindings, Binding::Boost),
                                player,
                                world,
                                units,
                                environment,
                            );
                            self.handler.line_plans.clear();
                            events.push(DesktopInputEvent::LineConfirmed);
                        }
                        PlaceMode::Breaking => {
                            self.handler.remove_selection_with_max(
                                self.select_x,
                                self.select_y,
                                self.cursor_x,
                                self.cursor_y,
                                player,
                                world,
                                units,
                                environment,
                                if input.down(bindings, Binding::SchematicSelect) {
                                    Self::MAX_SCHEMATIC_SIZE
                                } else {
                                    InputHandler::MAX_LENGTH
                                },
                            );
                            if let Some(schematic) = self.last_schematic.take() {
                                self.use_schematic(
                                    &schematic,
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
                    let player_team = player.team;
                    // No query view survives while transfer handlers synchronously
                    // dispatch events that can mutate GameState or Settings.
                    drop(unlock_context);
                    drop(build_environment);
                    if was_breaking {
                        self.handler.remove_team_plans(
                            released_select_x,
                            released_select_y,
                            released_cursor_x,
                            released_cursor_y,
                            player_team,
                            frame.state,
                            world,
                        );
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
                        let overlaps = {
                            let plan_value = plan.borrow();
                            let block = world.resolve_block(plan_value.block.as_ref().unwrap());
                            self.handler
                                .plan_at_except(
                                    player,
                                    units,
                                    world,
                                    plan_value.x,
                                    plan_value.y,
                                    block.size,
                                    Some(&plan),
                                )
                                .is_some()
                        };
                        if overlaps {
                            player
                                .unit_mut(world, units)
                                .unwrap()
                                .plans
                                .retain(|other| !other.ptr_eq(&plan));
                        }
                        // Arc Input.ctrl() uses physical modifiers, not Binding.control.
                        let ctrl = if cfg!(target_os = "macos") {
                            input.pressed(Key::Sym)
                        } else {
                            input.pressed(Key::ControlLeft) || input.pressed(Key::ControlRight)
                        };
                        if ctrl {
                            events.push(DesktopInputEvent::HideInventory);
                            config.hide_config();
                            config.plan_config.show_config(
                                plan,
                                world,
                                &RuntimeUnlockContext {
                                    state: frame.state,
                                    network_client: units.network_client,
                                    settings: frame.services.settings,
                                    unlocked_event,
                                },
                                &BuildingConfigContext {
                                    units,
                                    game: frame.state,
                                    visibility,
                                    advanced_launch_pad_unlocked,
                                    planet: frame.state.get_planet(),
                                    sun: sun_id,
                                },
                            );
                        } else {
                            config.plan_config.hide();
                        }
                    }
                }
            }
        }
        // The source applies wheel rotation after its release/flush phase.
        // Reborrow the actual frame here: dropping items can synchronously
        // change state before a new placement query is made.
        if !locked
            && !scene_has_dialog
            && !scene_has_field
            && !frame
                .players
                .resolve_handle(player_handle)
                .dead(world, units)
        {
            let player = frame.players.resolve_handle_mut(player_handle);
            if player.shooting {
                let unit = player.unit(world, units).unwrap();
                let definition = units.unit_type(unit.type_id);
                if self.handler.block.is_some()
                    || self.handler.dropping_item
                    || unit.actively_building(
                        definition, world, &frame.state.rules, frame.state.is_editor(),
                    )
                    || (unit.is_mech && unit.is_flying())
                    || unit.mine_tile.is_some()
                    || self.handler.command_mode
                {
                    player.shooting = false;
                }
            }
            let rotation = input.axis_tap(bindings, Binding::Rotate) as i32;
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
                    self.update_line(
                        world,
                        units,
                        &environment,
                        team,
                        input,
                        bindings,
                        block_replace,
                    );
                } else if !self.handler.select_plans.is_empty() {
                    self.rotate_schematic(world, rotation.signum())?;
                }
            }
        }
        if !locked
            && !scene_has_dialog
            && !scene_has_field
            && !mouse_captured
            && !frame
                .players
                .resolve_handle(player_handle)
                .dead(world, units)
            && self.handler.command_mode
            && world.tile_world(cursor_world.x, cursor_world.y).is_some()
            && !self.handler.command_units.borrow().is_empty()
            && input.tap(bindings, Binding::CommandQueue)
            && !matches!(bindings.get(Binding::CommandQueue), BindingValue::Key(key) if key.key_type() == super::binding::KeyType::Mouse)
        {
            self.command_tap_position(
                cursor_world,
                true,
                world,
                units,
                combat,
                frame,
                player_handle,
            )?;
        }
        let rotation = input.axis_tap(bindings, Binding::Rotate);
        if !locked
            && !scene_has_dialog
            && !scene_has_field
            && !mouse_captured
            && !self.handler.is_placing()
            && rotation != 0.0
            && input.down(bindings, Binding::RotatePlaced)
        {
            let player = frame.players.resolve_handle(player_handle);
            if !player.dead(world, units) {
                let (x, y) = self.handler.tile_position(
                    world,
                    cursor_world.x,
                    cursor_world.y,
                    self.mode == PlaceMode::Breaking,
                );
                if let Some(building) = world.build(x, y) {
                    let block = world.resolve_block(&building.block);
                    if Teams::can_interact(player.team, building.team)
                        && block.rotate
                        && block.quick_rotate
                    {
                        let build = building.object_ref();
                        call_input(
                            frame,
                            world,
                            units,
                            combat,
                            Some(player_handle.id()),
                            InputCall::RotateBlock {
                                build: Some(build),
                                direction: rotation > 0.0,
                            },
                        )?;
                    }
                }
            }
        }
        let player = frame.players.resolve_handle_mut(player_handle);
        if self.handler.block.is_none() {
            self.handler.line_plans.clear();
        }
        if scene_has_dialog {
            if !input.down(bindings, Binding::Select) {
                player.shooting = false;
            }
            if self.mode == PlaceMode::Breaking && !input.down(bindings, Binding::BreakBlock) {
                self.mode = PlaceMode::None;
            }
            if self.mode == PlaceMode::Placing && !input.down(bindings, Binding::Select) {
                self.mode = PlaceMode::None;
            }
        }
        if Self::release(input, bindings, Binding::Select) {
            player.shooting = false;
        }
        config
            .plan_config
            .validate(&self.handler.select_plans, player, world, units);
        Ok(events)
    }

    /// Both keys deliberately share the tap/hold clocks. A pickup can affect
    /// the payload immediately before a drop in the same input frame.
    fn update_payload_keys(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        carrier: &crate::entities::UnitRef,
        aim_offset: Vec2,
        payload: &mut super::payload_input::PayloadInput<'_, '_, '_>,
    ) -> io::Result<()> {
        for binding in [Binding::PickupCargo, Binding::DropCargo] {
            let tapped = input.tap(bindings, binding);
            if tapped || (input.down(bindings, binding)
                && now_millis() - self.last_payload_key_hold_millis > 20
                && now_millis() - self.last_payload_key_tap_millis > 200)
            {
                if binding == Binding::PickupCargo {
                    payload.try_pickup(carrier)?;
                } else {
                    payload.try_drop(carrier, aim_offset)?;
                }
                if tapped {
                    self.last_payload_key_tap_millis = now_millis();
                } else {
                    self.last_payload_key_hold_millis = now_millis();
                }
            }
        }
        Ok(())
    }

    /// Mirrors DesktopInput.updateState's menu transition.  Hosts that do not
    /// route a full UI reset still get the same placement state cleanup.
    pub fn update_state(&mut self, state: &crate::game::GameState) {
        self.handler.update_state(state);
        if state.is_menu() {
            self.last_schematic = None;
            self.handler.dropping_item = false;
            self.mode = PlaceMode::None;
            self.handler.block = None;
            self.selected_plan = None;
            self.handler.select_plans.clear();
            self.handler.line_plans.clear();
            self.select_x = -1;
            self.select_y = -1;
            self.schem_x = -1;
            self.schem_y = -1;
        }
    }
    fn shoot_or_mine(
        &mut self,
        selected: Option<TilePosition>,
        now_millis: i64,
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
                units.unit_type(unit.type_id),
                world,
                &environment.state.rules,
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
        {
            player.shooting = self.should_shoot;
        }
    }
    fn update_line(
        &mut self,
        world: &World,
        units: &UnitWorld,
        environment: &BuildEnvironment<'_>,
        team: crate::TeamId,
        input: &InputState,
        bindings: &KeyBindings,
        block_replace: bool,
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
            self.conveyor_pathfinding,
            block_replace,
        );
        self.last_line_x = self.cursor_x;
        self.last_line_y = self.cursor_y;
    }
}
