// Source: core/src/mindustry/world/draw/DrawMultiWeave.java
use super::{DrawBehavior, DrawContext, sprite, white};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::draw::{BlendMode, DrawList, RegionSource, TextureRegion},
    world::Block,
};
#[derive(Clone, Debug)]
pub struct DrawMultiWeave {
    pub rotate_speed: f32,
    pub rotate_speed2: f32,
    pub fade_weave: bool,
    pub glow_color: Color,
    pub weave_color: Color,
    pub pulse: f32,
    pub pulse_scl: f32,
}
impl Default for DrawMultiWeave {
    fn default() -> Self {
        Self {
            rotate_speed: 1.0,
            rotate_speed2: -0.9,
            fade_weave: false,
            glow_color: Color::new(1.0, 0.4, 0.4, 0.8),
            weave_color: white(),
            pulse: 0.3,
            pulse_scl: 10.0,
        }
    }
}
impl DrawBehavior for DrawMultiWeave {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        d.color = self.weave_color;
        if self.fade_weave {
            d.alpha(c.warmup);
        }
        let region = r.region(&format!("{}-weave", c.block.name));
        let rotation = c.total_progress * self.rotate_speed;
        sprite(d, &region, c.building.x, c.building.y, rotation);
        sprite(
            d,
            &region,
            c.building.x,
            c.building.y,
            rotation * self.rotate_speed2,
        );
        d.blend = BlendMode::Additive;
        d.color = self.glow_color;
        let pulse = 1.0 - self.pulse + Mathf::absin(c.world.time, self.pulse_scl, self.pulse);
        d.alpha(c.warmup * (self.glow_color.a * pulse));
        let glow = r.region(&format!("{}-weave-glow", c.block.name));
        sprite(d, &glow, c.building.x, c.building.y, rotation);
        sprite(
            d,
            &glow,
            c.building.x,
            c.building.y,
            rotation * self.rotate_speed2,
        );
        d.blend = BlendMode::Normal;
        d.reset();
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource, _: &TextureRegion) -> Vec<TextureRegion> {
        if self.fade_weave {
            Vec::new()
        } else {
            vec![r.region(&format!("{}-weave", b.name))]
        }
    }
}
