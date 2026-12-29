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
            &super::block_region(c.block, r),
            c.building.x,
            c.building.y,
            c.draw_rotation,
        );
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        let rotation = if c.block.rotate && c.block.rotate_draw {
            c.rotation as f32 * 90.0
        } else {
            0.0
        };
        sprite(d, c.block.full_icon.as_ref().unwrap(), c.x, c.y, rotation);
        let alpha = d.color.a;
        if let Some(id) = c.plan_team {
            let basic = format!("{}-team", c.block.name);
            if r.has_region(&basic) {
                let team = crate::game::Team::get(id as i32);
                let tinted = format!("{}-team-{}", c.block.name, team.name);
                let name = if team.has_palette && r.has_region(&tinted) {
                    tinted
                } else {
                    d.color = team.color;
                    d.alpha(alpha);
                    basic
                };
                sprite(d, &r.region(&name), c.x, c.y, 0.0);
                d.color = crate::arc::graphics::Color::new(1.0, 1.0, 1.0, alpha);
            }
        }
    }
    fn icons(&self, _: &Block, _: &dyn RegionSource, main: &TextureRegion) -> Vec<TextureRegion> {
        vec![main.clone()]
    }
}
