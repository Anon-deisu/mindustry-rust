// Source: core/src/mindustry/world/draw/DrawPumpLiquid.java
use super::{DrawBehavior, DrawContext};
use crate::{
    arc::math::Rand,
    graphics::{
        draw::{DrawList, RegionSource},
        drawf::Drawf,
    },
};
#[derive(Clone, Debug, Default)]
pub struct DrawPumpLiquid;
impl DrawBehavior for DrawPumpLiquid {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if let Some(id) = c.liquid_drop {
            let liquid = &c.world.liquids[id as usize];
            Drawf::liquid(
                d,
                &r.region(&format!("{}-liquid", c.block.name)),
                c.building.x,
                c.building.y,
                c.building.liquids.as_ref().unwrap().get(id) / c.block.liquid_capacity,
                liquid.color,
                0.0,
            );
        }
    }
}
