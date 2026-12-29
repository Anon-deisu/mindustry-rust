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
            if r.is_found(&c.block.team_base_region(r)) {
                let (base, overlay) = c.block.team_overlay(id, r);
                if overlay.identity == base.identity {
                    d.color = crate::game::Team::get(id as i32).color;
                    d.alpha(alpha);
                }
                sprite(d, &overlay, c.x, c.y, 0.0);
                d.color = crate::arc::graphics::Color::new(1.0, 1.0, 1.0, alpha);
            }
        }
    }
    fn icons(&self, _: &Block, _: &dyn RegionSource, main: &TextureRegion) -> Vec<TextureRegion> {
        vec![main.clone()]
    }
}
