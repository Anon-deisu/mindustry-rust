// Source: core/src/mindustry/world/draw/DrawPistons.java
use super::{DrawBehavior, DrawContext, PlanContext, sprite};
use crate::{
    arc::math::{Mathf, Rand},
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    world::Block,
};
#[derive(Clone, Debug)]
pub struct DrawPistons {
    pub sin_mag: f32,
    pub sin_scl: f32,
    pub sin_offset: f32,
    pub side_offset: f32,
    pub len_offset: f32,
    pub hori_offset: f32,
    pub angle_offset: f32,
    pub x: f32,
    pub y: f32,
    pub sides: i32,
    pub suffix: String,
}
impl Default for DrawPistons {
    fn default() -> Self {
        Self {
            sin_mag: 4.0,
            sin_scl: 6.0,
            sin_offset: 50.0,
            side_offset: 0.0,
            len_offset: -1.0,
            hori_offset: 0.0,
            angle_offset: 0.0,
            x: 0.0,
            y: 0.0,
            sides: 4,
            suffix: "-piston".into(),
        }
    }
}
impl DrawBehavior for DrawPistons {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let base = format!("{}{}", c.block.name, self.suffix);
        let diagonal = format!("{base}-t");
        for i in 0..self.sides {
            let len = Mathf::absin(
                c.total_progress + self.sin_offset + self.side_offset * self.sin_scl * i as f32,
                self.sin_scl,
                self.sin_mag,
            ) + self.len_offset;
            let angle = self.angle_offset + i as f32 * 360.0 / self.sides as f32;
            let eq315 = (angle - 315.0).abs() < 0.000001;
            let eq135 = (angle - 135.0).abs() < 0.000001;
            let name = if r.has_region(&diagonal) && (eq315 || eq135) {
                diagonal.clone()
            } else {
                let name = format!(
                    "{base}{}",
                    if angle >= 135.0 && angle < 315.0 {
                        1
                    } else {
                        0
                    }
                );
                if r.has_region(&name) {
                    name
                } else {
                    base.clone()
                }
            };
            if eq315 {
                d.scale[1] = -1.0;
            }
            let cos = Mathf::cos_deg(angle);
            let sin = Mathf::sin_deg(angle);
            sprite(
                d,
                &r.region(&name),
                c.building.x + len * cos + self.hori_offset * sin + self.x,
                c.building.y + len * sin - self.hori_offset * cos + self.y,
                angle,
            );
            d.scale[1] = 1.0;
        }
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        let name = format!("{}{}-icon", c.block.name, self.suffix);
        if r.has_region(&name) {
            sprite(d, &r.region(&name), c.x, c.y, 0.0);
        }
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource) -> Vec<TextureRegion> {
        vec![r.region(&format!("{}{}-icon", b.name, self.suffix))]
    }
}
