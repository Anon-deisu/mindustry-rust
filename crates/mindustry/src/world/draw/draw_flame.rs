// Source: core/src/mindustry/world/draw/DrawFlame.java
use super::{DrawBehavior, DrawContext, fill_circle, rgba, sprite, white};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::{
        draw::{DrawList, RegionSource},
        layer::Layer,
        light_renderer::{LightRenderer, Lighting},
    },
};
#[derive(Clone, Debug)]
pub struct DrawFlame {
    pub flame_color: Color,
    pub light_radius: f32,
    pub light_alpha: f32,
    pub light_sin_scl: f32,
    pub light_sin_mag: f32,
    pub flame_radius: f32,
    pub flame_radius_in: f32,
    pub flame_radius_scl: f32,
    pub flame_radius_mag: f32,
    pub flame_radius_in_mag: f32,
    pub flame_x: f32,
    pub flame_y: f32,
}
impl Default for DrawFlame {
    fn default() -> Self {
        Self {
            flame_color: rgba(0xffc999),
            light_radius: 60.0,
            light_alpha: 0.65,
            light_sin_scl: 10.0,
            light_sin_mag: 5.0,
            flame_radius: 3.0,
            flame_radius_in: 1.9,
            flame_radius_scl: 5.0,
            flame_radius_mag: 2.0,
            flame_radius_in_mag: 1.0,
            flame_x: 0.0,
            flame_y: 0.0,
        }
    }
}
impl DrawFlame {
    pub fn new(color: Color) -> Self {
        Self {
            flame_color: color,
            ..Self::default()
        }
    }
}
impl DrawBehavior for DrawFlame {
    fn load_block(
        &mut self,
        block: &mut crate::world::Block,
        _: super::DrawerOwner,
    ) -> Result<(), String> {
        block.emit_light = true;
        block.light_clip_size = block
            .light_clip_size
            .max((self.light_radius + self.light_sin_mag) * 2.0 * block.size as f32);
        Ok(())
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, random: &mut Rand) {
        if c.warmup > 0.0 && self.flame_color.a > 0.001 {
            let cr = random.random_max(0.1);
            d.z = Layer::BLOCK + 0.01;
            d.alpha(c.warmup);
            sprite(
                d,
                &r.region(&format!("{}-top", c.block.name)),
                c.building.x,
                c.building.y,
                0.0,
            );
            let alpha = (0.7 + Mathf::absin(c.world.time, 8.0, 0.3) + random.random_max(0.06)
                - 0.06)
                * c.warmup;
            d.color = self.flame_color;
            d.alpha(alpha);
            fill_circle(
                d,
                c.building.x + self.flame_x,
                c.building.y + self.flame_y,
                self.flame_radius
                    + Mathf::absin(c.world.time, self.flame_radius_scl, self.flame_radius_mag)
                    + cr,
            );
            d.color = white();
            d.alpha(c.warmup);
            fill_circle(
                d,
                c.building.x + self.flame_x,
                c.building.y + self.flame_y,
                self.flame_radius_in
                    + Mathf::absin(
                        c.world.time,
                        self.flame_radius_scl,
                        self.flame_radius_in_mag,
                    )
                    + cr,
            );
            d.color = white();
        }
    }
    fn draw_light(
        &self,
        c: &DrawContext<'_>,
        _: &dyn RegionSource,
        l: &mut LightRenderer,
        s: &Lighting,
    ) {
        l.add(
            s,
            c.building.x + self.flame_x,
            c.building.y + self.flame_y,
            (self.light_radius
                + Mathf::absin(c.world.time, self.light_sin_scl, self.light_sin_mag))
                * c.warmup
                * c.block.size as f32,
            self.flame_color,
            self.light_alpha,
        );
    }
}
