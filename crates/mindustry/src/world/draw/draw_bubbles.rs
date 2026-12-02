// Source: core/src/mindustry/world/draw/DrawBubbles.java
use super::{DrawBehavior, DrawContext, fill_circle, polygon, rgba, white};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::draw::{DrawList, RegionSource},
};
#[derive(Clone, Debug)]
pub struct DrawBubbles {
    pub color: Color,
    pub amount: i32,
    pub sides: i32,
    pub stroke_min: f32,
    pub spread: f32,
    pub time_scl: f32,
    pub recurrence: f32,
    pub radius: f32,
    pub fill: bool,
}
impl Default for DrawBubbles {
    fn default() -> Self {
        Self {
            color: rgba(0x7457ce),
            amount: 12,
            sides: 8,
            stroke_min: 0.2,
            spread: 3.0,
            time_scl: 30.0,
            recurrence: 6.0,
            radius: 3.0,
            fill: false,
        }
    }
}
impl DrawBehavior for DrawBubbles {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        if c.warmup <= 0.001 || !c.lod.l1 {
            return;
        }
        d.color = self.color;
        d.color.a = c.warmup * c.lod.alpha1;
        let mut rand = Rand::new(c.building.id as i64);
        for _ in 0..self.amount {
            let x = rand.range(self.spread);
            let y = rand.range(self.spread);
            let life = 1.0
                - ((c.world.time / self.time_scl + rand.random_max(self.recurrence))
                    % self.recurrence);
            if life > 0.0 {
                let radius = (1.0 - life) * self.radius;
                if self.fill {
                    fill_circle(d, c.building.x + x, c.building.y + y, radius);
                } else {
                    d.stroke = c.warmup * (life + self.stroke_min);
                    polygon(
                        d,
                        c.building.x + x,
                        c.building.y + y,
                        self.sides,
                        radius,
                        0.0,
                        false,
                    );
                }
            }
        }
        d.color = white();
    }
}
