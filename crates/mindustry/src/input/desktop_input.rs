// Source: core/src/mindustry/input/DesktopInput.java
use super::{
    Binding, BindingValue, InputState, KeyBindings, PlaceMode, input_handler::InputHandler,
};
use crate::{
    EntityId, TilePosition,
    arc::math::{Angles, Vec2},
    core::World,
    entities::{UnitWorld, comp::Player},
    game::Teams,
    world::build::BuildEnvironment,
};

#[derive(Clone, Copy, Debug)]
pub enum DesktopInputEvent {
    ConfigureBuilding(EntityId),
    HideConfiguration,
    ShowInventory(EntityId),
    HideInventory,
    LineConfirmed,
    BuildingPaused(bool),
}
pub struct DesktopInput {
    pub handler: InputHandler,
    pub mode: PlaceMode,
    pub cursor_x: i32,
    pub cursor_y: i32,
    pub select_x: i32,
    pub select_y: i32,
    pub conveyor_pathfinding: bool,
    pub double_tap_mine: bool,
    pub detached_camera: bool,
    pub camera_target: Vec2,
    last_line_x: i32,
    last_line_y: i32,
    previous_selected: Option<TilePosition>,
    select_millis: i64,
}
impl Default for DesktopInput {
    fn default() -> Self {
        Self {
            handler: InputHandler::default(),
            mode: PlaceMode::None,
            cursor_x: 0,
            cursor_y: 0,
            select_x: -1,
            select_y: -1,
            conveyor_pathfinding: true,
            double_tap_mine: false,
            detached_camera: false,
            camera_target: Vec2::new(0.0, 0.0),
            last_line_x: -1,
            last_line_y: -1,
            previous_selected: None,
            select_millis: 0,
        }
    }
}
impl DesktopInput {
    fn release(input: &InputState, bindings: &KeyBindings, binding: Binding) -> bool {
        match bindings.get(binding) {
            BindingValue::Key(key) => input.released(key),
            BindingValue::Axis(a, b) => input.released(a) || input.released(b),
        }
    }
    fn axis_tap(input: &InputState, bindings: &KeyBindings, binding: Binding) -> f32 {
        match bindings.get(binding) {
            BindingValue::Key(super::Key::Scroll) => input.scroll,
            BindingValue::Key(key) => input.tapped(key) as u8 as f32,
            BindingValue::Axis(a, b) => {
                input.tapped(b) as i32 as f32 - input.tapped(a) as i32 as f32
            }
        }
    }
    pub fn update(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        cursor_world: Vec2,
        mouse_captured: bool,
        keyboard_captured: bool,
        delta: f32,
        player: &mut Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) -> Vec<DesktopInputEvent> {
        let mut events = Vec::new();
        (self.cursor_x, self.cursor_y) = self.handler.tile_position(
            world,
            cursor_world.x,
            cursor_world.y,
            self.mode == PlaceMode::Breaking,
        );
        self.handler.item_deposit_cooldown -= delta / 60.0;
        if !player.is_builder(units) {
            self.handler.line_plans.clear();
            self.mode = PlaceMode::None;
        }
        if !keyboard_captured && input.tap(bindings, Binding::PauseBuilding) {
            self.handler.is_building = !self.handler.is_building;
            self.handler.build_was_auto_paused = false;
            if self.handler.is_building {
                player.shooting = false;
            }
            events.push(DesktopInputEvent::BuildingPaused(!self.handler.is_building));
        }
        let mut deselected = false;
        if !keyboard_captured {
            let rotation = Self::axis_tap(input, bindings, Binding::Rotate) as i32;
            if self.handler.is_placing() {
                self.handler.rotation = (self.handler.rotation + rotation).rem_euclid(4);
            }
            if input.tap(bindings, Binding::Deselect) && self.handler.is_placing() {
                self.handler.select_block(None);
                self.mode = PlaceMode::None;
                deselected = true;
            }
            if input.tap(bindings, Binding::Deselect)
                && !deselected
                && !self.handler.command_mode
                && !player.dead(units)
            {
                let unit = units.unit_mut(player.unit.unwrap()).unwrap();
                if unit.plans.is_empty() {
                    unit.mine_tile = None;
                }
            }
            if input.tap(bindings, Binding::ClearBuilding) && !player.dead(units) {
                units
                    .unit_mut(player.unit.unwrap())
                    .unwrap()
                    .clear_building();
            }
        }
        if !mouse_captured && !keyboard_captured && input.tap(bindings, Binding::Select) {
            let selected = world
                .tile_world(cursor_world.x, cursor_world.y)
                .map(|tile| tile.pos());
            let now_millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            if input.down(bindings, Binding::BreakBlock) {
                self.mode = PlaceMode::None;
            } else if self.handler.is_placing() && player.is_builder(units) {
                self.select_x = self.cursor_x;
                self.select_y = self.cursor_y;
                self.mode = PlaceMode::Placing;
                self.update_line(world, input, bindings);
            } else if !self.handler.command_mode
                && !self
                    .handler
                    .try_tap_player(cursor_world.x, cursor_world.y, player, units)
            {
                if let Some(building) = world.build_world(cursor_world.x, cursor_world.y) {
                    let block = world.block(building.block);
                    let interactable = Teams::can_interact(player.team, building.team);
                    if world.block(building.block).configurable && interactable {
                        events.push(DesktopInputEvent::ConfigureBuilding(building.id));
                        if block.allow_config_inventory
                            && building
                                .items
                                .as_ref()
                                .is_some_and(|items| items.total() > 0)
                        {
                            events.push(DesktopInputEvent::ShowInventory(building.id));
                        } else {
                            events.push(DesktopInputEvent::HideInventory);
                        }
                    } else {
                        events.push(DesktopInputEvent::HideConfiguration);
                        if interactable
                            && block.synthetic()
                            && block.has_items
                            && building
                                .items
                                .as_ref()
                                .is_some_and(|items| items.total() > 0)
                        {
                            events.push(DesktopInputEvent::ShowInventory(building.id));
                        } else {
                            events.push(DesktopInputEvent::HideInventory);
                            if !block.consumes_tap || !interactable {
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
                    }
                } else {
                    events.push(DesktopInputEvent::HideConfiguration);
                    events.push(DesktopInputEvent::HideInventory);
                    self.shoot_or_mine(selected, now_millis, player, world, units, environment);
                }
            }
            self.select_millis = now_millis;
            self.previous_selected = selected;
        }
        if !mouse_captured
            && !keyboard_captured
            && !deselected
            && input.tap(bindings, Binding::BreakBlock)
            && player.is_builder(units)
            && !self.handler.command_mode
            && !self.handler.is_placing()
        {
            self.mode = PlaceMode::Breaking;
            (self.select_x, self.select_y) = (
                World::to_tile(cursor_world.x),
                World::to_tile(cursor_world.y),
            );
        }
        if self.mode == PlaceMode::Placing
            && self.handler.is_placing()
            && (self.cursor_x != self.last_line_x
                || self.cursor_y != self.last_line_y
                || input.tap(bindings, Binding::DiagonalPlacement)
                || Self::release(input, bindings, Binding::DiagonalPlacement))
        {
            self.update_line(world, input, bindings);
        }
        if Self::release(input, bindings, Binding::Select)
            || Self::release(input, bindings, Binding::BreakBlock)
        {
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
                    self.handler.remove_selection(
                        self.select_x,
                        self.select_y,
                        self.cursor_x,
                        self.cursor_y,
                        player,
                        world,
                        units,
                        environment,
                    );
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
            self.handler.try_drop_items(
                building,
                cursor_world.x,
                cursor_world.y,
                player,
                world,
                units,
                &environment.state.rules,
                environment.state.is_paused(),
            );
        }
        if self.handler.block.is_none() {
            self.handler.line_plans.clear();
        }
        if let Some(id) = player.unit {
            if let Some(unit) = units.units.get(&id) {
                let definition = units.unit_type_ref(unit.type_id);
                let unit = units.units.get_mut(&id).unwrap();
                unit.update_building = self.handler.is_building;
                player.selected_block = self.handler.block;
                player.selected_rotation = self.handler.rotation;
                if !keyboard_captured {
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
                        && !definition.weapons.is_empty()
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
                }
            }
        }
        events
    }
    fn shoot_or_mine(
        &mut self,
        selected: Option<TilePosition>,
        now_millis: i64,
        player: &mut Player,
        world: &World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) {
        if selected.is_none() {
            player.shooting = true;
            return;
        }
        let building = player
            .unit
            .and_then(|id| units.unit(id))
            .is_some_and(|unit| {
                unit.actively_building(
                    units.unit_type(unit.type_id),
                    world,
                    &environment.state.rules,
                    environment.state.is_editor(),
                )
            });
        if !building
            && !self.handler.dropping_item
            && !(self.handler.try_stop_mine_at(selected, player, units)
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
            player.shooting = true;
        }
    }
    fn update_line(&mut self, world: &World, input: &InputState, bindings: &KeyBindings) {
        self.handler.update_line(
            world,
            self.select_x,
            self.select_y,
            self.cursor_x,
            self.cursor_y,
            input.down(bindings, Binding::DiagonalPlacement),
            input.down(bindings, Binding::SchematicSelect),
            self.conveyor_pathfinding,
        );
        self.last_line_x = self.cursor_x;
        self.last_line_y = self.cursor_y;
    }
}
