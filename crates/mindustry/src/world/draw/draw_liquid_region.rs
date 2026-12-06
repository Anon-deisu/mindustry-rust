// Source: core/src/mindustry/world/draw/DrawLiquidRegion.java
use super::{DrawBehavior, DrawContext};
use crate::{
    ctype::ContentRef,
    arc::math::Rand,
    graphics::{
        draw::{DrawList, RegionSource},
        drawf::Drawf,
    },
};
#[derive(Clone, Debug)]
pub struct DrawLiquidRegion {
    pub draw_liquid: Option<ContentRef>,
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
    pub fn new(liquid: ContentRef) -> Self {
        Self {
            draw_liquid: Some(liquid),
            ..Self::default()
        }
    }
}
impl DrawBehavior for DrawLiquidRegion {
    fn load(&mut self, block: &mut crate::world::Block, _: &dyn RegionSource) {
        assert!(
            block.has_liquids,
            "Block '{}' has a DrawLiquidRegion but has_liquids is false",
            block.name
        );
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let liquids = c.building.liquids.as_ref().unwrap();
        let liquid_ref = self.draw_liquid.as_ref().unwrap_or_else(|| liquids.current());
        Drawf::liquid(
            d,
            &r.region(&format!("{}{}", c.block.name, self.suffix)),
            c.building.x,
            c.building.y,
            liquids.get(liquid_ref) / c.block.liquid_capacity * self.alpha,
            c.world.liquids.resolve(liquid_ref).color,
            0.0,
        );
    }
}
