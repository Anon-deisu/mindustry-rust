// Source: core/src/mindustry/world/draw/DrawLiquidOutputs.java
use super::{DrawBehavior, DrawContext, PlanContext, sprite};
use crate::{
    arc::math::Rand,
    graphics::draw::{DrawList, RegionSource},
};
#[derive(Clone, Debug, Default)]
pub struct DrawLiquidOutputs;
impl DrawBehavior for DrawLiquidOutputs {
    fn load_block(
        &mut self,
        _: &mut crate::world::Block,
        owner: super::DrawerOwner,
    ) -> Result<(), String> {
        if owner != super::DrawerOwner::GenericCrafter {
            return Err("This drawer requires the block to be a GenericCrafter. Use a different drawer.".into());
        }
        Ok(())
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        for (i, stack) in c.output_liquids.iter().enumerate() {
            let side = if i < c.liquid_output_directions.len() {
                c.liquid_output_directions[i]
            } else {
                -1
            };
            if side != -1 {
                let rotation = (side + c.building.rotation) % 4;
                let liquid = &c.world.liquids[stack.liquid as usize];
                let name = format!(
                    "{}-{}-output{}",
                    c.block.name,
                    liquid.name,
                    if rotation > 1 { 2 } else { 1 }
                );
                sprite(
                    d,
                    &r.region(&name),
                    c.building.x,
                    c.building.y,
                    rotation as f32 * 90.0,
                );
            }
        }
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        for (i, stack) in c.output_liquids.iter().enumerate() {
            let side = if i < c.liquid_output_directions.len() {
                c.liquid_output_directions[i]
            } else {
                -1
            };
            if side != -1 {
                let rotation = (side + c.rotation) % 4;
                let liquid = &c.world.liquids[stack.liquid as usize];
                sprite(
                    d,
                    &r.region(&format!(
                        "{}-{}-output{}",
                        c.block.name,
                        liquid.name,
                        if rotation > 1 { 2 } else { 1 }
                    )),
                    c.x,
                    c.y,
                    rotation as f32 * 90.0,
                );
            }
        }
    }
}
