// Source: core/src/mindustry/input/MobileInput.java
use super::{InputHandler, PlaceMode};
use crate::{
    arc::math::{Vec2, geom::Rect},
    core::World,
    ctype::ContentRef,
    entities::{UnitWorld, comp::Player, unit_ref::UnitRef, units::BuildPlanRef},
    game::{SchematicHandle, Schematics},
    world::{Block, BuildingRef, TILE_SIZE, build::BuildEnvironment},
};

mod gestures;
mod movement;
mod render;
mod ui;
mod update;
pub use movement::{MobilePayloadTarget, MobileTarget};
pub use gestures::MobileGestureEvent;
pub use update::MobileUpdateView;
pub use ui::{MobileUiView, MobileUiAction};

pub struct MobileInput {
    pub handler: InputHandler,
    pub(crate) control_interval: crate::arc::util::Interval,
    pub(crate) ui_pressed: Option<MobileUiAction>,
    pub vector: Vec2,
    pub movement: Vec2,
    pub target_pos: Vec2,
    pub last_zoom: f32,
    pub edge_pan: f32,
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
    pub down: bool,
    pub manual_shooting: bool,
    pub target: Option<MobileTarget>,
    pub payload_target: Option<MobilePayloadTarget>,
    pub unit_tapped: Option<UnitRef>,
    pub building_tapped: Option<BuildingRef>,
    pub last_schematic: Option<SchematicHandle>,
}
impl Default for MobileInput {
    fn default() -> Self {
        Self::new(1.0)
    }
}
impl MobileInput {
    /// Consumer of the original UnitDestroyEvent; registered by the native mobile client.
    pub fn unit_destroyed(
        &mut self,
        reference: &UnitRef,
        world: &World,
        units: &UnitWorld,
        players: &crate::entities::PlayerWorld,
        combat: &crate::entities::CombatWorld,
    ) {
        let unit = units.resolve_ref(world, reference, None);
        if let crate::entities::units::unit_controller::UnitControllerKind::Player(player) =
            &unit.controller
        {
            if players.resolve_handle(player).local
                && units
                    .resolve_unit_type(unit.type_ref())
                    .weapons
                    .iter()
                    .any(|weapon| combat.bullet_types[weapon.borrow().bullet as usize].kill_shooter)
            {
                self.manual_shooting = false;
            }
        }
    }
    /// Release UI press ownership without activating the pressed button.
    pub fn cancel_ui_touch(&mut self) {
        self.ui_pressed = None;
    }
    /// Cancel a native world contact without committing a line, area, or item drop.
    pub fn cancel_touch(&mut self) {
        self.down = false;
        self.manual_shooting = false;
        self.selecting = false;
        self.line_mode = false;
        self.handler.dropping_item = false;
        self.handler.command_rect = false;
        if matches!(self.mode, PlaceMode::SchematicSelect | PlaceMode::RebuildSelect) {
            self.mode = PlaceMode::None;
        }
        self.pan_stop();
    }
    pub const MAX_PAN_SPEED: f32 = 1.3;
    pub fn new(ui_scale: f32) -> Self {
        Self {
            handler: InputHandler::default(),
            control_interval: crate::arc::util::Interval::new(1),
            ui_pressed: None,
            vector: Vec2::new(0.0, 0.0),
            movement: Vec2::new(0.0, 0.0),
            target_pos: Vec2::new(0.0, 0.0),
            last_zoom: -1.0,
            edge_pan: 60.0 * ui_scale,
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
            down: false,
            manual_shooting: false,
            target: None,
            payload_target: None,
            unit_tapped: None,
            building_tapped: None,
            last_schematic: None,
        }
    }
    pub fn is_placing(&self) -> bool {
        self.handler.is_placing() && self.mode == PlaceMode::Placing
    }
    pub fn is_breaking(&self) -> bool {
        self.mode == PlaceMode::Breaking
    }
    pub fn is_rebuild_selecting(&self) -> bool {
        self.rebuild_mode
    }
    pub fn has_schematic(&self) -> bool {
        self.last_schematic.is_some() && !self.handler.select_plans.is_empty()
    }
    pub fn is_line_placing(&self, cursor_world: Vec2) -> bool {
        self.mode == PlaceMode::Placing
            && self.line_mode
            && (cursor_world.x - self.line_start_x as f32 * TILE_SIZE)
                .hypot(cursor_world.y - self.line_start_y as f32 * TILE_SIZE)
                >= 3.0 * TILE_SIZE
    }
    pub fn is_area_breaking(&self, cursor_world: Vec2) -> bool {
        self.mode == PlaceMode::Breaking
            && self.line_mode
            && (cursor_world.x - self.line_start_x as f32 * TILE_SIZE)
                .hypot(cursor_world.y - self.line_start_y as f32 * TILE_SIZE)
                >= 2.0 * TILE_SIZE
    }
    pub fn get_plan(&self, world: &World, x: i32, y: i32) -> Option<BuildPlanRef> {
        let tile_bounds = Rect::new(
            x as f32 * TILE_SIZE - TILE_SIZE / 2.0,
            y as f32 * TILE_SIZE - TILE_SIZE / 2.0,
            TILE_SIZE,
            TILE_SIZE,
        );
        self.handler
            .select_plans
            .iter()
            .find(|reference| {
                let plan = reference.borrow();
                let Some(tile) = plan.tile(world) else {
                    return false;
                };
                let block = if plan.breaking {
                    world.resolve_block(&tile.block)
                } else {
                    world.resolve_block(plan.block.as_ref().unwrap())
                };
                let size = block.size as f32 * TILE_SIZE;
                let bounds = Rect::new(
                    tile.x as f32 * TILE_SIZE + block.offset - size / 2.0,
                    tile.y as f32 * TILE_SIZE + block.offset - size / 2.0,
                    size,
                    size,
                );
                tile_bounds.overlaps(bounds)
            })
            .cloned()
    }
    pub fn has_plan(&self, world: &World, x: i32, y: i32) -> bool {
        self.get_plan(world, x, y).is_some()
    }
    pub fn remove_plan(&mut self, plan: &BuildPlanRef) {
        if let Some(index) = self
            .handler
            .select_plans
            .iter()
            .position(|other| other.ptr_eq(plan))
        {
            self.handler.select_plans.remove(index);
        }
        if !plan.borrow().breaking {
            self.removals.push(plan.clone());
        }
    }
    pub fn check_overlap_placement(
        &self,
        world: &World,
        units: &UnitWorld,
        player: &Player,
        x: i32,
        y: i32,
        block: &Block,
    ) -> bool {
        let size = block.size as f32 * TILE_SIZE;
        let bounds = Rect::new(
            x as f32 * TILE_SIZE + block.offset - size / 2.0,
            y as f32 * TILE_SIZE + block.offset - size / 2.0,
            size,
            size,
        );
        let overlaps = |reference: &BuildPlanRef| {
            let plan = reference.borrow();
            !plan.breaking && plan.tile(world).is_some() && bounds.overlaps(plan.bounds(world))
        };
        if self.handler.select_plans.iter().any(overlaps) {
            return true;
        }
        !player.dead(world, units)
            && player
                .unit(world, units)
                .unwrap()
                .plans
                .iter()
                .any(overlaps)
    }
    pub fn schematic_origin(&self, world: &World) -> (i32, i32) {
        let mut sum = Vec2::new(0.0, 0.0);
        for reference in &self.handler.select_plans {
            let plan = reference.borrow();
            sum.x += plan.draw_x(world);
            sum.y += plan.draw_y(world);
        }
        let scale = 1.0 / self.handler.select_plans.len() as f32;
        (World::to_tile(sum.x * scale), World::to_tile(sum.y * scale))
    }
    pub fn use_schematic(
        &mut self,
        schematic: SchematicHandle,
        camera: Vec2,
        world: &World,
        environment: &BuildEnvironment<'_>,
        network_client: bool,
        check_hidden: bool,
    ) {
        self.handler.select_plans = Schematics::to_plans(
            &schematic.borrow(),
            &world.blocks,
            environment,
            network_client,
            World::to_tile(camera.x),
            World::to_tile(camera.y),
            check_hidden,
        );
        self.last_schematic = Some(schematic);
    }
    pub fn auto_pan(
        &mut self,
        camera: &mut Vec2,
        screen_pos: Vec2,
        screen_size: Vec2,
        camera_size: Vec2,
    ) {
        let mut x = 0.0;
        let mut y = 0.0;
        if screen_pos.x <= self.edge_pan {
            x = -(self.edge_pan - screen_pos.x);
        }
        if screen_pos.x >= screen_size.x - self.edge_pan {
            x = screen_pos.x - screen_size.x + self.edge_pan;
        }
        if screen_pos.y <= self.edge_pan {
            y = -(self.edge_pan - screen_pos.y);
        }
        if screen_pos.y >= screen_size.y - self.edge_pan {
            y = screen_pos.y - screen_size.y + self.edge_pan;
        }
        let scale = camera_size.x / screen_size.x;
        self.vector = Vec2::new(x * scale, y * scale);
        let length = self.vector.x.hypot(self.vector.y);
        if length > Self::MAX_PAN_SPEED {
            self.vector.x *= Self::MAX_PAN_SPEED / length;
            self.vector.y *= Self::MAX_PAN_SPEED / length;
        }
        camera.x += self.vector.x;
        camera.y += self.vector.y;
    }
    pub fn pan(
        &mut self,
        delta: Vec2,
        camera: &mut Vec2,
        screen_width: f32,
        camera_size: Vec2,
        world_size: Vec2,
        scene_has_dialog: bool,
        keyboard: bool,
        locked: bool,
        second_touch: bool,
    ) -> bool {
        if scene_has_dialog || keyboard || locked || self.handler.command_rect {
            return false;
        }
        let scale = camera_size.x / screen_width;
        let dx = delta.x * scale;
        let dy = delta.y * scale;
        if (self.line_mode && !second_touch) || self.handler.dropping_item || self.schematic_mode {
            return false;
        }
        if !self.down || self.manual_shooting {
            return false;
        }
        if self.selecting {
            self.shift_delta_x += dx;
            self.shift_delta_y += dy;
            let sx = (self.shift_delta_x / TILE_SIZE) as i32;
            let sy = (self.shift_delta_y / TILE_SIZE) as i32;
            if sx != 0 || sy != 0 {
                for reference in &self.handler.select_plans {
                    let mut plan = reference.borrow_mut();
                    if !plan.breaking {
                        plan.x += sx;
                        plan.y += sy;
                    }
                }
                self.shift_delta_x %= TILE_SIZE;
                self.shift_delta_y %= TILE_SIZE;
            }
        } else {
            camera.x -= dx;
            camera.y -= dy;
            self.handler.spectating = None;
        }
        camera.x = camera
            .x
            .clamp(-camera_size.x / 4.0, world_size.x + camera_size.x / 4.0);
        camera.y = camera
            .y
            .clamp(-camera_size.y / 4.0, world_size.y + camera_size.y / 4.0);
        false
    }
    pub fn pan_stop(&mut self) -> bool {
        self.shift_delta_x = 0.0;
        self.shift_delta_y = 0.0;
        false
    }
    pub fn zoom(
        &mut self,
        initial_distance: f32,
        distance: f32,
        renderer_scale: f32,
        keyboard: bool,
    ) -> Option<f32> {
        if keyboard {
            return None;
        }
        if self.last_zoom < 0.0 {
            self.last_zoom = renderer_scale;
        }
        Some(distance / initial_distance * self.last_zoom)
    }
}
