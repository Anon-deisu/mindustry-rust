// Source: core/src/mindustry/world/draw/DrawHeatRegion.java
use super::{DrawBehavior, DrawContext, sprite, white};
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
pub struct DrawHeatRegion {
    pub color: Color,
    pub pulse: f32,
    pub pulse_scl: f32,
    pub layer: f32,
    pub suffix: String,
}
impl Default for DrawHeatRegion {
    fn default() -> Self {
        Self {
            color: Color::new(1.0, 0.22, 0.22, 0.8),
            pulse: 0.3,
            pulse_scl: 10.0,
            layer: Layer::BLOCK_ADDITIVE,
            suffix: "-glow".into(),
        }
    }
}
impl DrawBehavior for DrawHeatRegion {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        d.z = Layer::BLOCK_ADDITIVE;
        if c.heat > 0.0 {
            let z = d.z;
            if self.layer > 0.0 {
                d.z = self.layer;
            }
            d.blend = BlendMode::Additive;
            d.color = self.color;
            d.color.a = (c.heat / c.heat_requirement).clamp(0.0, 1.0)
                * (self.color.a
                    * (1.0 - self.pulse + Mathf::absin(c.world.time, self.pulse_scl, self.pulse)));
            sprite(
                d,
                &r.region(&format!("{}{}", c.block.name, self.suffix)),
                c.building.x,
                c.building.y,
                0.0,
            );
            d.blend = BlendMode::Normal;
            d.color = white();
            d.z = z;
        }
    }
}
