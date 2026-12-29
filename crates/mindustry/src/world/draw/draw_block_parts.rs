// Source: core/src/mindustry/world/draw/DrawBlockParts.java
use super::{DrawBehavior, DrawContext, PlanContext, sprite};
use crate::{
    arc::math::Rand,
    entities::part::{DrawPart, PartParams},
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        light_renderer::{LightRenderer, Lighting},
    },
    world::Block,
};
#[derive(Clone, Debug, Default)]
pub struct DrawBlockParts {
    pub parts: Vec<DrawPart>,
}
impl DrawBlockParts {
    fn params(c: &DrawContext<'_>) -> PartParams {
        let mut params = PartParams::default();
        params.set(
            c.warmup,
            1.0 - c.progress,
            1.0 - c.progress,
            0.0,
            0.0,
            0.0,
            c.building.x,
            c.building.y,
            c.rotation(),
        );
        params
    }
}
impl DrawBehavior for DrawBlockParts {
    fn spawn_effects(
        &self,
        context: &DrawContext<'_>,
        effects: &mut crate::entities::part::PartEffectContext<'_>,
    ) {
        let params = Self::params(context);
        for part in &self.parts {
            part.spawn_effects(&params, effects);
        }
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let params = Self::params(c);
        for part in &self.parts {
            part.draw(&params, r, d, c.world.time);
        }
    }
    fn draw_light(
        &self,
        c: &DrawContext<'_>,
        r: &dyn RegionSource,
        l: &mut LightRenderer,
        s: &Lighting,
    ) {
        let params = Self::params(c);
        for part in &self.parts {
            part.draw_light(&params, r, l, s, c.world.time);
        }
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        let name = format!("{}-preview", c.block.name);
        if r.has_region(&name) {
            sprite(
                d,
                &r.region(&name),
                c.x,
                c.y,
                if c.block.rotate {
                    c.rotation as f32 * 90.0 - 90.0
                } else {
                    0.0
                },
            );
        }
    }
    fn load_block(&mut self, b: &mut Block) -> Result<(), String> {
        for part in &mut self.parts {
            part.load(&b.name);
        }
        Ok(())
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource) -> Vec<TextureRegion> {
        let name = format!("{}-preview", b.name);
        if r.has_region(&name) {
            vec![r.region(&name)]
        } else {
            Vec::new()
        }
    }
    fn outline_regions(&self, _: &Block, r: &dyn RegionSource) -> Vec<TextureRegion> {
        self.parts
            .iter()
            .flat_map(|part| part.get_outlines(r))
            .collect()
    }
}
