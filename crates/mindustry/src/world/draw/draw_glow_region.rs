// Source: core/src/mindustry/world/draw/DrawGlowRegion.java
use super::{DrawBehavior, DrawContext, sprite};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::{
        draw::{BlendMode, DrawList, RegionSource},
        layer::Layer,
    },
};
#[derive(Clone, Debug)]
pub struct DrawGlowRegion {
    pub blending: BlendMode,
    pub suffix: String,
    pub alpha: f32,
    pub glow_scale: f32,
    pub glow_intensity: f32,
    pub rotate_speed: f32,
    pub layer: f32,
    pub rotate: bool,
    pub color: Color,
}
impl Default for DrawGlowRegion {
    fn default() -> Self {
        Self {
            blending: BlendMode::Additive,
            suffix: "-glow".into(),
            alpha: 0.9,
            glow_scale: 10.0,
            glow_intensity: 0.5,
            rotate_speed: 0.0,
            layer: Layer::BLOCK_ADDITIVE,
            rotate: false,
            color: Color::new(1.0, 0.0, 0.0, 1.0),
        }
    }
}
impl DrawBehavior for DrawGlowRegion {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if c.warmup <= 0.001 {
            return;
        }
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        d.blend = self.blending;
        d.color = self.color;
        d.alpha(
            (Mathf::absin(c.total_progress, self.glow_scale, self.alpha) * self.glow_intensity
                + 1.0
                - self.glow_intensity)
                * c.warmup
                * self.alpha,
        );
        sprite(
            d,
            &r.region(&format!("{}{}", c.block.name, self.suffix)),
            c.building.x,
            c.building.y,
            c.total_progress * self.rotate_speed + if self.rotate { c.rotation() } else { 0.0 },
        );
        d.reset();
        d.blend = BlendMode::Normal;
        d.z = z;
    }
}
