// Source: core/src/mindustry/input/InputHandler.java
use super::placement::Placement;
use crate::{
    ContentId, EntityId, TilePosition,
    core::World,
    entities::{
        UnitWorld,
        comp::Player,
        units::{BuildPlan, BuildPlanRef},
    },
    world::{
        TILE_SIZE,
        build::{Build, BuildContext, BuildEnvironment},
    },
};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub enum InputEvent {
    Withdraw {
        building: EntityId,
        player: EntityId,
        item: ContentId,
        requested: i32,
    },
    Deposit {
        building: EntityId,
        player: EntityId,
        item: ContentId,
        amount: i32,
    },
    DropItem {
        unit: EntityId,
        item: ContentId,
        x: f32,
        y: f32,
        angle: f32,
    },
}

pub struct InputHandler {
    pub block: Option<ContentId>,
    pub rotation: i32,
    pub command_mode: bool,
    pub command_units: Vec<EntityId>,
    pub command_buildings: Vec<EntityId>,
    pub is_building: bool,
    pub build_was_auto_paused: bool,
    pub was_shooting: bool,
    pub dropping_item: bool,
    pub item_deposit_cooldown: f32,
    pub line_plans: Vec<BuildPlanRef>,
    pub select_plans: Vec<BuildPlanRef>,
    pub events: Vec<InputEvent>,
}
impl Default for InputHandler {
    fn default() -> Self {
        Self {
            block: None,
            rotation: 1,
            command_mode: false,
            command_units: Vec::new(),
            command_buildings: Vec::new(),
            is_building: true,
            build_was_auto_paused: false,
            was_shooting: false,
            dropping_item: false,
            item_deposit_cooldown: 0.0,
            line_plans: Vec::new(),
            select_plans: Vec::new(),
            events: Vec::new(),
        }
    }
}
impl InputHandler {
    pub const MAX_LENGTH: i32 = 100;
    pub const ITEM_TRANSFER_RANGE: f32 = 220.0;
    pub const PLAYER_SELECT_RANGE: f32 = 11.0;

    pub fn can_mine(
        &self,
        tile: Option<TilePosition>,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        mouse_captured: bool,
        double_tap_mine: bool,
    ) -> bool {
        if mouse_captured || player.dead(units) {
            return false;
        }
        let unit = units.unit(player.unit.unwrap()).unwrap();
        let definition = units.unit_type(unit.type_id);
        let tile = tile.and_then(|position| world.tile_at(position));
        if !unit.valid_mine(tile, true, definition, world) {
            return false;
        }
        let tile = tile.unwrap();
        let item = unit.get_mine_result(Some(tile), definition, world).unwrap();
        let overlay = world.block(tile.overlay);
        unit.accepts_item(item, definition)
            && !(!double_tap_mine
                && world.block(tile.floor).player_unmineable
                && overlay.item_drop.is_none())
            && !(!double_tap_mine && overlay.player_unmineable && overlay.item_drop.is_some())
    }

    pub fn try_begin_mine(
        &self,
        tile: Option<TilePosition>,
        player: &Player,
        world: &World,
        units: &mut UnitWorld,
        mouse_captured: bool,
        double_tap_mine: bool,
    ) -> bool {
        if self.can_mine(tile, player, world, units, mouse_captured, double_tap_mine) {
            units.unit_mut(player.unit.unwrap()).unwrap().mine_tile = tile;
            return true;
        }
        false
    }

    pub fn try_stop_mine(
        &self,
        player: &Player,
        world: &World,
        units: &mut UnitWorld,
        state: &crate::game::GameState,
    ) -> bool {
        if !player.dead(units) {
            let id = player.unit.unwrap();
            let unit = units.unit(id).unwrap();
            if unit.mining(
                units.unit_type(unit.type_id),
                world,
                &state.rules,
                state.is_editor(),
            ) {
                units.unit_mut(id).unwrap().mine_tile = None;
                return true;
            }
        }
        false
    }

    pub fn try_stop_mine_at(
        &self,
        tile: Option<TilePosition>,
        player: &Player,
        units: &mut UnitWorld,
    ) -> bool {
        if !player.dead(units) {
            let unit = units.unit_mut(player.unit.unwrap()).unwrap();
            if unit.mine_tile == tile {
                unit.mine_tile = None;
                return true;
            }
        }
        false
    }

    /// Authoritative requestItem/takeItems path. Network RPC validation is
    /// performed by the server before invoking the same inventory mutation.
    pub fn request_item(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        player: &Player,
        building: EntityId,
        item: ContentId,
        amount: i32,
    ) -> i32 {
        let Some(build) = world.buildings.get(&building) else {
            return 0;
        };
        if !crate::game::Teams::can_interact(player.team, build.team)
            || (player.x - build.x).powi(2) + (player.y - build.y).powi(2)
                > Self::ITEM_TRANSFER_RANGE.powi(2)
            || player.dead(units)
            || amount <= 0
        {
            return 0;
        }
        let (position, x, y) = (build.tile, build.x, build.y);
        let unit_id = player.unit.unwrap();
        let definition = units.unit_type_ref(units.units[&unit_id].type_id);
        let accepted = units.units[&unit_id]
            .max_accepted(item, &definition)
            .min(amount);
        let removed = world.remove_stack(position, item, accepted);
        if removed > 0 {
            units
                .units
                .get_mut(&unit_id)
                .unwrap()
                .add_item(item, removed, &definition);
            use crate::entities::{
                comp::miner_comp::{MiningTask, MiningTransferTarget},
                simulation_timers::SimulationTask,
            };
            for index in 0..(removed / 3).clamp(1, 8) {
                world.timers.run(
                    index as f32 * 3.0,
                    SimulationTask::Mining(MiningTask::TransferEffect {
                        item,
                        amount: 1,
                        x,
                        y,
                        target: MiningTransferTarget::Unit(unit_id),
                    }),
                );
            }
        }
        self.events.push(InputEvent::Withdraw {
            building,
            player: player.id,
            item,
            requested: amount,
        });
        removed
    }

    /// transferInventory/transferItemTo share the canonical building subclass
    /// acceptStack/handleStack dispatch, including turret ammunition.
    pub fn transfer_inventory(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        player: &Player,
        building: EntityId,
        rules: &crate::game::Rules,
    ) -> i32 {
        let Some(build) = world.buildings.get(&building) else {
            return 0;
        };
        if (player.x - build.x).powi(2) + (player.y - build.y).powi(2)
            > Self::ITEM_TRANSFER_RANGE.powi(2)
            || build.items.is_none()
            || player.dead(units)
            || !(world.block(build.block).always_allow_deposit || !rules.only_deposit_core)
        {
            return 0;
        }
        let position = build.tile;
        let unit_id = player.unit.unwrap();
        let unit = &units.units[&unit_id];
        let (item, amount, x, y, team) = (
            unit.stack.item,
            unit.stack.amount,
            unit.x,
            unit.y,
            unit.team,
        );
        let accepted = world.accept_stack(position, item, amount, Some(team));
        let unit = units.units.get_mut(&unit_id).unwrap();
        unit.stack.amount = (unit.stack.amount - accepted).max(0);
        use crate::entities::{
            comp::miner_comp::{MiningTask, MiningTransferTarget},
            simulation_timers::SimulationTask,
        };
        for index in 0..(accepted / 3).clamp(1, 8) {
            world.timers.run(
                index as f32 * 3.0,
                SimulationTask::Mining(MiningTask::TransferEffect {
                    item,
                    amount: accepted,
                    x,
                    y,
                    target: MiningTransferTarget::Building(building),
                }),
            );
        }
        if accepted > 0 {
            world.handle_stack(position, item, accepted, Some(team));
        }
        self.events.push(InputEvent::Deposit {
            building,
            player: player.id,
            item,
            amount: accepted,
        });
        accepted
    }
    pub fn drop_item(&mut self, units: &mut UnitWorld, player: &Player, angle: f32) {
        let Some(unit) = player.unit.and_then(|id| units.units.get_mut(&id)) else {
            return;
        };
        self.events.push(InputEvent::DropItem {
            unit: unit.id,
            item: unit.stack.item,
            x: unit.x,
            y: unit.y,
            angle,
        });
        unit.clear_item();
    }
    pub fn can_tap_player(&self, x: f32, y: f32, player: &Player, units: &UnitWorld) -> bool {
        (player.x - x).powi(2) + (player.y - y).powi(2) <= Self::PLAYER_SELECT_RANGE.powi(2)
            && !player.dead(units)
            && units.units[&player.unit.unwrap()].stack.amount > 0
            && self.block.is_none()
    }
    pub fn try_tap_player(&mut self, x: f32, y: f32, player: &Player, units: &UnitWorld) -> bool {
        if !self.can_tap_player(x, y, player, units) {
            return false;
        }
        self.dropping_item = true;
        true
    }
    pub fn can_deposit_item(
        &self,
        building: &crate::world::Building,
        world: &World,
        rules: &crate::game::Rules,
    ) -> bool {
        let cooldown = world.block(building.block).deposit_cooldown;
        if cooldown >= 0.0 {
            self.item_deposit_cooldown - rules.item_deposit_cooldown <= -cooldown
        } else {
            self.item_deposit_cooldown <= 0.0
        }
    }
    pub fn try_drop_items(
        &mut self,
        building: Option<EntityId>,
        x: f32,
        y: f32,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &crate::game::Rules,
        paused: bool,
    ) {
        if player.dead(units) {
            return;
        }
        if !self.dropping_item
            || units.units[&player.unit.unwrap()].stack.amount <= 0
            || self.can_tap_player(x, y, player, units)
            || paused
        {
            self.dropping_item = false;
            return;
        }
        self.dropping_item = false;
        let unit = &units.units[&player.unit.unwrap()];
        let stack = unit.stack;
        let valid = building
            .and_then(|id| world.buildings.get(&id))
            .is_some_and(|build| {
                world.accept_stack(build.tile, stack.item, stack.amount, Some(player.team)) > 0
                    && crate::game::Teams::can_interact(player.team, build.team)
                    && world.block(build.block).has_items
            });
        if valid {
            let id = building.unwrap();
            let build = &world.buildings[&id];
            if (world.block(build.block).always_allow_deposit || !rules.only_deposit_core)
                && self.can_deposit_item(build, world, rules)
            {
                self.transfer_inventory(world, units, player, id, rules);
                self.item_deposit_cooldown = rules.item_deposit_cooldown;
            }
        } else {
            self.drop_item(
                units,
                player,
                crate::arc::math::Angles::angle(x - player.x, y - player.y),
            );
        }
    }
    pub fn is_placing(&self) -> bool {
        self.block.is_some()
    }
    pub fn select_block(&mut self, block: Option<ContentId>) {
        self.block = block;
        self.line_plans.clear();
    }
    pub fn tile_position(&self, world: &World, x: f32, y: f32, breaking: bool) -> (i32, i32) {
        let offset = if breaking {
            0.0
        } else {
            self.block.map_or(0.0, |id| world.block(id).offset)
        };
        (World::to_tile(x - offset), World::to_tile(y - offset))
    }
    pub fn valid_place(
        &self,
        context: &BuildContext<'_>,
        player: &Player,
        x: i32,
        y: i32,
        id: ContentId,
        rotation: i32,
        ignore_units: bool,
    ) -> bool {
        let valid = if ignore_units {
            Build::valid_place_ignore_units(context, id, player.team, x, y, rotation, true, true)
        } else {
            Build::valid_place(context, id, player.team, x, y, rotation, true, true)
        };
        if !valid {
            return false;
        }
        let block = context.world.block(id);
        let bounds = Build::bounds(block, x, y);
        if let Some(unit) = player.unit.and_then(|id| context.units.units.get(&id)) {
            if player.is_builder(context.units) {
                for plan in &unit.plans {
                    let plan = plan.borrow();
                    if plan.breaking {
                        continue;
                    }
                    let replace = block.can_replace(context.world.block(plan.block.unwrap()))
                        && plan.x == x
                        && plan.y == y;
                    if !replace && plan.bounds(context.world).overlaps(bounds) {
                        return false;
                    }
                }
            }
        }
        true
    }
    pub fn plan_at<'a>(
        &'a self,
        player: &Player,
        units: &'a UnitWorld,
        world: &World,
        x: i32,
        y: i32,
        size: i32,
    ) -> Option<&'a BuildPlanRef> {
        let offset = ((size + 1) % 2) as f32 * TILE_SIZE / 2.0;
        let width = size as f32 * TILE_SIZE;
        let bounds = crate::arc::math::geom::Rect::new(
            x as f32 * TILE_SIZE + offset - width / 2.0,
            y as f32 * TILE_SIZE + offset - width / 2.0,
            width,
            width,
        );
        let overlaps = |plan: &&BuildPlanRef| {
            let plan = plan.borrow();
            let Some(tile) = plan.tile(world) else {
                return false;
            };
            let block = world.block(if plan.breaking {
                tile.block
            } else {
                plan.block.unwrap()
            });
            Build::bounds(block, plan.x, plan.y).overlaps(bounds)
        };
        if let Some(unit) = player.unit.and_then(|id| units.units.get(&id)) {
            if let Some(plan) = unit.plans.iter().find(overlaps) {
                return Some(plan);
            }
        }
        self.select_plans.iter().find(overlaps)
    }
    pub fn flush_plans(
        &self,
        plans: &[BuildPlanRef],
        reverse: bool,
        player: &Player,
        world: &World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) -> usize {
        if !player.is_builder(units) {
            return 0;
        }
        let unit_id = player.unit.unwrap();
        let mut inserted = 0;
        let order: Vec<_> = if reverse {
            (0..plans.len()).rev().collect()
        } else {
            (0..plans.len()).collect()
        };
        for index in order {
            let plan = plans[index].borrow();
            let Some(id) = plan.block else { continue };
            if self.valid_place(
                &environment.context(world, units),
                player,
                plan.x,
                plan.y,
                id,
                plan.rotation,
                true,
            ) {
                let unit_type = units.unit_type_ref(units.units[&unit_id].type_id);
                units.units.get_mut(&unit_id).unwrap().add_build(
                    plan.copy(),
                    !reverse,
                    &unit_type,
                    world,
                );
                inserted += 1;
            }
        }
        inserted
    }
    pub fn break_block(
        &self,
        x: i32,
        y: i32,
        player: &Player,
        world: &World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) -> bool {
        if !player.is_builder(units)
            || !Build::valid_break(&environment.context(world, units), player.team, x, y)
        {
            return false;
        }
        let tile = world.tile_building(x, y).unwrap();
        let plan = BuildPlan::breaking(tile.x as i32, tile.y as i32, world);
        let id = player.unit.unwrap();
        let definition = units.unit_type_ref(units.units[&id].type_id);
        units
            .units
            .get_mut(&id)
            .unwrap()
            .add_build(plan, true, &definition, world);
        true
    }
    pub fn remove_selection(
        &mut self,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        player: &Player,
        world: &World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) -> usize {
        let area = Placement::normalize_area(x, y, x2, y2, self.rotation, false, Self::MAX_LENGTH);
        let mut found = HashSet::new();
        let mut count = 0;
        for dx in 0..=(area.x2 - area.x).abs() {
            for dy in 0..=(area.y2 - area.y).abs() {
                if let Some(tile) =
                    world.tile_building(x + dx * (x2 - x).signum(), y + dy * (y2 - y).signum())
                {
                    if found.insert(tile.pos())
                        && self.break_block(
                            tile.x as i32,
                            tile.y as i32,
                            player,
                            world,
                            units,
                            environment,
                        )
                    {
                        count += 1;
                    }
                }
            }
        }
        // Cancelling an unstarted placement in a remove selection is separate
        // from deconstructing an existing building.
        let bounds = crate::arc::math::geom::Rect::new(
            area.x as f32 * TILE_SIZE,
            area.y as f32 * TILE_SIZE,
            (area.x2 - area.x) as f32 * TILE_SIZE,
            (area.y2 - area.y) as f32 * TILE_SIZE,
        );
        if let Some(unit) = player.unit.and_then(|id| units.units.get_mut(&id)) {
            unit.plans.retain(|plan| {
                let plan = plan.borrow();
                plan.breaking || !plan.bounds(world).overlaps(bounds)
            });
        }
        count
    }
    pub fn update_line(
        &mut self,
        world: &World,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        diagonal: bool,
        _rectangle: bool,
        conveyor_pathfinding: bool,
    ) {
        self.line_plans.clear();
        let Some(id) = self.block else { return };
        let block = world.block(id);
        let diagonal = diagonal != block.swap_diagonal_placement;
        let points = if diagonal && block.allow_diagonal {
            Placement::pathfind_line(
                world,
                Some(id),
                block.conveyor_placement,
                conveyor_pathfinding,
                x,
                y,
                x2,
                y2,
            )
        } else if block.allow_rectangle_placement {
            Placement::normalize_rectangle(x, y, x2, y2, block.size)
        } else {
            Placement::normalize_line(x, y, x2, y2)
        };
        let base_rotation = if x == x2 && y == y2 {
            self.rotation
        } else {
            ((crate::arc::math::Angles::angle((x2 - x) as f32, (y2 - y) as f32) + 45.0) / 90.0)
                as i32
                % 4
        };
        for (index, point) in points.iter().enumerate() {
            if self.line_plans.last().is_some_and(|previous| {
                let previous = previous.borrow();
                Build::bounds(block, previous.x, previous.y)
                    .overlaps(Build::bounds(block, point.x, point.y))
            }) {
                continue;
            }
            let rotation = if points.len() > 1 && !block.ignore_line_rotation {
                let direction = if index + 1 < points.len() {
                    let next = points[index + 1];
                    crate::world::Tile::relative(point.x, point.y, next.x, next.y) as i32
                } else if block.conveyor_placement {
                    let previous = points[index - 1];
                    crate::world::Tile::relative(previous.x, previous.y, point.x, point.y) as i32
                } else {
                    base_rotation
                };
                if direction == -1 {
                    self.rotation
                } else {
                    direction
                }
            } else {
                self.rotation
            };
            let mut plan =
                BuildPlan::configured(point.x, point.y, rotation, block, block.next_config());
            plan.anim_scale = 1.0;
            self.line_plans.push(plan.into());
            self.rotation = rotation;
        }
    }
}
