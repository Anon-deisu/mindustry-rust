// Source: core/src/mindustry/input/MobileInput.java (input and gesture callbacks)
// Source: core/src/mindustry/input/InputHandler.java (tileTapped, touch routing)
use super::{Gesture, MobileContext, MobileInput, TouchEvent, TouchPhase};
use crate::{
    arc::math::Vec2,
    ctype::RuntimeUnlockContext,
    entities::units::{BuildPlan, BuildPlanRef},
    game::event_type::Trigger,
    input::{DesktopInputEvent, PlaceMode},
    net::input_calls::{InputCall, call_input, call_ping_location},
    ui::fragments::block_config_fragment::BuildingConfigContext,
};
use std::io;

impl MobileInput {
    pub fn touch(
        &mut self,
        event: TouchEvent,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<Vec<DesktopInputEvent>> {
        let mut output = Vec::new();
        if event.phase == TouchPhase::Cancel {
            self.cancel(ctx.handler);
            return Ok(output);
        }
        for gesture in self.detector.handle(event) {
            self.gesture(gesture, ctx, &mut output)?;
        }
        let point = ctx.camera.world_point(event.position);
        self.cursor_world = point;
        match event.phase {
            TouchPhase::Down => self.touch_down(event.pointer, point, ctx)?,
            TouchPhase::Up => {
                let was_touched = self.detector.any_touched();
                self.touch_up(was_touched, point, ctx, &mut output)?;
                ctx.handler
                    .select_units_rect(point, ctx.world, ctx.units, ctx.frame, ctx.player)?;
            }
            TouchPhase::Drag => {}
            TouchPhase::Cancel => unreachable!(),
        }
        Ok(output)
    }

    pub(super) fn gesture(
        &mut self,
        gesture: Gesture,
        ctx: &mut MobileContext<'_, '_, '_>,
        events: &mut Vec<DesktopInputEvent>,
    ) -> io::Result<()> {
        match gesture {
            Gesture::Tap { position, count } => self.tap(position, count, ctx, events)?,
            Gesture::LongPress { position } => self.long_press(position, ctx)?,
            Gesture::Pan { position, delta } => {
                self.pan(delta, ctx);
                self.cursor_world = ctx.camera.world_point(position);
            }
            Gesture::PanStop => self.pan_stop(),
            Gesture::Zoom {
                initial_distance,
                distance,
            } => self.zoom(initial_distance, distance, ctx),
            Gesture::Pinch { .. } | Gesture::PinchStop | Gesture::Fling { .. } => {}
        }
        Ok(())
    }

    fn touch_down(
        &mut self,
        pointer: usize,
        point: Vec2,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<()> {
        if ctx.frame.state.is_menu() || ctx.locked() {
            return Ok(());
        }
        self.down = true;
        if ctx.dead() {
            return Ok(());
        }
        let (tile_x, tile_y) = self.tile_position(ctx, point);
        let tile = ctx.world.tile(tile_x, tile_y);
        if tile.is_none() || ctx.scene.has_mouse {
            return Ok(());
        }
        self.selecting = self.has_plan((tile_x, tile_y), ctx) && !ctx.handler.command_mode;
        if pointer == 0 && !self.selecting {
            if self.schematic_mode && ctx.handler.block.is_none() {
                self.mode = if self.rebuild_mode {
                    PlaceMode::RebuildSelect
                } else {
                    PlaceMode::SchematicSelect
                };
                let (x, y) = self.tile_position(ctx, point);
                self.line_start_x = x;
                self.line_start_y = y;
                self.last_line_x = x;
                self.last_line_y = y;
            } else if !ctx.handler.try_tap_player(
                point.x,
                point.y,
                ctx.frame.players.resolve_handle(ctx.player),
                ctx.world,
                ctx.units,
            ) && ctx.frame.services.settings.get_bool("keyboard")
            {
                ctx.frame.players.resolve_handle_mut(ctx.player).shooting =
                    !ctx.frame.state.is_editor();
            }
        }
        Ok(())
    }

    fn touch_up(
        &mut self,
        was_touched: bool,
        point: Vec2,
        ctx: &mut MobileContext<'_, '_, '_>,
        events: &mut Vec<DesktopInputEvent>,
    ) -> io::Result<()> {
        self.last_zoom = ctx.camera.target_scale;
        if !was_touched {
            self.down = false;
        }
        self.manual_shooting = false;
        self.selecting = false;
        self.cursor_world = point;
        if self.line_mode {
            let (x, y) = self.tile_position(ctx, point);
            if self.is_placing(ctx.handler) {
                self.flush_select_plans(ctx);
                events.push(DesktopInputEvent::LineConfirmed);
            } else if self.mode == PlaceMode::Breaking {
                self.remove_selection(
                    (self.line_start_x, self.line_start_y),
                    (x, y),
                    true,
                    super::InputHandler::MAX_LENGTH,
                    ctx,
                )?;
            }
            self.line_mode = false;
        } else if matches!(
            self.mode,
            PlaceMode::SchematicSelect | PlaceMode::RebuildSelect
        ) {
            self.confirm_selection(ctx)?;
        } else if !ctx.dead() {
            let build = ctx
                .world
                .build_world(point.x, point.y)
                .map(|building| building.id);
            ctx.handler.try_drop_items(
                build,
                point.x,
                point.y,
                ctx.player,
                ctx.world,
                ctx.units,
                ctx.combat,
                ctx.frame,
                ctx.frame.state.is_paused(),
            )?;
        }
        Ok(())
    }

    fn long_press(
        &mut self,
        screen: [f32; 2],
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<()> {
        if ctx.frame.state.is_menu() || ctx.dead() || ctx.locked() {
            return Ok(());
        }
        let point = ctx.camera.world_point(screen);
        let (x, y) = self.tile_position(ctx, point);
        if ctx.scene.has_mouse || self.schematic_mode {
            return Ok(());
        }
        if self.mode == PlaceMode::None {
            if ctx.handler.command_mode {
                ctx.handler.tapped_one = false;
                ctx.handler.command_rect = true;
                ctx.handler.command_rect_x = point.x;
                ctx.handler.command_rect_y = point.y;
            } else {
                self.payload_target = None;
                self.begin_payload_or_shooting(ctx, point)?;
            }
            if !ctx.frame.state.is_paused() {
                ctx.frame.emit_position_effect(
                    ctx.world,
                    "select",
                    point.x,
                    point.y,
                    0.0,
                    crate::arc::graphics::Color::WHITE,
                );
            }
        } else if ctx.world.tile(x, y).is_some() {
            self.line_start_x = x;
            self.line_start_y = y;
            self.last_line_x = x;
            self.last_line_y = y;
            self.line_mode = true;
            if self.mode == PlaceMode::Breaking {
                if !ctx.frame.state.is_paused() {
                    ctx.frame.emit_position_effect(
                        ctx.world,
                        "tapBlock",
                        point.x,
                        point.y,
                        1.0,
                        crate::arc::graphics::Color::WHITE,
                    );
                }
            } else if let Some(reference) = ctx.handler.block.as_ref() {
                let block = ctx.world.resolve_block(reference);
                let (offset, size) = (block.offset, block.size as f32);
                self.update_line(ctx, x, y);
                if !ctx.frame.state.is_paused() {
                    ctx.frame.emit_position_effect(
                        ctx.world,
                        "tapBlock",
                        point.x + offset,
                        point.y + offset,
                        size,
                        crate::arc::graphics::Color::WHITE,
                    );
                }
            }
        }
        Ok(())
    }

    fn tap(
        &mut self,
        screen: [f32; 2],
        count: i32,
        ctx: &mut MobileContext<'_, '_, '_>,
        events: &mut Vec<DesktopInputEvent>,
    ) -> io::Result<()> {
        if ctx.frame.state.is_menu() || self.line_mode || ctx.locked() {
            return Ok(());
        }
        let point = ctx.camera.world_point(screen);
        let (x, y) = self.tile_position(ctx, point);
        let Some(cursor) = ctx.world.tile(x, y) else {
            return Ok(());
        };
        if ctx.scene.has_mouse {
            return Ok(());
        }
        let cursor_pos = cursor.pos();
        call_input(
            ctx.frame,
            ctx.world,
            ctx.units,
            ctx.combat,
            Some(ctx.player.id()),
            InputCall::TileTap {
                tile: Some(cursor_pos),
            },
        )?;
        if !ctx.dead() {
            self.check_targets(ctx, point);
        }

        let linked = ctx
            .world
            .tile_building(x, y)
            .map(|tile| (tile.x as i32, tile.y as i32));
        if !ctx.handler.command_mode
            && let Some(plan) = self.get_plan((x, y), ctx)
        {
            self.remove_plan(&plan, ctx.handler);
        } else if self.is_placing(ctx.handler)
            && let Some(block_id) = ctx.handler.block.as_ref()
            && ctx.handler.valid_place(
                &ctx.environment().context(ctx.world, ctx.units),
                ctx.frame.players.resolve_handle(ctx.player),
                x,
                y,
                block_id,
                ctx.handler.rotation,
                false,
            )
            && !self.overlaps_plan(x, y, block_id, ctx)
        {
            let block = ctx.world.resolve_block(block_id);
            let plan: BuildPlanRef =
                BuildPlan::configured(x, y, ctx.handler.rotation, block, block.next_config())
                    .into();
            self.last_placed = Some(plan.clone());
            ctx.handler.select_plans.push(plan);
        } else if self.mode == PlaceMode::Breaking
            && let Some((bx, by)) = linked
            && self.valid_break((bx, by), ctx)
            && !self.has_plan((bx, by), ctx)
        {
            ctx.handler
                .select_plans
                .push(BuildPlan::breaking(bx, by, ctx.world).into());
        } else if (ctx.handler.command_mode && !ctx.handler.command_units.borrow().is_empty())
            || !ctx.handler.command_buildings.is_empty()
        {
            ctx.handler.tapped_one = true;
            if !ctx.handler.command_units.borrow().is_empty()
                || !ctx.handler.command_buildings.is_empty()
            {
                ctx.handler.command_tap_position(
                    point,
                    self.queue_command_mode,
                    ctx.world,
                    ctx.units,
                    ctx.combat,
                    ctx.frame,
                    ctx.player,
                )?;
            }
        } else if ctx.handler.command_mode {
            ctx.handler.tapped_one = true;
            if count >= 2 {
                let team = ctx.frame.players.resolve_handle(ctx.player).team;
                if let Some(reference) =
                    crate::input::command_selection_queries::selected_command_unit(
                        ctx.world, ctx.units, team, point.x, point.y,
                    )
                {
                    let type_id = ctx.units.resolve_ref(ctx.world, &reference, None).type_id;
                    ctx.handler.command_units.borrow_mut().clear();
                    let selected = crate::input::command_selection_queries::selected_command_units(
                        ctx.world,
                        ctx.units,
                        team,
                        ctx.camera.view.x - ctx.camera.view.width / 2.0,
                        ctx.camera.view.y - ctx.camera.view.height / 2.0,
                        ctx.camera.view.width,
                        ctx.camera.view.height,
                        |unit| unit.type_id == type_id,
                    );
                    ctx.handler.command_units.borrow_mut().extend(selected);
                    ctx.frame
                        .fire_trigger(ctx.world, ctx.units, Trigger::UnitCommandChange)?;
                }
            } else {
                ctx.handler
                    .tap_command_unit(point, ctx.world, ctx.units, ctx.frame, ctx.player)?;
            }
        } else if count == 3 && ctx.frame.services.net.active() {
            call_ping_location(ctx.frame, Some(ctx.player.id()), point.x, point.y)?;
        } else {
            self.control_or_mine(point, x, y, linked, count, ctx, events)?;
        }
        Ok(())
    }

    fn control_or_mine(
        &mut self,
        point: Vec2,
        x: i32,
        y: i32,
        linked: Option<(i32, i32)>,
        count: i32,
        ctx: &mut MobileContext<'_, '_, '_>,
        events: &mut Vec<DesktopInputEvent>,
    ) -> io::Result<()> {
        if ctx.dead() {
            return Ok(());
        }
        if count >= 2 {
            self.payload_target = None;
            if ctx.frame.state.rules.possession_allowed
                && let Some(reference) = self.unit_tapped.clone()
                && ctx.units.resolve_ref(ctx.world, &reference, None).is_ai()
                && ctx.units.resolve_ref(ctx.world, &reference, None).team
                    == ctx.frame.players.resolve_handle(ctx.player).team
                && !ctx.units.resolve_ref(ctx.world, &reference, None).dead
                && ctx
                    .units
                    .unit_type(ctx.units.resolve_ref(ctx.world, &reference, None).type_id)
                    .player_controllable
            {
                crate::input::remote_control::call_unit_control(
                    ctx.frame,
                    ctx.world,
                    ctx.units,
                    ctx.combat,
                    Some(ctx.player.id()),
                    Some(&reference),
                )?;
                ctx.handler.recent_respawn_timer = 1.0;
            } else if ctx.frame.state.rules.possession_allowed
                && let Some(reference) = self.building_tapped.clone()
            {
                crate::input::remote_control::call_building_control_select(
                    ctx.frame,
                    ctx.world,
                    ctx.units,
                    ctx.combat,
                    Some(ctx.player.id()),
                    Some(&reference),
                )?;
                ctx.handler.recent_respawn_timer = 1.0;
            } else {
                let repaired = self.repair_derelict((x, y), ctx)?;
                if !repaired
                    && !ctx.handler.try_stop_mine(
                        ctx.frame.players.resolve_handle(ctx.player),
                        ctx.world,
                        ctx.units,
                        ctx.frame.state,
                    )
                {
                    let player = ctx.frame.players.resolve_handle(ctx.player);
                    ctx.handler.tile_tapped(
                        ctx.world
                            .tile_building(x, y)
                            .and_then(|tile| tile.build_id()),
                        player,
                        ctx.world,
                        ctx.config,
                        &RuntimeUnlockContext {
                            state: ctx.frame.state,
                            network_client: ctx.units.network_client,
                            settings: ctx.frame.services.settings,
                            unlocked_event: |key| ctx.unlock_events.push(key),
                        },
                        &BuildingConfigContext {
                            units: ctx.units,
                            game: ctx.frame.state,
                            visibility: ctx.visibility,
                            advanced_launch_pad_unlocked: ctx.advanced_launch_pad_unlocked,
                            planet: ctx.frame.state.get_planet(),
                            sun: ctx.sun_id,
                        },
                        ctx.input.pointer,
                        events,
                    );
                    ctx.handler.try_begin_mine(
                        Some(ctx.world.tile(x, y).unwrap().pos()),
                        ctx.frame.players.resolve_handle(ctx.player),
                        ctx.world,
                        ctx.units,
                        ctx.scene.has_mouse,
                        ctx.frame.services.settings.get_bool("doubletapmine"),
                    );
                }
            }
            return Ok(());
        }

        let player = ctx.frame.players.resolve_handle(ctx.player);
        self.unit_tapped = ctx.handler.selected_unit(
            point.x,
            point.y,
            player,
            ctx.world,
            ctx.units,
            &ctx.frame.state.rules,
        )?;
        self.building_tapped = ctx.handler.selected_control_build(
            point.x,
            point.y,
            player,
            ctx.world,
            ctx.units,
            ctx.frame.state,
        )?;
        let repaired = self.repair_derelict((x, y), ctx)?;
        let stopped = ctx.handler.try_stop_mine(
            ctx.frame.players.resolve_handle(ctx.player),
            ctx.world,
            ctx.units,
            ctx.frame.state,
        );
        let near_player = ctx.handler.try_tap_player(
            point.x,
            point.y,
            ctx.frame.players.resolve_handle(ctx.player),
            ctx.world,
            ctx.units,
        );
        let build = linked
            .and_then(|(bx, by)| ctx.world.tile(bx, by))
            .and_then(|tile| tile.build_id());
        let player = ctx.frame.players.resolve_handle(ctx.player);
        let unlock = RuntimeUnlockContext {
            state: ctx.frame.state,
            network_client: ctx.units.network_client,
            settings: ctx.frame.services.settings,
            unlocked_event: |key| ctx.unlock_events.push(key),
        };
        let building_context = BuildingConfigContext {
            units: ctx.units,
            game: ctx.frame.state,
            visibility: ctx.visibility,
            advanced_launch_pad_unlocked: ctx.advanced_launch_pad_unlocked,
            planet: ctx.frame.state.get_planet(),
            sun: ctx.sun_id,
        };
        let consumed = ctx.handler.tile_tapped(
            build,
            player,
            ctx.world,
            ctx.config,
            &unlock,
            &building_context,
            ctx.input.pointer,
            events,
        );
        if !repaired
            && !stopped
            && !near_player
            && !consumed
            && self.mode == PlaceMode::None
            && !ctx.frame.services.settings.get_bool("doubletapmine")
        {
            ctx.handler.try_begin_mine(
                Some(ctx.world.tile(x, y).unwrap().pos()),
                player,
                ctx.world,
                ctx.units,
                ctx.scene.has_mouse,
                ctx.frame.services.settings.get_bool("doubletapmine"),
            );
        }
        Ok(())
    }
}
