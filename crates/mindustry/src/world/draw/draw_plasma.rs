// Source: core/src/mindustry/world/draw/DrawPlasma.java
use super::{DrawBehavior, DrawContext, DrawFlame, rgba, white};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::{
        draw::{BlendMode, DrawList, RegionSource},
        light_renderer::{LightRenderer, Lighting},
    },
};
#[derive(Clone, Debug)]
pub struct DrawPlasma {
    pub flame: DrawFlame,
    pub x: f32,
    pub y: f32,
    pub suffix: String,
    pub plasmas: i32,
    pub plasma1: Color,
    pub plasma2: Color,
}
impl Default for DrawPlasma {
    fn default() -> Self {
        Self {
            flame: DrawFlame::default(),
            x: 0.0,
            y: 0.0,
            suffix: "-plasma-".into(),
            plasmas: 4,
            plasma1: rgba(0xffd06b),
            plasma2: rgba(0xff361b),
        }
    }
}
impl DrawBehavior for DrawPlasma {
    fn load_block(
        &mut self,
        block: &mut crate::world::Block,
        _: super::DrawerOwner,
    ) -> Result<(), String> {
        block.emit_light = true;
        Ok(())
    }
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        d.blend = BlendMode::Additive;
        for i in 0..self.plasmas {
            let region = r.region(&format!("{}{}{i}", c.block.name, self.suffix));
            let radius = region.width * region.scale - 3.0
                + Mathf::absin(c.world.time, 2.0 + i as f32, 5.0 - i as f32 * 0.5);
            d.color = self.plasma1;
            d.color.lerp(self.plasma2, i as f32 / self.plasmas as f32);
            d.alpha(
                (0.3 + Mathf::absin(c.world.time, 2.0 + i as f32 * 2.0, 0.3 + i as f32 * 0.05))
                    * c.warmup,
            );
            d.sprite_sized(
                &region.name,
                [c.building.x + self.x, c.building.y + self.y],
                [radius; 2],
                c.total_progress * (12.0 + i as f32 * 6.0),
            );
        }
        d.color = white();
        d.blend = BlendMode::Normal;
    }
    fn draw_light(
        &self,
        c: &DrawContext<'_>,
        _: &dyn RegionSource,
        l: &mut LightRenderer,
        s: &Lighting,
    ) {
        let mut color = self.plasma2;
        color.lerp(self.plasma1, Mathf::absin(c.world.time, 7.0, 0.2));
        l.add(
            s,
            c.building.x,
            c.building.y,
            (110.0 + Mathf::absin(c.world.time, 5.0, 5.0)) * c.warmup,
            color,
            0.8 * c.warmup,
        );
    }
}
