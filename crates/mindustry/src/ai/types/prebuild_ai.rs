// Source: core/src/mindustry/ai/types/PrebuildAI.java
use crate::ai::block_indexer::BuildingIndexContext;
use super::{AiContext, miner_ai::MinerTransfer};
use crate::{
    ContentId, TilePosition,
    arc::math::{Angles, Mathf, Rect, Vec2},
    core::World,
    ctype::ContentRef,
    entities::{
        comp::unit_comp::Unit,
        units::{BuildPlan, ai_controller::AIController},
    },
    game::{Rules, teams::BlockPlanRef},
    type_::{Category, UnitType},
    world::{
        Building,
        build::{Build, BuildEnvironment},
    },
};
use std::collections::VecDeque;

#[derive(Clone, Debug)]
pub struct PrebuildAI {
    pub base: AIController,
    last_plan: Option<BlockPlanRef>,
    collect_block: Option<ContentRef>,
    collecting_items: bool,
    mining: bool,
    last_target_item: Option<ContentId>,
    ore: Option<TilePosition>,
}
impl PrebuildAI {
    pub fn new(base: AIController) -> Self {
        Self {
            base,
            last_plan: None,
            collect_block: None,
            collecting_items: false,
            mining: false,
            last_target_item: None,
            ore: None,
        }
    }
    pub(crate) fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        if let Some(block) = &self.collect_block {
            visitor(block);
        }
    }
    pub(crate) fn last_plan_ref(&self) -> Option<&BlockPlanRef> {
        self.last_plan.as_ref()
    }
    fn priority(category: Category) -> f32 {
        match category {
            Category::Production => 11.0,
            Category::Distribution => 10.0,
            Category::Liquid => 9.0,
            Category::Crafting => 8.0,
            _ => 0.0,
        }
    }
    pub fn sort_plans(plans: &mut VecDeque<BlockPlanRef>, world: &World) {
        let mut copy: Vec<_> = plans.drain(..).collect();
        copy.sort_by(|a, b| {
            let a = world.resolve_block(&a.borrow().block);
            let b = world.resolve_block(&b.borrow().block);
            Self::priority(a.category)
                .total_cmp(&Self::priority(b.category))
                .then_with(|| a.build_time.total_cmp(&b.build_time))
        });
        for plan in copy {
            plans.push_front(plan);
        }
    }
    fn can_build(
        unit: &Unit,
        core: &Building,
        block: &ContentRef,
        world: &World,
        rules: &Rules,
    ) -> bool {
        rules.infinite_resources
            || rules.teams.get(unit.team).infinite_resources
            || core.items.as_ref().unwrap().has_stacks(
                &world.resolve_block(block).requirements,
                rules.build_cost_multiplier,
            )
    }
    fn find_next_plan(&self, unit: &Unit, context: &AiContext<'_>) -> Option<BlockPlanRef> {
        let world = context.world;
        let data = context.state.teams.get(unit.team).unwrap();
        let core = data
            .core()
            .map(|reference| world.resolve_building_ref(context.units, reference, None));
        if !world.block_indexer.has_building_tree(unit.team) || core.is_none() {
            return None;
        }
        let core = core.unwrap();
        let plans = data.plans.borrow();
        let candidates = plans.iter().filter(|plan| {
            let plan = plan.borrow();
            let block = world.resolve_block(&plan.block);
            (Self::can_build(unit, core, &plan.block, world, &context.state.rules)
                || !block
                    .requirements
                    .iter()
                    .any(|stack| !world.block_indexer.has_ore(stack.item)))
                && (block.category == Category::Production || {
                    let size = block.size as f32 * 8.0 + 1.0;
                    world.block_indexer.any_building(
                        world,
                        &BuildingIndexContext::new(world, context.units).with_detached(&[], &[unit], &[]),
                        unit.team,
                        Rect::new(
                            plan.x as f32 * 8.0 + block.offset - size / 2.0,
                            plan.y as f32 * 8.0 + block.offset - size / 2.0,
                            size,
                            size,
                        ),
                    )
                })
        });
        let mut result = None;
        let mut minimum = f32::MAX;
        for handle in candidates {
            let plan = handle.borrow();
            let score = Mathf::dst(unit.x, unit.y, plan.x as f32 * 8.0, plan.y as f32 * 8.0)
                - Self::priority(world.resolve_block(&plan.block).category) * 200.0;
            if score <= minimum {
                minimum = score;
                result = Some(handle.clone());
            }
        }
        result.or_else(|| Some(plans.front().unwrap().clone()))
    }
    pub fn update_movement(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        environment: &BuildEnvironment<'_>,
    ) -> Option<MinerTransfer> {
        let world = context.world;
        if let Some(reference) = self.base.target.as_ref() {
            let target = context.target_with_detached(reference, Some(unit));
            unit.look_at(
                Angles::angle_between(unit.x, unit.y, target.position.x, target.position.y),
                definition,
                context.delta,
            );
        } else if !definition.flying {
            unit.look_at(
                unit.pref_rotation(definition, world),
                definition,
                context.delta,
            );
        }
        unit.update_building = !self.collecting_items;
        let mut moving = false;
        let mut transfer = None;
        if self.collecting_items {
            transfer = self.do_mining(unit, definition, context);
            if transfer.is_some() {
                return transfer;
            }
        } else if let Some(plan_ref) = unit.build_plan_ref().cloned() {
            let plan = plan_ref.borrow();
            let build_context = environment.context(world, context.units);
            let valid = !self
                .last_plan
                .as_ref()
                .is_some_and(|plan| plan.borrow().removed)
                && (world
                    .build(plan.x, plan.y)
                    .and_then(|building| world.construction.states.get(&building.id))
                    .is_some_and(|construct| Some(&construct.current) == plan.block.as_ref())
                    || if plan.breaking {
                        Build::valid_break(&build_context, unit.team, plan.x, plan.y)
                    } else {
                        // Build.validPlaceIgnoreUnits rejects a null block before visibility checks.
                        plan.block.as_ref().is_some_and(|block| {
                            Build::valid_place_with_detached(
                                &build_context,
                                block,
                                unit.team,
                                plan.x,
                                plan.y,
                                plan.rotation,
                                true,
                                true,
                                Some(unit),
                            )
                        })
                    });
            if valid {
                let range = (definition.build_range - 20.0).min(100.0);
                let tile = world.tile(plan.x, plan.y).unwrap();
                self.base.move_to(
                    unit,
                    definition,
                    context,
                    Vec2::new(tile.worldx(), tile.worldy()),
                    range - 10.0,
                    20.0,
                    unit.is_flying(),
                    None,
                    false,
                );
                moving = !unit.within(tile.worldx(), tile.worldy(), range);
            } else {
                unit.plans.pop_front();
                self.last_plan = None;
            }
        } else if !context
            .state
            .teams
            .get(unit.team)
            .unwrap()
            .plans
            .borrow()
            .is_empty()
            && self.base.timer_get(2, context.time, 2.0)
        {
            if let Some(plan_ref) = self.find_next_plan(unit, context) {
                let plan = plan_ref.borrow();
                if Build::valid_place_with_detached(
                    &environment.context(world, context.units),
                    &plan.block,
                    unit.team,
                    plan.x as i32,
                    plan.y as i32,
                    plan.rotation as i32,
                    true,
                    true,
                    Some(unit),
                ) {
                    let core = world.resolve_building_ref(
                        context.units,
                        context.state.teams.get(unit.team).unwrap().core().unwrap(),
                        None,
                    );
                    if !Self::can_build(unit, core, &plan.block, world, &context.state.rules) {
                        self.collecting_items = true;
                        self.collect_block = Some(plan.block.clone());
                        self.last_target_item = None;
                        self.ore = None;
                        self.base.timers[0] = context.time;
                    }
                    self.last_plan = Some(plan_ref.clone());
                    unit.add_build(
                        BuildPlan::configured(
                            plan.x as i32,
                            plan.y as i32,
                            plan.rotation as i32,
                            world.resolve_block(&plan.block),
                            plan.config.clone(),
                        ),
                        true,
                        definition,
                        world,
                    );
                }
            }
        }
        self.finish_movement(unit, definition, context, moving);
        transfer
    }
    fn finish_movement(
        &self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        moving: bool,
    ) {
        let world = context.world;
        if !definition.flying {
            let air = world.block_ref(crate::content::Blocks::AIR);
            let floor_ref = world
                .tile_world(unit.x, unit.y)
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone());
            let boost_floor = {
                let floor = world.floor(&floor_ref).unwrap();
                world.resolve_block(&floor_ref).is_duct
                    || floor.damage_taken > 0.0
                    || floor.is_deep()
            };
            unit.update_boosting(
                definition.boost_when_building
                    || moving
                    || boost_floor,
                false,
                definition,
                world,
                context.units,
                context.delta,
            );
        }
    }
    /// Resumes immediately after the original synchronous Call.transferItemTo.
    pub fn finish_transfer(
        &mut self,
        unit: &mut Unit,
        context: &AiContext<'_>,
        building: &crate::world::BuildingRef,
    ) {
        unit.clear_item();
        self.mining = true;
        let core = context.world.resolve_building_ref_with_detached(
            context.units, building, &[], &[unit], &[],
        );
        if Self::can_build(
            unit,
            core,
            self.collect_block.as_ref().unwrap(),
            context.world,
            &context.state.rules,
        ) {
            self.collecting_items = false;
        }
        let definition = context.units.resolve_unit_type(unit.type_ref());
        let position = Vec2::new(core.x, core.y);
        self.base.circle(
            unit,
            definition,
            position,
            definition.range / 1.8,
            self.base.pref_speed(unit, definition, context),
            context.delta,
        );
        self.finish_movement(unit, definition, context, false);
    }
    fn do_mining(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) -> Option<MinerTransfer> {
        let world = context.world;
        let core =
            context
                .state
                .teams
                .closest_core(unit.x, unit.y, unit.team, world, context.units);
        if !unit.can_mine_any(definition, &context.state.rules)
            || core.is_none()
            || self.collect_block.is_none()
        {
            return None;
        }
        let core = core.unwrap();
        let block = self.collect_block.as_ref().unwrap();
        if !unit.valid_mine(
            unit.mine_tile.and_then(|position| world.tile_at(position)),
            true,
            definition,
            world,
        ) {
            unit.mine_tile = None;
        }
        if self.mining {
            let mut item = world
                .resolve_block(block)
                .requirements
                .iter()
                .find(|stack| {
                    !core.items.as_ref().unwrap().has_amount(
                        stack.item,
                        (context.state.rules.build_cost_multiplier * stack.amount as f32).ceil()
                            as i32,
                    )
                })
                .map(|stack| stack.item);
            if item.is_some() {
                self.last_target_item = item;
            } else {
                item = self.last_target_item;
                if !unit.has_item()
                    && Self::can_build(unit, core, block, world, &context.state.rules)
                {
                    self.collecting_items = false;
                    return None;
                }
            }
            if item.is_some_and(|item| {
                crate::entities::comp::miner_comp::core_accept_stack(
                    world,
                    context.units,
                    &context.state.rules,
                    core,
                    item,
                    1,
                    unit.team,
                    Some(unit),
                ) == 0
            }) {
                unit.clear_item();
                unit.mine_tile = None;
                return None;
            }
            if item.is_none()
                || unit.stack.amount >= definition.item_capacity
                || item.is_some_and(|item| !unit.accepts_item(item, definition))
            {
                self.mining = false;
            } else {
                if self.base.timer_get(2, context.time, 60.0) && item.is_some() {
                    self.ore = None;
                    if definition.mine_floor {
                        self.ore = world.block_indexer.find_closest_ore(
                            world,
                            unit.x,
                            unit.y,
                            item.unwrap(),
                        );
                    }
                    if self.ore.is_none() && definition.mine_walls {
                        self.ore = world.block_indexer.find_closest_wall_ore(
                            world,
                            unit.x,
                            unit.y,
                            item.unwrap(),
                        );
                    }
                }
                if let Some(position) = self.ore {
                    let tile = world.tile_at(position).unwrap();
                    self.base.move_to(
                        unit,
                        definition,
                        context,
                        Vec2::new(tile.worldx(), tile.worldy()),
                        definition.mine_range / 2.0,
                        20.0,
                        unit.is_flying(),
                        None,
                        false,
                    );
                    if unit.within(tile.worldx(), tile.worldy(), definition.mine_range)
                        && unit.valid_mine(Some(tile), true, definition, world)
                    {
                        unit.mine_tile = Some(position);
                    }
                }
            }
        } else {
            unit.mine_tile = None;
            if unit.stack.amount == 0 {
                self.mining = true;
                if Self::can_build(unit, core, block, world, &context.state.rules) {
                    self.collecting_items = false;
                }
                return None;
            }
            if unit.within(core.x, core.y, definition.range) {
                if crate::entities::comp::miner_comp::core_accept_stack(
                    world,
                    context.units,
                    &context.state.rules,
                    core,
                    unit.stack.item,
                    unit.stack.amount,
                    unit.team,
                    Some(unit),
                ) > 0
                {
                    return Some(MinerTransfer {
                        building: core.object_ref(),
                        item: unit.stack.item,
                        amount: unit.stack.amount,
                        x: unit.x,
                        y: unit.y,
                    });
                }
                unit.clear_item();
                self.mining = true;
                if Self::can_build(unit, core, block, world, &context.state.rules) {
                    self.collecting_items = false;
                }
            }
            self.base.circle(
                unit,
                definition,
                Vec2::new(core.x, core.y),
                definition.range / 1.8,
                self.base.pref_speed(unit, definition, context),
                context.delta,
            );
        }
        None
    }
}
