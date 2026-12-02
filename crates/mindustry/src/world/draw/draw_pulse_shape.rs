// Source: core/src/mindustry/world/draw/DrawPulseShape.java
use super::{DrawBehavior, DrawContext};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::{
        draw::{DrawList, Primitive, RegionSource},
        pal::Pal,
    },
    world::TILE_SIZE,
};
#[derive(Clone, Debug)]
pub struct DrawPulseShape {
    pub color: Color,
    pub stroke: f32,
    pub time_scl: f32,
    pub min_stroke: f32,
    pub x: f32,
    pub y: f32,
    pub radius_scl: f32,
    pub layer: f32,
    pub square: bool,
}
impl Default for DrawPulseShape {
    fn default() -> Self {
        Self {
            color: Pal::ACCENT,
            stroke: 2.0,
            time_scl: 100.0,
            min_stroke: 0.2,
            x: 0.0,
            y: 0.0,
            radius_scl: 1.0,
            layer: -1.0,
            square: true,
        }
    }
}
impl DrawBehavior for DrawPulseShape {
    fn draw(&self, c: &DrawContext<'_>, _: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        let f = 1.0 - (c.world.time / self.time_scl) % 1.0;
        let radius = c.block.size as f32 * TILE_SIZE / 2.0 * self.radius_scl;
        d.color = self.color;
        d.stroke = (self.stroke * f + self.min_stroke) * c.warmup;
        let x = c.building.x + self.x;
        let y = c.building.y + self.y;
        if self.square {
            let r = (1.0 + (1.0 - f) * radius).min(radius);
            let left = x - r;
            let bottom = y - r;
            let width = r * 2.0;
            let height = r * 2.0;
            let stroke = d.stroke;
            d.rect(left, bottom, width, stroke);
            d.rect(left, bottom + height, width, -stroke);
            d.rect(left + width, bottom, -stroke, height);
            d.rect(left, bottom, stroke, height);
            d.reset();
            d.z = z;
            return;
        }
        let points = {
            let r = ((2.0 - f * 2.0).clamp(0.0, 1.0) * radius - f - 0.2).max(0.0);
            let w = (0.5 - f).clamp(0.0, 1.0) * radius * 2.0;
            let mut points = Vec::new();
            for (dx, dy) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
                points.push([x + dx * r + dy * w, y + dy * r - dx * w]);
                if f < 0.5 {
                    points.push([x + dx * r - dy * w, y + dy * r + dx * w]);
                }
            }
            points
        };
        d.push(Primitive::Polyline {
            points,
            stroke: d.stroke,
            closed: true,
        });
        d.reset();
        d.z = z;
    }
}
