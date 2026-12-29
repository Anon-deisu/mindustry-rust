// Source: core/src/mindustry/world/draw/DrawLiquidRegion.java
use super::{DrawBehavior, DrawContext};
use crate::{
    ContentId,
    arc::math::Rand,
    graphics::{
        draw::{DrawList, RegionSource},
        drawf::Drawf,
    },
};
#[derive(Clone, Debug)]
pub struct DrawLiquidRegion {
    pub draw_liquid: Option<ContentId>,
    pub suffix: String,
    pub alpha: f32,
}
impl Default for DrawLiquidRegion {
    fn default() -> Self {
        Self {
            draw_liquid: None,
            suffix: "-liquid".into(),
            alpha: 1.0,
        }
    }
}
impl DrawLiquidRegion {
    pub fn new(liquid: ContentId) -> Self {
        Self {
            draw_liquid: Some(liquid),
            ..Self::default()
        }
    }
}
impl DrawBehavior for DrawLiquidRegion {
    fn load_block(
        &mut self,
        block: &mut crate::world::Block,
        _: super::DrawerOwner,
    ) -> Result<(), String> {
        if !block.has_liquids {
            return Err(format!(
                "Block '{}' has a DrawLiquidRegion, but hasLiquids is false! Make sure it is true.",
                block.name
            ));
        }
        Ok(())
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let liquids = c.building.liquids.as_ref().unwrap();
        let id = self.draw_liquid.unwrap_or_else(|| liquids.current());
        Drawf::liquid(
            d,
            &r.region(&format!("{}{}", c.block.name, self.suffix)),
            c.building.x,
            c.building.y,
            liquids.get(id) / c.block.liquid_capacity * self.alpha,
            c.world.liquids[id as usize].color,
            0.0,
        );
    }
}
