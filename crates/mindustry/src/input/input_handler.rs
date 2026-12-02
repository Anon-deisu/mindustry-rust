// Source: core/src/mindustry/input/InputHandler.java
use super::placement::Placement;
use crate::{
    ContentId, EntityId,
    core::World,
    entities::{UnitWorld, comp::Player, units::BuildPlan},
    io::type_io::Object,
    world::{
        TILE_SIZE,
        build::{Build, BuildContext, BuildEnvironment},
    },
};
use std::{collections::HashSet, rc::Rc};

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
    pub line_plans: Vec<BuildPlan>,
    pub select_plans: Vec<BuildPlan>,
    pub selected_config: Option<Rc<Object>>,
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
            selected_config: None,
        }
    }
}
impl InputHandler {
    pub const MAX_LENGTH: i32 = 100;
    pub fn is_placing(&self) -> bool {
        self.block.is_some()
    }
    pub fn select_block(&mut self, block: Option<ContentId>) {
        self.block = block;
        self.selected_config = None;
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
    ) -> Option<&'a BuildPlan> {
        let offset = ((size + 1) % 2) as f32 * TILE_SIZE / 2.0;
        let width = size as f32 * TILE_SIZE;
        let bounds = crate::arc::math::geom::Rect::new(
            x as f32 * TILE_SIZE + offset - width / 2.0,
            y as f32 * TILE_SIZE + offset - width / 2.0,
            width,
            width,
        );
        let overlaps = |plan: &&BuildPlan| {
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
        plans: &[BuildPlan],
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
            let plan = &plans[index];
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
            unit.plans
                .retain(|plan| plan.breaking || !plan.bounds(world).overlaps(bounds));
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
            let mut plan = BuildPlan::configured(
                point.x,
                point.y,
                rotation,
                block,
                self.selected_config.clone(),
            );
            plan.anim_scale = 1.0;
            self.line_plans.push(plan);
            self.rotation = rotation;
        }
    }
}
