// Source: core/src/mindustry/world/draw/DrawSideRegion.java
use super::{DrawBehavior, DrawContext, PlanContext, sprite};
use crate::{
    arc::math::Rand,
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    world::Block,
};
#[derive(Clone, Debug, Default)]
pub struct DrawSideRegion;
impl DrawBehavior for DrawSideRegion {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        sprite(
            d,
            &r.region(&format!(
                "{}-top{}",
                c.block.name,
                if c.building.rotation > 1 { 2 } else { 1 }
            )),
            c.building.x,
            c.building.y,
            c.rotation(),
        );
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        sprite(
            d,
            &r.region(&format!(
                "{}-top{}",
                c.block.name,
                if c.rotation > 1 { 2 } else { 1 }
            )),
            c.x,
            c.y,
            c.rotation as f32 * 90.0,
        );
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource, _: &TextureRegion) -> Vec<TextureRegion> {
        vec![r.region(&format!("{}-top1", b.name))]
    }
}
