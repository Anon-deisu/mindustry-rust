// Source: core/src/mindustry/world/draw/DrawDefault.java
use super::{DrawBehavior, DrawContext, PlanContext, sprite};
use crate::{
    arc::math::Rand,
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    world::Block,
};

#[derive(Clone, Debug, Default)]
pub struct DrawDefault;
impl DrawBehavior for DrawDefault {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        sprite(
            d,
            &r.region(&c.block.name),
            c.building.x,
            c.building.y,
            c.draw_rotation(),
        );
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        let rotation = if c.block.rotate && c.block.rotate_draw {
            c.rotation as f32 * 90.0
        } else {
            0.0
        };
        sprite(d, &r.region(&c.block.name), c.x, c.y, rotation);
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource) -> Vec<TextureRegion> {
        vec![r.region(&b.name)]
    }
}
