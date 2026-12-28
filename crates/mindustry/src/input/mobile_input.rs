// Source: core/src/mindustry/input/MobileInput.java
// Source: core/src/mindustry/input/InputHandler.java
//! The host owns one InputHandler and the live simulation. Scene consumes a
//! pointer's down (and retains its focus) before unhandled events reach touch().
//! Call update() every frame, including stationary presses. Times are monotonic
//! nanoseconds, delta is in simulation ticks, screen pixels are bottom-left.

pub mod action;
mod camera;
mod draw;
mod events;
mod gesture;
mod host;
mod movement;
mod plans;
#[cfg(test)]
mod tests;

pub use self::action::MobileAction;
use super::{DesktopInputEvent, InputHandler, InputState, KeyBindings, PlaceMode};
use crate::{
    ContentId,
    arc::{
        events::EventListener,
        math::{Mathf, Vec2},
        util::Interval,
    },
    core::{
        World,
        runtime_context::UnitFrameContext,
        simulation_events::{SimulationEventBus, SimulationEvents},
    },
    ctype::{ContentRef, ContentValue},
    entities::{
        CombatWorld, UnitRef, UnitWorld, comp::Player, entity_pool::EntityHandle,
        units::BuildPlanRef,
    },
    game::{GameState, Schematic, event_type::UnitDestroyEvent},
    ui::fragments::block_config_fragment::BlockConfigFragment,
    world::{BuildingRef, TILE_SIZE, build::BuildEnvironment, meta::VisibilityContext},
};
pub use camera::MobileCamera;
pub use gesture::{Gesture, GestureDetector, TouchEvent, TouchPhase};
pub use host::*;
pub use movement::{MobileTarget, PayloadTarget};
use std::{cell::Cell, io, rc::Rc};

#[derive(Clone, Copy, Debug, Default)]
pub struct MobileScene {
    pub has_mouse: bool,
    pub has_field: bool,
    pub has_keyboard: bool,
    pub has_dialog: bool,
    pub has_scroll: bool,
    pub chat_shown: bool,
    pub renderer_is_cutscene: bool,
}

pub struct MobileContext<'a, 'frame, 'services> {
    pub handler: &'a mut InputHandler,
    pub player: &'a EntityHandle,
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mut CombatWorld,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub input: &'a InputState,
    pub bindings: &'a KeyBindings,
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub sun_id: ContentId,
    pub config: &'a mut BlockConfigFragment,
    pub unlock_events: &'a mut Vec<ContentValue>,
    pub scene: MobileScene,
    pub camera: &'a mut MobileCamera,
}

impl MobileContext<'_, '_, '_> {
    pub fn environment(&self) -> BuildEnvironment<'_> {
        BuildEnvironment {
            state: &*self.frame.state,
            fog: &*self.frame.fog,
            visibility: self.visibility,
            advanced_launch_pad_unlocked: self.advanced_launch_pad_unlocked,
            sun_id: self.sun_id,
        }
    }

    /// Split only for the duration of a placement query. RPCs and events can
    /// mutate Rules, so no BuildEnvironment survives their dispatch.
    pub fn with_build<R>(
        &mut self,
        f: impl FnOnce(
            &mut InputHandler,
            &Player,
            &mut World,
            &mut UnitWorld,
            &BuildEnvironment<'_>,
        ) -> R,
    ) -> R {
        f(
            self.handler,
            self.frame.players.resolve_handle(self.player),
            self.world,
            self.units,
            &BuildEnvironment {
                state: self.frame.state,
                fog: self.frame.fog,
                visibility: self.visibility,
                advanced_launch_pad_unlocked: self.advanced_launch_pad_unlocked,
                sun_id: self.sun_id,
            },
        )
    }

    fn locked(&self) -> bool {
        self.handler.locked(self.scene.renderer_is_cutscene)
    }

    fn dead(&self) -> bool {
        self.frame
            .players
            .resolve_handle(self.player)
            .dead(self.world, self.units)
    }
}

pub struct MobileInput {
    pub detector: GestureDetector,
    pub cursor_world: Vec2,
    pub movement: Vec2,
    pub target_pos: Vec2,
    pub last_zoom: f32,
    pub line_start_x: i32,
    pub line_start_y: i32,
    pub last_line_x: i32,
    pub last_line_y: i32,
    pub line_scale: f32,
    pub crosshair_scale: f32,
    pub last_target: Option<MobileTarget>,
    pub shift_delta_x: f32,
    pub shift_delta_y: f32,
    pub removals: Vec<BuildPlanRef>,
    pub selecting: bool,
    pub line_mode: bool,
    pub schematic_mode: bool,
    pub rebuild_mode: bool,
    pub queue_command_mode: bool,
    pub mode: PlaceMode,
    pub last_block: Option<ContentRef>,
    pub last_placed: Option<BuildPlanRef>,
    pub last_schematic: Option<Schematic>,
    pub down: bool,
    pub manual_shooting: bool,
    pub target: Option<MobileTarget>,
    pub payload_target: Option<PayloadTarget>,
    pub unit_tapped: Option<UnitRef>,
    pub building_tapped: Option<BuildingRef>,
    movement_scratch: Vec2,
    control_interval: Interval,
    destroy_watch: Option<DestroyWatch>,
}

impl Default for MobileInput {
    fn default() -> Self {
        Self {
            detector: GestureDetector::default(),
            cursor_world: Vec2::ZERO,
            movement: Vec2::ZERO,
            target_pos: Vec2::ZERO,
            last_zoom: -1.0,
            line_start_x: 0,
            line_start_y: 0,
            last_line_x: 0,
            last_line_y: 0,
            line_scale: 0.0,
            crosshair_scale: 0.0,
            last_target: None,
            shift_delta_x: 0.0,
            shift_delta_y: 0.0,
            removals: Vec::new(),
            selecting: false,
            line_mode: false,
            schematic_mode: false,
            rebuild_mode: false,
            queue_command_mode: false,
            mode: PlaceMode::None,
            last_block: None,
            last_placed: None,
            last_schematic: None,
            down: false,
            manual_shooting: false,
            target: None,
            payload_target: None,
            unit_tapped: None,
            building_tapped: None,
            movement_scratch: Vec2::ZERO,
            control_interval: Interval::default(),
            destroy_watch: None,
        }
    }
}

// The simulation owns the event bus; the listener can run while the host
// holds &mut MobileInput during an RPC. Consume the signal at the next input
// boundary, even if the player has already respawned on another unit.
struct DestroyWatch {
    events: SimulationEventBus,
    listener: EventListener<SimulationEvents, UnitDestroyEvent>,
    fired: Rc<Cell<bool>>,
}

impl DestroyWatch {
    fn install(events: &SimulationEventBus) -> Self {
        let fired = Rc::new(Cell::new(false));
        let signal = fired.clone();
        let listener =
            EventListener::<SimulationEvents, UnitDestroyEvent>::new(move |_, ctx, event| {
                let unit = ctx.unit(&event.unit);
                if unit.is_player()
                    && unit.local
                    && ctx.combat.as_ref().is_some_and(|scope| {
                        ctx.units
                            .unit_type(unit.type_id)
                            .weapons
                            .iter()
                            .any(|weapon| {
                                scope.combat.bullet_types[weapon.bullet as usize].kill_shooter
                            })
                    })
                {
                    signal.set(true);
                }
                Ok(())
            });
        events.on(&listener);
        Self {
            events: events.clone(),
            listener,
            fired,
        }
    }
}

impl Drop for DestroyWatch {
    fn drop(&mut self) {
        self.events.remove(&self.listener);
    }
}

impl MobileInput {
    fn poll_destroyed(&mut self, ctx: &MobileContext<'_, '_, '_>) {
        let watch = self
            .destroy_watch
            .get_or_insert_with(|| DestroyWatch::install(&ctx.frame.services.events));
        if watch.fired.replace(false) {
            self.manual_shooting = false;
        }
    }

    pub fn is_placing(&self, handler: &InputHandler) -> bool {
        self.mode == PlaceMode::Placing && handler.is_placing()
    }

    pub fn is_breaking(&self) -> bool {
        self.mode == PlaceMode::Breaking
    }

    pub fn is_rebuild_selecting(&self) -> bool {
        self.rebuild_mode
    }

    pub fn is_line_placing(&self) -> bool {
        self.mode == PlaceMode::Placing && self.line_mode && self.drag_distance() >= 3.0 * TILE_SIZE
    }

    pub fn is_area_breaking(&self) -> bool {
        self.mode == PlaceMode::Breaking
            && self.line_mode
            && self.drag_distance() >= 2.0 * TILE_SIZE
    }

    fn drag_distance(&self) -> f32 {
        self.cursor_world.dst_xy(
            self.line_start_x as f32 * TILE_SIZE,
            self.line_start_y as f32 * TILE_SIZE,
        )
    }

    pub fn reset(&mut self, handler: &mut InputHandler, player: &mut Player) {
        handler.reset(player);
        self.cancel(handler);
    }

    pub fn cancel(&mut self, handler: &mut InputHandler) {
        self.detector.reset();
        self.down = false;
        self.manual_shooting = false;
        self.selecting = false;
        self.line_mode = false;
        self.last_zoom = -1.0;
        self.pan_stop();
        handler.dropping_item = false;
        handler.command_rect = false;
        handler.line_plans.clear();
        if matches!(
            self.mode,
            PlaceMode::SchematicSelect | PlaceMode::RebuildSelect
        ) {
            self.mode = PlaceMode::None;
        }
    }

    pub fn update_state(&mut self, handler: &mut InputHandler, state: &GameState) {
        handler.update_state(state);
        if state.is_menu() {
            self.cancel(handler);
            handler.select_plans.clear();
            self.removals.clear();
            self.mode = PlaceMode::None;
            self.payload_target = None;
            self.unit_tapped = None;
            self.building_tapped = None;
        }
    }

    /// InputHandler.update runs before the mobile-specific mode, zoom and
    /// movement phases. Native hosts pass the same handler to UI and network.
    fn update_handler(
        &mut self,
        ctx: &mut MobileContext<'_, '_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        let player = ctx.frame.players.resolve_handle_mut(ctx.player);
        let handler = &mut *ctx.handler;
        if let Some(reference) = &handler.spectating {
            let unit = ctx.units.resolve_ref(ctx.world, reference, None);
            if !unit.is_valid() || unit.team != player.team {
                handler.spectating = None;
            }
        }
        if handler.logic_cutscene && !ctx.scene.renderer_is_cutscene {
            let mut pos = ctx.camera.position();
            pos.lerp_delta(handler.logic_cam_pan, handler.logic_cam_speed, delta);
            ctx.camera.view.x = pos.x;
            ctx.camera.view.y = pos.y;
        } else {
            handler.logic_cutscene_zoom = -1.0;
        }
        handler.item_deposit_cooldown -= delta / 60.0;
        handler.validate_command_buildings(
            player.team,
            ctx.world,
            ctx.units,
            &ctx.frame.state.rules,
        );
        if !handler.command_mode {
            handler.command_rect = false;
        }
        handler.sync_plans(player, ctx.world, ctx.units);
        player.typing = ctx.scene.chat_shown;
        let dead = player.dead(ctx.world, ctx.units);
        if dead {
            handler.dropping_item = false;
        }
        if player.is_builder(ctx.world, ctx.units) {
            player
                .unit_mut(ctx.world, ctx.units)
                .unwrap()
                .update_building = handler.is_building;
        }
        if handler.locked(ctx.scene.renderer_is_cutscene) {
            handler.block = None;
        }
        player.selected_block = handler.block.clone();
        player.selected_rotation = handler.rotation;
        handler.was_shooting = player.shooting;
        handler.update_controlled_type(player, ctx.world, ctx.units, delta);
        if dead
            && let Some(unit_type) = handler.controlled_type
            && ctx.units.unit_type(unit_type).player_controllable
        {
            let mut closest = None;
            let mut best = f32::INFINITY;
            for i in 0..ctx.units.unit_group.size() {
                let reference = ctx.units.unit_group.index(i);
                let unit = ctx.units.resolve_ref(ctx.world, &reference, None);
                if unit.team == player.team
                    && unit.type_id == unit_type
                    && !unit.dead
                    && !unit.is_player()
                    && super::remote_control::player_controllable(ctx.world, ctx.units, &reference)
                {
                    let distance = (unit.x - player.x).powi(2) + (unit.y - player.y).powi(2);
                    if distance < best {
                        best = distance;
                        closest = Some(reference);
                    }
                }
            }
            if let Some(unit) = closest
                && (!ctx.frame.services.net.client()
                    || self.control_interval.get_first(70.0, ctx.world.time))
            {
                handler.recent_respawn_timer = 1.0;
                super::remote_control::call_unit_control(
                    ctx.frame,
                    ctx.world,
                    ctx.units,
                    ctx.combat,
                    Some(ctx.player.id()),
                    Some(&unit),
                )?;
            }
        }
        Ok(())
    }

    pub fn update(
        &mut self,
        now_ns: u64,
        delta: f32,
        ctx: &mut MobileContext<'_, '_, '_>,
    ) -> io::Result<Vec<DesktopInputEvent>> {
        let mut events = Vec::new();
        self.update_state(ctx.handler, ctx.frame.state);
        if ctx.frame.state.is_menu() {
            ctx.config.force_hide();
            return Ok(events);
        }
        self.poll_destroyed(ctx);
        if let Some(gesture) = self.detector.advance(now_ns) {
            self.gesture(gesture, ctx, &mut events)?;
        }
        self.update_handler(ctx, delta)?;
        let locked = ctx.locked();
        if ctx.handler.command_mode {
            self.mode = PlaceMode::None;
            self.schematic_mode = false;
        } else {
            self.queue_command_mode = false;
        }
        if ctx.handler.block.is_some() {
            self.rebuild_mode = false;
        }
        let dead = ctx.dead();
        if dead {
            self.mode = PlaceMode::None;
            self.manual_shooting = false;
            self.payload_target = None;
        }
        if locked
            || ctx.handler.block.is_some()
            || ctx.scene.has_field
            || self.has_schematic(ctx.handler)
        {
            ctx.handler.command_mode = false;
        }
        let team = ctx.frame.players.resolve_handle(ctx.player).team;
        ctx.handler
            .validate_command_units(team, ctx.world, ctx.units);
        if !ctx.handler.command_mode {
            ctx.handler.command_buildings.clear();
            ctx.handler.command_units.borrow_mut().clear();
        }
        self.update_camera(ctx, locked, delta);
        let pointer =
            if self.detector.touched(0) && !ctx.frame.services.settings.get_bool("keyboard") {
                self.detector.position(0)
            } else {
                ctx.input.pointer
            };
        self.cursor_world = ctx.camera.world_point(pointer);
        if !dead && !ctx.frame.state.is_paused() && !locked {
            self.update_movement(ctx, self.cursor_world, delta)?;
        }
        self.update_modes(ctx, pointer, delta);
        self.removals
            .retain(|plan| plan.borrow().anim_scale > 0.0001);
        let player = ctx.frame.players.resolve_handle_mut(ctx.player);
        if player.shooting && !player.dead(ctx.world, ctx.units) {
            let unit = player.unit(ctx.world, ctx.units).unwrap();
            let def = ctx.units.unit_type(unit.type_id);
            let rules = &ctx.frame.state.rules;
            let editor = ctx.frame.state.is_editor();
            if unit.actively_building(def, ctx.world, rules, editor)
                || unit.mining(def, ctx.world, rules, editor)
            {
                player.shooting = false;
            }
        }
        Ok(events)
    }

    fn update_modes(&mut self, ctx: &mut MobileContext<'_, '_, '_>, pointer: [f32; 2], delta: f32) {
        let block = &ctx.handler.block;
        if self.mode == PlaceMode::None || (self.mode == PlaceMode::Placing && block.is_none()) {
            self.line_mode = false;
        }
        if block.is_some() && self.mode == PlaceMode::None {
            self.mode = PlaceMode::Placing;
        }
        if block.is_none() && self.mode == PlaceMode::Placing {
            self.mode = PlaceMode::None;
        }
        if block.is_some() {
            self.schematic_mode = false;
        }
        if (!self.schematic_mode
            && matches!(
                self.mode,
                PlaceMode::SchematicSelect | PlaceMode::RebuildSelect
            ))
            || (!self.rebuild_mode && self.mode == PlaceMode::RebuildSelect)
        {
            self.mode = PlaceMode::None;
        }
        if matches!(
            self.mode,
            PlaceMode::SchematicSelect | PlaceMode::RebuildSelect
        ) {
            self.last_line_x = World::to_tile(self.cursor_world.x);
            self.last_line_y = World::to_tile(self.cursor_world.y);
            ctx.camera.auto_pan(pointer);
            self.cursor_world = ctx.camera.world_point(pointer);
        }
        if self.last_block != *block && self.mode == PlaceMode::Breaking && block.is_some() {
            self.mode = PlaceMode::Placing;
            self.last_block = block.clone();
        }
        if self.line_mode {
            self.line_scale = Mathf::lerp_delta(self.line_scale, 1.0, 0.1, delta);
            if self.detector.touched(0) {
                ctx.camera.auto_pan(pointer);
                self.cursor_world = ctx.camera.world_point(pointer);
            }
            let (x, y) = self.tile_position(ctx, self.cursor_world);
            if (self.last_line_x, self.last_line_y) != (x, y) && self.is_placing(ctx.handler) {
                self.update_line(ctx, x, y);
            }
        } else {
            ctx.handler.line_plans.clear();
            self.line_scale = 0.0;
        }
    }
}
