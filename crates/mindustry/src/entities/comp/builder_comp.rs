// Source: core/src/mindustry/entities/comp/BuilderComp.java
use super::unit_comp::Unit;
use crate::{core::World, entities::units::BuildPlan, game::Rules, type_::UnitType};
impl Unit {
    pub fn can_build(&self, def: &UnitType) -> bool {
        def.build_speed > 0.0 && self.build_speed_multiplier > 0.0
    }
    pub fn is_building(&self) -> bool {
        !self.plans.is_empty()
    }
    pub fn build_plan(&self) -> Option<&BuildPlan> {
        self.plans.front()
    }
    pub fn clear_building(&mut self) {
        self.plans.clear();
    }
    pub fn remove_build(&mut self, x: i32, y: i32, breaking: bool) {
        if let Some(index) = self
            .plans
            .iter()
            .position(|plan| plan.x == x && plan.y == y && plan.breaking == breaking)
        {
            self.plans.remove(index);
        }
    }
    pub fn actively_building(
        &self,
        def: &UnitType,
        world: &World,
        rules: &Rules,
        editor: bool,
    ) -> bool {
        if let Some(plan) = self.plans.front() {
            if !editor
                && !self.within(
                    plan.draw_x(world),
                    plan.draw_y(world),
                    if rules.infinite_resources {
                        f32::MAX
                    } else {
                        def.build_range
                    },
                )
            {
                return false;
            }
        }
        self.is_building() && self.update_building
    }
    pub fn validate_plans(&mut self, world: &World) {
        self.plans.retain(|plan| {
            let Some(tile) = world.tile(plan.x, plan.y) else {
                return false;
            };
            let build = tile.build.and_then(|id| world.buildings.get(&id));
            let same_derelict = build.is_some_and(|b| {
                Some(tile.block) == plan.block
                    && b.tile_x() == plan.x
                    && b.tile_y() == plan.y
                    && b.team == 0
            });
            if plan.breaking {
                return tile.block != 0;
            }
            let block = world.block(plan.block.unwrap());
            let same_rotation = build
                .is_some_and(|b| b.rotation == plan.rotation && !same_derelict)
                || !block.rotate;
            !(same_rotation
                && ((tile.block == block.id && !same_derelict)
                    || (block.is_overlay() && tile.overlay == block.id)
                    || (block.is_floor() && tile.floor == block.id)))
        });
    }
    pub fn should_skip_build(
        &self,
        plan: &BuildPlan,
        core: Option<crate::EntityId>,
        world: &World,
        rules: &Rules,
    ) -> bool {
        if rules.is_infinite_resources(self.team)
            || plan.breaking
            || core.is_none()
            || plan.is_rotation(self.team, world)
            || plan.is_derelict_repair(world, rules)
        {
            return false;
        }
        let items = world.buildings[&core.unwrap()].items.as_ref().unwrap();
        let block = world.block(plan.block.unwrap());
        plan.stuck && !items.has_stacks(&block.requirements, 1.0)
            || block.requirements.iter().any(|stack| {
                !items.has_amount(stack.item, stack.amount.min(15))
                    && (stack.amount as f32 * rules.build_cost_multiplier + 0.5).floor() > 0.0
            })
    }
}
