// Source: core/src/mindustry/world/draw/DrawHeatOutput.java
use super::{DrawBehavior, DrawContext, PlanContext, sprite, white};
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
pub struct DrawHeatOutput {
    pub heat_color: Color,
    pub heat_pulse: f32,
    pub heat_pulse_scl: f32,
    pub glow_mult: f32,
    pub rot_offset: i32,
    pub draw_glow: bool,
}
impl Default for DrawHeatOutput {
    fn default() -> Self {
        Self {
            heat_color: Color::new(1.0, 0.22, 0.22, 0.8),
            heat_pulse: 0.3,
            heat_pulse_scl: 10.0,
            glow_mult: 1.2,
            rot_offset: 0,
            draw_glow: true,
        }
    }
}
impl DrawBehavior for DrawHeatOutput {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let rotation = (c.building.rotation + self.rot_offset) as f32 * 90.0;
        let top = if (c.building.rotation + self.rot_offset).rem_euclid(4) > 1 {
            2
        } else {
            1
        };
        sprite(
            d,
            &r.region(&format!("{}-top{top}", c.block.name)),
            c.building.x,
            c.building.y,
            rotation,
        );
        if let Some(heat_fraction) = c.heat_output {
            d.z = Layer::BLOCK_ADDITIVE;
            d.blend = BlendMode::Additive;
            d.color = self.heat_color;
            let pulse = 1.0 - self.heat_pulse
                + Mathf::absin(c.world.time, self.heat_pulse_scl, self.heat_pulse);
            d.alpha(heat_fraction * (self.heat_color.a * pulse));
            let heat = format!("{}-heat", c.block.name);
            if r.has_region(&heat) {
                sprite(d, &r.region(&heat), c.building.x, c.building.y, rotation);
            }
            d.color.mul(self.glow_mult);
            let glow = format!("{}-glow", c.block.name);
            if self.draw_glow && r.has_region(&glow) {
                sprite(d, &r.region(&glow), c.building.x, c.building.y, 0.0);
            }
            d.blend = BlendMode::Normal;
            d.color = white();
        }
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        let top = if (c.rotation + self.rot_offset).rem_euclid(4) > 1 {
            2
        } else {
            1
        };
        sprite(
            d,
            &r.region(&format!("{}-top{top}", c.block.name)),
            c.x,
            c.y,
            (c.rotation + self.rot_offset) as f32 * 90.0,
        );
    }
}
