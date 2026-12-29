// Source: core/src/mindustry/world/draw/DrawPower.java
use super::{DrawBehavior, DrawContext, PlanContext, rgba, sprite, white};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    world::{Block, TILE_SIZE},
};
#[derive(Clone, Debug)]
pub struct DrawPower {
    pub suffix: String,
    pub draw_plan: bool,
    pub mixcol: bool,
    pub empty_light_color: Color,
    pub full_light_color: Color,
    pub layer: f32,
}
impl Default for DrawPower {
    fn default() -> Self {
        Self {
            suffix: "-power".into(),
            draw_plan: true,
            mixcol: true,
            empty_light_color: rgba(0xf8c266),
            full_light_color: rgba(0xfb9567),
            layer: -1.0,
        }
    }
}
impl DrawPower {
    pub fn new(suffix: impl Into<String>) -> Self {
        Self {
            suffix: suffix.into(),
            ..Self::default()
        }
    }
    fn empty_name(&self, b: &Block) -> String {
        format!(
            "{}{}{}",
            b.name,
            self.suffix,
            if self.mixcol { "" } else { "-empty" }
        )
    }
}
impl DrawBehavior for DrawPower {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        let status = c.building.power.as_ref().unwrap().status;
        let empty = self.empty_name(c.block);
        if self.mixcol {
            d.color = self.empty_light_color;
            d.color.lerp(self.full_light_color, status);
            if r.has_region(&empty) {
                sprite(d, &r.region(&empty), c.building.x, c.building.y, 0.0);
            } else {
                let radius = (TILE_SIZE * c.block.size as f32 / 2.0 - 1.0) * d.scale[0];
                d.rect(
                    c.building.x - radius,
                    c.building.y - radius,
                    radius * 2.0,
                    radius * 2.0,
                );
            }
        } else {
            sprite(d, &r.region(&empty), c.building.x, c.building.y, 0.0);
            d.alpha(status);
            sprite(
                d,
                &r.region(&format!("{}{}-full", c.block.name, self.suffix)),
                c.building.x,
                c.building.y,
                0.0,
            );
        }
        d.color = white();
        d.z = z;
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        let name = self.empty_name(c.block);
        if self.draw_plan && !self.mixcol && r.has_region(&name) {
            sprite(d, &r.region(&name), c.x, c.y, 0.0);
        }
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource, _: &TextureRegion) -> Vec<TextureRegion> {
        let name = self.empty_name(b);
        if !self.mixcol && r.has_region(&name) {
            vec![r.region(&name)]
        } else {
            Vec::new()
        }
    }
}
