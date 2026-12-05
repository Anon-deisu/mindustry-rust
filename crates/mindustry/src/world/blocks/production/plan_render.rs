// Source: GenericCrafter.java, Separator.java, HeatConductor.java,
// BeamDrill.java and WallCrafter.java drawPlanRegion overrides.
use super::{ProductionBlock, ProductionRuntime};
use crate::{
    core::World,
    entities::units::BuildPlan,
    graphics::draw::{DrawList, RegionSource},
    world::draw::{sprite, PlanContext},
    TeamId,
};
impl ProductionRuntime {
    pub fn draw_plan_config(
        &self,
        world: &World,
        plan: &BuildPlan,
        _plans: &[BuildPlan],
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(reference) = plan.block.as_ref() else {
            return false;
        };
        let Some(handle) = self.blocks.get(&reference.object_id()) else {
            return false;
        };
        let definition = handle.borrow();
        let drill = match &*definition {
            ProductionBlock::Drill(config) => config,
            ProductionBlock::BurstDrill(config) => &config.drill,
            _ => return false,
        };
        let block = world.resolve_block(reference);
        if !plan.world_context || world.tile(plan.x, plan.y).is_none() {
            return true;
        }
        let size = block.size;
        let offset = -(size - 1) / 2;
        let samples = (0..size)
            .flat_map(|dx| {
                (0..size)
                    .filter_map(move |dy| world.tile(plan.x + offset + dx, plan.y + offset + dy))
            })
            .filter_map(|tile| {
                let item = world
                    .resolve_block(&tile.overlay)
                    .item_drop
                    .or(world.resolve_block(&tile.floor).item_drop)?;
                let content = &world.items[item as usize];
                Some(super::OreSample {
                    item,
                    hardness: content.hardness,
                    low_priority: content.low_priority,
                    static_block: world.resolve_block(&tile.block).is_static(),
                })
            });
        if let Some((ore, _)) = drill.count_ore(samples).filter(|_| drill.draw_mine_item) {
            let alpha = draw.color.a;
            draw.color = world.items[ore.item as usize].color;
            draw.color.a *= alpha;
            let item = format!("{}-item", block.name);
            let region = if regions.has_region(&item) {
                regions.region(&item)
            } else {
                regions.region(&format!("drill-item-{}", block.size))
            };
            sprite(draw, &region, plan.draw_x(world), plan.draw_y(world), 0.0);
            draw.color = crate::arc::graphics::Color::WHITE;
        }
        true
    }
    pub fn draw_plan_region(
        &self,
        world: &World,
        plan: &BuildPlan,
        _plans: &[BuildPlan],
        plan_team: Option<TeamId>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(reference) = plan.block.as_ref() else {
            return false;
        };
        let Some(handle) = self.blocks.get(&reference.object_id()) else {
            return false;
        };
        let definition = handle.borrow();
        let block = world.resolve_block(reference);
        let mut context = PlanContext {
            world,
            block,
            x: plan.draw_x(world),
            y: plan.draw_y(world),
            rotation: plan.rotation,
            plan_team: if plan.world_context { plan_team } else { None },
            output_liquids: &[],
            liquid_output_directions: &[],
        };
        if let Some(crafter) = definition.crafter() {
            context.output_liquids = crafter.output_liquids.as_deref().unwrap_or(&[]);
            context.liquid_output_directions = &crafter.liquid_output_directions;
            crafter.drawer.draw_plan(&context, regions, draw);
            return true;
        }
        match &*definition {
            ProductionBlock::Separator(config) => config.drawer.draw_plan(&context, regions, draw),
            ProductionBlock::HeatConductor(config) => {
                config.drawer.draw_plan(&context, regions, draw)
            }
            ProductionBlock::BeamDrill(_) | ProductionBlock::WallCrafter(_) => {
                sprite(
                    draw,
                    &regions.region(&block.name),
                    context.x,
                    context.y,
                    0.0,
                );
                sprite(
                    draw,
                    &regions.region(&format!("{}-top", block.name)),
                    context.x,
                    context.y,
                    plan.rotation as f32 * 90.0,
                );
            }
            // These classes inherit Block.drawPlanRegion, not their live draw().
            _ => return false,
        }
        true
    }
}
