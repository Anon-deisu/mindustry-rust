// Source: core/src/mindustry/world/draw/DrawHeatInput.java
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
pub struct DrawHeatInput {
    pub suffix: String,
    pub heat_color: Color,
    pub heat_pulse: f32,
    pub heat_pulse_scl: f32,
}
impl Default for DrawHeatInput {
    fn default() -> Self {
        Self {
            suffix: "-heat".into(),
            heat_color: Color::new(1.0, 0.22, 0.22, 0.8),
            heat_pulse: 0.3,
            heat_pulse_scl: 10.0,
        }
    }
}
impl DrawHeatInput {
    pub fn new(suffix: impl Into<String>) -> Self {
        Self {
            suffix: suffix.into(),
            ..Self::default()
        }
    }
}
impl DrawBehavior for DrawHeatInput {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        d.z = Layer::BLOCK_ADDITIVE;
        if let Some((sides, requirement)) = c.heat_input {
            let region = r.region(&format!("{}{}", c.block.name, self.suffix));
            for (i, heat) in sides.into_iter().enumerate() {
                if heat > 0.0 {
                    d.blend = BlendMode::Additive;
                    d.color = self.heat_color;
                    let pulse = 1.0 - self.heat_pulse
                        + Mathf::absin(c.world.time, self.heat_pulse_scl, self.heat_pulse);
                    d.alpha(heat / requirement * (self.heat_color.a * pulse));
                    sprite(d, &region, c.building.x, c.building.y, i as f32 * 90.0);
                    d.blend = BlendMode::Normal;
                    d.color = white();
                }
            }
        }
        d.z = Layer::BLOCK;
    }
}
