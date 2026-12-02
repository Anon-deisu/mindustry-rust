// Source: core/src/mindustry/world/draw/DrawCultivator.java
use super::{DrawBehavior, DrawContext, polygon, rgba, white};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::{
        draw::{DrawList, RegionSource},
        drawf::Drawf,
    },
};
#[derive(Clone, Debug)]
pub struct DrawCultivator {
    pub plant_color: Color,
    pub plant_color_light: Color,
    pub bottom_color: Color,
    pub bubbles: i32,
    pub sides: i32,
    pub stroke_min: f32,
    pub spread: f32,
    pub time_scl: f32,
    pub recurrence: f32,
    pub radius: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for DrawCultivator {
    fn default() -> Self {
        Self {
            plant_color: rgba(0x5541b1),
            plant_color_light: rgba(0x7457ce),
            bottom_color: rgba(0x474747),
            bubbles: 12,
            sides: 8,
            stroke_min: 0.2,
            spread: 3.0,
            time_scl: 70.0,
            recurrence: 6.0,
            radius: 3.0,
            x: 0.0,
            y: 0.0,
        }
    }
}
impl DrawBehavior for DrawCultivator {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        Drawf::liquid(
            d,
            &r.region(&format!("{}-middle", c.block.name)),
            c.building.x,
            c.building.y,
            c.warmup,
            self.plant_color,
            0.0,
        );
        d.color = self.bottom_color;
        d.color.lerp(self.plant_color_light, c.warmup);
        let mut rand = Rand::new(c.building.tile as i64);
        for _ in 0..self.bubbles {
            let x = rand.range(self.spread);
            let y = rand.range(self.spread);
            let life = 1.0
                - ((c.world.time / self.time_scl + rand.random_max(self.recurrence))
                    % self.recurrence);
            if life > 0.0 {
                d.stroke = c.warmup * (life + self.stroke_min);
                polygon(
                    d,
                    c.building.x + x + self.x,
                    c.building.y + y + self.y,
                    self.sides,
                    (1.0 - life) * self.radius,
                    0.0,
                    false,
                );
            }
        }
        d.color = white();
    }
}
