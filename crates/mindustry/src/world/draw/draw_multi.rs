// Source: core/src/mindustry/world/draw/DrawMulti.java
use super::{DrawBehavior, DrawContext, Drawer, PlanContext};
use crate::{
    arc::math::Rand,
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        light_renderer::{LightRenderer, Lighting},
    },
    world::Block,
};
#[derive(Clone, Debug, Default)]
pub struct DrawMulti {
    pub drawers: Vec<Drawer>,
}
impl DrawBehavior for DrawMulti {
    fn spawn_effects(
        &self,
        context: &DrawContext<'_>,
        effects: &mut crate::entities::part::PartEffectContext<'_>,
    ) {
        for drawer in &self.drawers {
            drawer.spawn_effects(context, effects);
        }
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, rand: &mut Rand) {
        for drawer in &self.drawers {
            drawer.draw(c, r, d, rand);
        }
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        for drawer in &self.drawers {
            drawer.draw_plan(c, r, d);
        }
    }
    fn draw_light(
        &self,
        c: &DrawContext<'_>,
        r: &dyn RegionSource,
        l: &mut LightRenderer,
        s: &Lighting,
    ) {
        for drawer in &self.drawers {
            drawer.draw_light(c, r, l, s);
        }
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource, main: &TextureRegion) -> Vec<TextureRegion> {
        self.drawers
            .iter()
            .flat_map(|drawer| drawer.behavior().icons(b, r, main))
            .collect()
    }
    fn outline_regions(&self, b: &Block, r: &dyn RegionSource, root: &Drawer) -> Vec<TextureRegion> {
        self.drawers
            .iter()
            .flat_map(|drawer| drawer.behavior().outline_regions(b, r, root))
            .collect()
    }
    fn prepare(&mut self) {
        for drawer in &mut self.drawers {
            drawer.prepare();
        }
    }
    fn load_block(&mut self, block: &mut Block, owner: super::DrawerOwner) -> Result<(), String> {
        for drawer in &mut self.drawers {
            drawer.load_block(block, owner)?;
        }
        Ok(())
    }
}
