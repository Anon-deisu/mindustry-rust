// Source: BlockProducer.java, PayloadLoader.java, PayloadRouter.java drawPlanRegion.
use super::{PayloadBlock, PayloadDefinition, PayloadRuntime};
use crate::{
    TeamId,
    core::World,
    ctype::ModOrigin,
    entities::units::BuildPlan,
    graphics::draw::{DrawList, RegionSource},
    world::{
        Block,
        draw::{DrawBehavior, DrawDefault, PlanContext, sprite},
    },
};
impl PayloadRuntime {
    pub fn draw_plan_region(
        &self,
        world: &World,
        plan: &BuildPlan,
        _plans: crate::input::input_handler::QueryEachable<'_>,
        plan_team: Option<TeamId>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(reference) = plan.block.as_ref() else {
            return false;
        };
        let Some(handle) = self.definitions.get(&reference.object_id()) else {
            return false;
        };
        let definition = handle.borrow();
        let block = world.resolve_block(reference);
        let (x, y, rotation) = (
            plan.draw_x(world),
            plan.draw_y(world),
            plan.rotation as f32 * 90.0,
        );
        match &*definition {
            PayloadDefinition::Extra(
                super::extra_runtime::PayloadExtraDefinition::Deconstructor(_),
            ) => {
                DrawDefault.draw_plan(
                    &PlanContext {
                        world,
                        block,
                        x,
                        y,
                        rotation: plan.rotation,
                        plan_team: if plan.world_context { plan_team } else { None },
                        output_liquids: &[],
                        liquid_output_directions: &[],
                    },
                    regions,
                    draw,
                );
            }
            PayloadDefinition::Extra(config) => {
                config.draw_plan(block, x, y, plan.rotation, regions, draw);
            }
            PayloadDefinition::Units(config) => config.draw_plan(
                &PlanContext {
                    world,
                    block,
                    x,
                    y,
                    rotation: plan.rotation,
                    plan_team: if plan.world_context { plan_team } else { None },
                    output_liquids: &[],
                    liquid_output_directions: &[],
                },
                regions,
                draw,
            ),
            PayloadDefinition::Constructor(config) => draw_factory(
                block,
                &config.producer.payload,
                false,
                x,
                y,
                rotation,
                regions,
                draw,
            ),
            PayloadDefinition::SingleBlockProducer(config) => draw_factory(
                block,
                &config.producer.payload,
                false,
                x,
                y,
                rotation,
                regions,
                draw,
            ),
            PayloadDefinition::Loader(config) => {
                draw_factory(block, &config.payload, true, x, y, rotation, regions, draw)
            }
            PayloadDefinition::Unloader(config) => draw_factory(
                block,
                &config.loader.payload,
                true,
                x,
                y,
                rotation,
                regions,
                draw,
            ),
            PayloadDefinition::Router(_) => {
                DrawDefault.draw_plan(
                    &PlanContext {
                        world,
                        block,
                        x,
                        y,
                        rotation: plan.rotation,
                        plan_team: if plan.world_context { plan_team } else { None },
                        output_liquids: &[],
                        liquid_output_directions: &[],
                    },
                    regions,
                    draw,
                );
                sprite(
                    draw,
                    &regions.region(&format!("{}-over", block.name)),
                    x,
                    y,
                    0.0,
                );
            }
            _ => return false,
        }
        true
    }
}
fn draw_factory(
    block: &Block,
    config: &PayloadBlock,
    input: bool,
    x: f32,
    y: f32,
    rotation: f32,
    regions: &impl RegionSource,
    draw: &mut DrawList,
) {
    let mod_name = match &block.minfo.origin {
        Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
        _ => None,
    };
    sprite(draw, &regions.region(&block.name), x, y, 0.0);
    if input {
        sprite(
            draw,
            &config.factory_region(block, "-in", mod_name, regions),
            x,
            y,
            rotation,
        );
    }
    sprite(
        draw,
        &config.factory_region(block, "-out", mod_name, regions),
        x,
        y,
        rotation,
    );
    sprite(
        draw,
        &config.factory_region(block, "-top", mod_name, regions),
        x,
        y,
        0.0,
    );
}
