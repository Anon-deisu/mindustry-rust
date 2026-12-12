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
// Tile.getLinkedTilesAs uses the footprint of the candidate, not the existing tile's block.
pub fn placement_tiles<'a>(
    world: &'a World, block: &crate::world::Block, x: i32, y: i32,
) -> impl Iterator<Item = &'a crate::world::Tile> {
    let (size, offset) = (block.size, block.size_offset);
    world.tile(x, y).into_iter().flat_map(move |_| {
        (0..size).flat_map(move |dx| {
            (0..size).filter_map(move |dy| world.tile(x + offset + dx, y + offset + dy))
        })
    })
}

/// Drill.drawPlace and drawPlanConfig must agree on the dominant ore.
pub fn drill_ore(
    world: &World, block: &crate::world::Block, drill: &super::Drill, x: i32, y: i32,
) -> (Option<(super::OreSample, i32)>, bool) {
    let mut tier_required = false;
    let samples = placement_tiles(world, block, x, y).filter_map(|tile| {
        let item = crate::ai::block_indexer::BlockIndexer::drop(world, tile)?;
        let content = world.items.resolve(&item);
        tier_required |= content.hardness > drill.tier || drill.blocked_items.contains(&item);
        Some(super::OreSample {
            item,
            hardness: content.hardness,
            low_priority: content.low_priority,
            static_block: world.resolve_block(&tile.block).is_static(),
        })
    });
    (drill.count_ore(samples), tier_required)
}

pub fn draw_mine_item(
    world: &World, block: &crate::world::Block, ore: &super::OreSample, x: f32, y: f32,
    regions: &impl RegionSource, draw: &mut DrawList,
) {
    let alpha = draw.color.a;
    draw.color = world.items.resolve(&ore.item).color;
    draw.color.a *= alpha;
    let item = format!("{}-item", block.name);
    let region = if regions.has_region(&item) {
        regions.region(&item)
    } else {
        regions.region(&format!("drill-item-{}", block.size))
    };
    sprite(draw, &region, x, y, 0.0);
    draw.color = crate::arc::graphics::Color::WHITE;
}

impl ProductionRuntime {
    pub fn draw_plan_config(
        &self,
        world: &World,
        plan: &BuildPlan,
        _plans: &[&BuildPlan],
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
        let (ore, _) = drill_ore(world, block, drill, plan.x, plan.y);
        if let Some((ore, _)) = ore.filter(|_| drill.draw_mine_item) {
            draw_mine_item(world, block, &ore, plan.draw_x(world), plan.draw_y(world), regions, draw);
        }
        true
    }
    pub fn draw_plan_region(
        &self,
        world: &World,
        plan: &BuildPlan,
        _plans: &[&BuildPlan],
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
