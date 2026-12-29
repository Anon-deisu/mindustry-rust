// Source: core/src/mindustry/input/MobileInput.java (input and gesture callbacks)
// Source: core/src/mindustry/input/InputHandler.java (tileTapped, touch routing)
use super::{Gesture, MobileContext, MobileInput, TouchEvent, TouchPhase};
use crate::{
    arc::math::Vec2,
    entities::units::{BuildPlan, BuildPlanRef},
    input::{DesktopInputEvent, InputHandler, PlaceMode, input_handler::InputWorld, remote_control},
    net::input_calls::{InputCall, call_input, call_ping_location},
    world::TILE_SIZE,
};
use std::io;

impl MobileInput {
    pub fn touch(
        &mut self,
        event: TouchEvent,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<Vec<DesktopInputEvent>> {
        let mut output = Vec::new();
        self.poll_destroyed(ctx);
        for gesture in self.detector.handle(event) {
            self.gesture(gesture, ctx, &mut output)?;
        }
        let point = ctx.camera.world_point(event.position);
        self.cursor_world = ctx.camera.world_point(self.detector.position(0));
        match event.phase {
            TouchPhase::Down => self.touch_down(event.pointer, point, ctx),
            TouchPhase::Up => {
                self.touch_up(point, ctx)?;
                ctx.handler.select_units_rect(
                    self.cursor_world,
                    ctx.world,
                    ctx.units,
                    ctx.frame,
                    ctx.player,
                )?;
            }
            TouchPhase::Drag => {}
            TouchPhase::Cancel => {
                self.cancel(ctx.handler);
                ctx.frame.players.resolve_handle_mut(ctx.player).shooting = false;
            }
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
            Gesture::Pan { delta, .. } => self.pan(delta, ctx),
            Gesture::PanStop => self.pan_stop(),
            Gesture::Zoom {
                initial_distance,
                distance,
            } => self.zoom(initial_distance, distance, ctx),
            Gesture::Pinch { .. } | Gesture::PinchStop | Gesture::Fling { .. } => {}
        }
        Ok(())
    }

    fn touch_down(&mut self, pointer: usize, point: Vec2, ctx: &mut MobileContext<'_, '_, '_>) {
        if ctx.frame.state.is_menu() || ctx.locked() {
            return;
        }
        self.down = true;
        if ctx.dead() {
            return;
        }
        let (tile_x, tile_y) = self.tile_position(ctx, point);
        let tile = ctx.world.tile(tile_x, tile_y);
        if tile.is_none() || ctx.scene.has_mouse {
            return;
        }
        self.selecting = self.has_plan((tile_x, tile_y), ctx) && !ctx.handler.command_mode;
        if pointer == 0 && !self.selecting {
            if self.schematic_mode && !ctx.handler.is_placing() {
                self.mode = if self.rebuild_mode {
                    PlaceMode::RebuildSelect
                } else {
                    PlaceMode::SchematicSelect
                };
                self.line_start_x = tile_x;
                self.line_start_y = tile_y;
                self.last_line_x = tile_x;
                self.last_line_y = tile_y;
            } else if !ctx.handler.try_tap_player_in_range(
                point.x,
                point.y,
                ctx.frame.players.resolve_handle(ctx.player),
                ctx.world,
                ctx.units,
                InputHandler::MOBILE_PLAYER_SELECT_RANGE,
            ) && ctx.frame.services.settings.get_bool("keyboard")
            {
                ctx.frame.players.resolve_handle_mut(ctx.player).shooting =
                    !ctx.frame.state.is_editor();
            }
        }
    }

    fn touch_up(
        &mut self,
        point: Vec2,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<()> {
        self.last_zoom = ctx.camera.target_scale;
        if !self.detector.any_touched() {
            self.down = false;
        }
        self.manual_shooting = false;
        self.selecting = false;
        if self.line_mode {
            let (x, y) = self.tile_position(ctx, point);
            if self.is_placing(ctx.handler) {
                self.flush_select_plans(ctx);
                InputHandler::fire_line_confirmed(ctx.world, ctx.units, ctx.combat, ctx.frame)?;
            } else if self.mode == PlaceMode::Breaking {
                ctx.handler.remove_selection(
                    (self.line_start_x, self.line_start_y),
                    (x, y),
                    true,
                    InputHandler::MAX_LENGTH,
                    ctx.player,
                    ctx.world,
                    ctx.units,
                    ctx.combat,
                    ctx.frame,
                )?;
            }
            self.line_mode = false;
        } else if matches!(
            self.mode,
            PlaceMode::SchematicSelect | PlaceMode::RebuildSelect
        ) {
            self.confirm_selection(ctx)?;
        } else if !ctx.dead() {
            let (x, y) = self.tile_position(ctx, point);
            let build = ctx.world.tile(x, y).and_then(|tile| tile.build_id());
            ctx.handler.try_drop_items_in_range(
                build,
                point.x,
                point.y,
                ctx.player,
                ctx.world,
                ctx.units,
                ctx.combat,
                ctx.frame,
                ctx.frame.state.is_paused(),
                InputHandler::MOBILE_PLAYER_SELECT_RANGE,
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
                        x as f32 * TILE_SIZE,
                        y as f32 * TILE_SIZE,
                        1.0,
                        crate::arc::graphics::Color::WHITE,
                    );
                }
            } else if let Some(reference) = ctx.handler.block().as_ref() {
                let block = ctx.world.resolve_block(reference);
                let (offset, size) = (block.offset, block.size as f32);
                self.update_line(ctx, x, y);
                if !ctx.frame.state.is_paused() {
                    ctx.frame.emit_position_effect(
                        ctx.world,
                        "tapBlock",
                        x as f32 * TILE_SIZE + offset,
                        y as f32 * TILE_SIZE + offset,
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
        let cursor = cursor.object_ref();
        call_input(
            ctx.frame,
            ctx.world,
            ctx.units,
            ctx.combat,
            Some(ctx.player.id()),
            InputCall::TileTap {
                tile: Some(cursor.clone()),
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
            && let Some(block_id) = ctx.handler.block().as_ref()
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
            ctx.handler.command_tap_position(
                point,
                self.queue_command_mode,
                ctx.world,
                ctx.units,
                ctx.combat,
                ctx.frame,
                ctx.player,
            )?;
        } else if ctx.handler.command_mode {
            // Desktop's typed-unit double tap is a different gesture. A mobile
            // tap selects one unit or building; the next tap issues an order.
            ctx.handler
                .tap_command_unit(point, ctx.world, ctx.units, ctx.frame, ctx.player)?;
        } else if count == 3 && ctx.frame.services.net.active() {
            call_ping_location(ctx.frame, ctx.player.id(), point.x, point.y)?;
        } else {
            let building = linked
                .and_then(|(bx, by)| ctx.world.tile(bx, by))
                .and_then(|tile| tile.build_id());
            self.control_or_mine(
                point,
                (x, y),
                cursor.pos(),
                building,
                screen,
                count,
                ctx,
                events,
            )?;
        }
        Ok(())
    }

    fn control_or_mine(
        &mut self,
        point: Vec2,
        tile: (i32, i32),
        position: crate::TilePosition,
        building: Option<crate::EntityId>,
        screen: [f32; 2],
        count: i32,
        ctx: &mut MobileContext<'_, '_, '_>,
        events: &mut Vec<DesktopInputEvent>,
    ) -> io::Result<()> {
        let player = ctx.frame.players.resolve_handle(ctx.player);
        let double_tap_mine = ctx.frame.services.settings.get_bool("doubletapmine");
        if count == 2 {
            self.payload_target = None;
            let possession = ctx.frame.state.rules.possession_allowed;
            if possession
                && let Some(reference) = self.unit_tapped.as_ref().filter(|reference| {
                    let unit = ctx.units.resolve_ref(ctx.world, reference, None);
                    unit.is_ai()
                        && unit.team == player.team
                        && !unit.dead
                        && remote_control::player_controllable(ctx.world, ctx.units, reference)
                })
            {
                remote_control::call_unit_control(
                    ctx.frame,
                    ctx.world,
                    ctx.units,
                    ctx.combat,
                    Some(ctx.player.id()),
                    Some(reference),
                )?;
                ctx.handler.recent_respawn_timer = 1.0;
            } else if possession && let Some(reference) = &self.building_tapped {
                remote_control::call_building_control_select(
                    ctx.frame,
                    ctx.world,
                    ctx.units,
                    ctx.combat,
                    Some(ctx.player.id()),
                    Some(reference),
                )?;
                ctx.handler.recent_respawn_timer = 1.0;
            } else if !ctx.handler.try_begin_mine(
                Some(position),
                player,
                ctx.world,
                ctx.units,
                ctx.scene.has_mouse,
                double_tap_mine,
            ) {
                Self::tile_tapped(ctx, building, screen, events)?;
            }
            return Ok(());
        }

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

        // Each step consumes the tap. In particular, neither stopping mining
        // nor tapping the player's stack should close the selected inventory.
        if self.repair_derelict(tile, ctx)? {
            return Ok(());
        }
        let player = ctx.frame.players.resolve_handle(ctx.player);
        if ctx
            .handler
            .try_stop_mine(player, ctx.world, ctx.units, ctx.frame.state)
            || ctx.handler.can_tap_player_in_range(
                point.x,
                point.y,
                player,
                ctx.world,
                ctx.units,
                InputHandler::MOBILE_PLAYER_SELECT_RANGE,
            )
            || Self::tile_tapped(ctx, building, screen, events)?
            || self.mode != PlaceMode::None
            || double_tap_mine
        {
            return Ok(());
        }
        ctx.handler.try_begin_mine(
            Some(position),
            ctx.frame.players.resolve_handle(ctx.player),
            ctx.world,
            ctx.units,
            ctx.scene.has_mouse,
            double_tap_mine,
        );
        Ok(())
    }

    fn tile_tapped(
        ctx: &mut MobileContext<'_, '_, '_>,
        building: Option<crate::EntityId>,
        screen: [f32; 2],
        events: &mut Vec<DesktopInputEvent>,
    ) -> io::Result<bool> {
        ctx.handler.tile_tapped(
            building,
            InputWorld {
                player: ctx.player,
                world: ctx.world,
                units: ctx.units,
                combat: ctx.combat,
                frame: ctx.frame,
                visibility: ctx.visibility,
                advanced_launch_pad_unlocked: ctx.advanced_launch_pad_unlocked,
                sun_id: ctx.sun_id,
            },
            ctx.config,
            |key| ctx.unlock_events.push(key),
            screen,
            events,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::{events::EventListener, settings::SettingValue},
        content::{Blocks, Items, UnitTypes},
        core::simulation_events::SimulationEvents,
        entities::{UnitRef, unit_creation::UnitCreateContext},
        game::{event_type::{LineConfirmEvent, UnitDestroyEvent}, team::SHARDED},
        input::mobile_input::{MobileAction, movement::with_mobile_context},
    };
    use std::{cell::Cell, rc::Rc};

    fn event(phase: TouchPhase, x: f32, millis: u64) -> TouchEvent {
        TouchEvent {
            phase,
            pointer: 0,
            position: [x, 240.0],
            time_ns: millis * 1_000_000,
        }
    }

    fn tap(
        mobile: &mut MobileInput,
        ctx: &mut MobileContext<'_, '_, '_>,
        x: f32,
        millis: u64,
    ) -> io::Result<Vec<DesktopInputEvent>> {
        mobile.touch(event(TouchPhase::Down, x, millis), ctx)?;
        mobile.touch(event(TouchPhase::Up, x, millis + 50), ctx)
    }

    fn spawn(
        ctx: &mut MobileContext<'_, '_, '_>,
        ty: crate::ContentId,
        x: f32,
    ) -> io::Result<UnitRef> {
        ctx.units.spawn_ref(
            ty,
            SHARDED,
            x,
            80.0,
            0.0,
            &mut UnitCreateContext {
                world: ctx.world,
                frame: ctx.frame,
            },
        )
    }

    #[test]
    fn a_pinch_uses_its_original_scale_then_hands_pan_to_the_remaining_finger() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            mobile.touch(event(TouchPhase::Down, 320.0, 1), ctx)?;
            let other = |phase, x, ms| TouchEvent {
                pointer: 1,
                ..event(phase, x, ms)
            };
            mobile.touch(other(TouchPhase::Down, 352.0, 10), ctx)?;
            mobile.touch(other(TouchPhase::Drag, 384.0, 20), ctx)?;
            assert_eq!(ctx.camera.target_scale, 4.0);
            mobile.touch(other(TouchPhase::Drag, 440.0, 30), ctx)?;
            assert_eq!(ctx.camera.target_scale, ctx.camera.max_scale);
            mobile.touch(other(TouchPhase::Drag, 344.0, 40), ctx)?;
            assert_eq!(ctx.camera.target_scale, 1.5);
            assert_eq!(mobile.cursor_world, Vec2::new(80.0, 80.0));
            mobile.touch(other(TouchPhase::Up, 344.0, 50), ctx)?;
            assert!(mobile.down);
            assert_eq!(mobile.last_zoom, 1.5);
            mobile.touch(event(TouchPhase::Drag, 352.0, 60), ctx)?;
            assert_eq!(ctx.camera.view.x, 64.0);
            assert!(
                mobile
                    .touch(event(TouchPhase::Up, 352.0, 70), ctx)?
                    .is_empty()
            );
            assert!(!mobile.down);
            Ok(())
        })
    }

    #[test]
    fn held_line_releases_to_preview_then_moves_in_whole_tiles_before_confirm() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            ctx.frame.state.rules.editor = true;
            ctx.handler
                .select_block(Some(ctx.world.block_ref(Blocks::CONVEYOR)));
            mobile.update(0, 1.0, ctx)?;
            mobile.touch(event(TouchPhase::Down, 384.0, 1), ctx)?;
            mobile.update(301_000_000, 1.0, ctx)?;
            assert!(mobile.line_mode);
            mobile.touch(event(TouchPhase::Drag, 432.0, 320), ctx)?;
            mobile.update(330_000_000, 1.0, ctx)?;
            assert_eq!(ctx.handler.line_plans.len(), 4);
            assert!(ctx.handler.select_plans.is_empty());
            let count = Rc::new(Cell::new(0));
            let fired = count.clone();
            ctx.frame.services.events.on(
                &EventListener::<SimulationEvents, LineConfirmEvent>::new(move |_, _, _| {
                    fired.set(fired.get() + 1);
                    Ok(())
                }),
            );
            mobile.touch(event(TouchPhase::Up, 432.0, 350), ctx)?;
            assert_eq!(count.get(), 1);
            assert_eq!(ctx.handler.select_plans.len(), 4);
            assert!(!mobile.line_mode);
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert!(player.unit(ctx.world, ctx.units).unwrap().plans.is_empty());
            mobile.touch(event(TouchPhase::Down, 384.0, 500), ctx)?;
            assert!(mobile.selecting);
            mobile.touch(event(TouchPhase::Drag, 408.0, 550), ctx)?;
            assert_eq!(mobile.shift_delta_x, 4.0);
            mobile.touch(event(TouchPhase::Drag, 416.0, 600), ctx)?;
            mobile.touch(event(TouchPhase::Up, 416.0, 620), ctx)?;
            assert_eq!(mobile.shift_delta_x, 0.0);
            assert_eq!(ctx.camera.view.x, 80.0);
            let mut preview = Vec::new();
            mobile.get_synced_plans(ctx.handler, &mut preview);
            assert_eq!(preview.len(), 4);
            mobile.action(MobileAction::Confirm, ctx)?;
            assert!(ctx.handler.select_plans.is_empty());
            let player = ctx.frame.players.resolve_handle(ctx.player);
            let unit = player.unit(ctx.world, ctx.units).unwrap();
            assert_eq!(unit.plans.len(), 4);
            for (i, queued) in unit.plans.iter().enumerate() {
                assert_eq!(queued.borrow().x, 16 + i as i32);
                assert!(!queued.ptr_eq(&preview[i]));
                assert!(mobile.removals[i].ptr_eq(&preview[i]));
            }
            Ok(())
        })
    }

    #[test]
    fn item_drag_uses_the_mobile_player_radius_on_both_ends() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            let player = ctx.frame.players.resolve_handle(ctx.player);
            let unit = player.unit_mut(ctx.world, ctx.units).unwrap();
            unit.stack.item = Items::COPPER;
            unit.stack.amount = 3;
            // At 2x zoom, 32 px right is 16 world units: mobile, not desktop.
            assert!(
                !ctx.handler
                    .can_tap_player(96.0, 80.0, player, ctx.world, ctx.units)
            );
            mobile.touch(event(TouchPhase::Down, 352.0, 1), ctx)?;
            assert!(ctx.handler.dropping_item);
            assert!(
                mobile
                    .touch(event(TouchPhase::Up, 352.0, 60), ctx)?
                    .is_empty()
            );
            assert!(!ctx.handler.dropping_item);
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert_eq!(player.unit(ctx.world, ctx.units).unwrap().stack.amount, 3);
            mobile.touch(event(TouchPhase::Down, 352.0, 700), ctx)?;
            mobile.touch(event(TouchPhase::Drag, 416.0, 740), ctx)?;
            mobile.touch(event(TouchPhase::Up, 416.0, 780), ctx)?;
            assert_eq!(ctx.camera.view.x, 80.0);
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert_eq!(player.unit(ctx.world, ctx.units).unwrap().stack.amount, 0);
            Ok(())
        })
    }

    #[test]
    fn double_tap_mines_before_inventory_and_stop_mine_consumes_the_next_tap() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            ctx.frame
                .services
                .settings
                .put("doubletapmine", SettingValue::Bool(true));
            let ore = ctx.world.block_ref(Blocks::ORE_COPPER);
            ctx.world.tile_mut(14, 10).unwrap().overlay = ore;
            let target = ctx.world.raw_tile(14, 10).pos();
            assert!(matches!(
                tap(&mut mobile, ctx, 384.0, 1)?.as_slice(),
                [DesktopInputEvent::HideInventory]
            ));
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert_eq!(player.unit(ctx.world, ctx.units).unwrap().mine_tile, None);
            assert!(tap(&mut mobile, ctx, 384.0, 120)?.is_empty());
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert_eq!(
                player.unit(ctx.world, ctx.units).unwrap().mine_tile,
                Some(target)
            );
            assert!(tap(&mut mobile, ctx, 384.0, 800)?.is_empty());
            let player = ctx.frame.players.resolve_handle(ctx.player);
            assert_eq!(player.unit(ctx.world, ctx.units).unwrap().mine_tile, None);
            Ok(())
        })
    }

    #[test]
    fn mobile_command_tap_selects_one_even_on_second_tap_and_drag_selects_both() -> io::Result<()> {
        with_mobile_context(|ctx| {
            let mut mobile = MobileInput::default();
            let first = spawn(ctx, UnitTypes::DAGGER, 112.0)?;
            let second = spawn(ctx, UnitTypes::DAGGER, 144.0)?;
            ctx.units
                .update_team_index(ctx.world.get_quad_bounds(), &[SHARDED]);
            mobile.action(MobileAction::Command, ctx)?;
            tap(&mut mobile, ctx, 365.0, 1)?;
            assert!(ctx.handler.command_units.borrow().is_empty());
            tap(&mut mobile, ctx, 384.0, 120)?;
            assert_eq!(
                ctx.handler.command_units.borrow().as_slice(),
                &[first.clone()]
            );
            mobile.touch(event(TouchPhase::Down, 360.0, 800), ctx)?;
            mobile.update(1_100_000_000, 1.0, ctx)?;
            assert!(ctx.handler.command_rect);
            mobile.touch(event(TouchPhase::Drag, 470.0, 1150), ctx)?;
            mobile.touch(event(TouchPhase::Up, 470.0, 1200), ctx)?;
            assert!(!ctx.handler.command_rect);
            assert_eq!(ctx.camera.view.x, 80.0);
            let selected = ctx.handler.command_units.borrow();
            assert_eq!(selected.len(), 2);
            assert!(selected.contains(&first) && selected.contains(&second));
            Ok(())
        })
    }

    #[test]
    fn self_destruct_notifies_once_before_remove_and_stops_manual_fire() -> io::Result<()> {
        with_mobile_context(|ctx| {
            InputHandler::register_unit_destroyed(&ctx.frame.services.events);
            let mut mobile = MobileInput::default();
            let crawler = spawn(ctx, UnitTypes::CRAWLER, 80.0)?;
            ctx.frame
                .set_player_unit(ctx.world, ctx.units, ctx.player, Some(crawler.clone()))?;
            let unit = ctx.units.group_unit_mut(&crawler);
            unit.mounts[0].borrow_mut().total_shots = 1;
            unit.spawned_by_core = true;
            mobile.touch(event(TouchPhase::Down, 360.0, 1), ctx)?;
            mobile.update(301_000_000, 1.0, ctx)?;
            assert!(mobile.manual_shooting);
            ctx.frame.players.resolve_handle_mut(ctx.player).shooting = true;
            let count = Rc::new(Cell::new(0));
            let fired = count.clone();
            let watched = crawler.clone();
            ctx.frame.services.events.on(
                &EventListener::<SimulationEvents, UnitDestroyEvent>::new(
                    move |_, context, event| {
                        assert_eq!(event.unit, watched);
                        let unit = context.unit(&event.unit);
                        assert!(unit.added && unit.local && unit.is_player());
                        assert!(!context.players.player(context.local_player_id.unwrap()).shooting);
                        fired.set(fired.get() + 1);
                        Ok(())
                    },
                ),
            );
            ctx.units
                .unit_destroy(ctx.world, ctx.combat, ctx.frame, crawler.id(), None)?;
            ctx.units
                .unit_destroy(ctx.world, ctx.combat, ctx.frame, crawler.id(), None)?;
            assert_eq!(count.get(), 1);
            assert!(!ctx.units.resolve_ref(ctx.world, &crawler, None).added);
            mobile.poll_destroyed(ctx);
            assert!(!mobile.manual_shooting);
            Ok(())
        })
    }
}
