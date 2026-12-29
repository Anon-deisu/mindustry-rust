// Source: core/src/mindustry/world/draw/DrawRegion.java
use super::{DrawBehavior, DrawContext, PlanContext, sprite, white};
use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
    },
    world::Block,
};
#[derive(Clone, Debug)]
pub struct DrawRegion {
    pub suffix: String,
    pub name: Option<String>,
    pub color: Option<Color>,
    pub spin_sprite: bool,
    pub draw_plan: bool,
    pub building_rotate: bool,
    pub rotate_speed: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub layer: f32,
}
impl Default for DrawRegion {
    fn default() -> Self {
        Self {
            suffix: String::new(),
            name: None,
            color: None,
            spin_sprite: false,
            draw_plan: true,
            building_rotate: false,
            rotate_speed: 0.0,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            layer: -1.0,
        }
    }
}
impl DrawRegion {
    pub fn new(suffix: impl Into<String>) -> Self {
        Self {
            suffix: suffix.into(),
            ..Self::default()
        }
    }
    pub fn region_name(&self, b: &Block) -> String {
        match &self.name {
            Some(name) => name.clone(),
            None => format!("{}{}", b.name, self.suffix),
        }
    }
}
impl DrawBehavior for DrawRegion {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        if let Some(color) = self.color {
            d.color = color;
        }
        let region = r.region(&self.region_name(c.block));
        let rotation = c.total_progress * self.rotate_speed
            + self.rotation
            + if self.building_rotate {
                c.rotation()
            } else {
                0.0
            };
        if self.spin_sprite {
            Drawf::spin_sprite(
                d,
                &region,
                c.building.x + self.x,
                c.building.y + self.y,
                rotation,
            );
        } else {
            sprite(
                d,
                &region,
                c.building.x + self.x,
                c.building.y + self.y,
                rotation,
            );
        }
        if self.color.is_some() {
            d.color = white();
        }
        d.z = z;
    }
    fn draw_plan(&self, c: &PlanContext<'_>, r: &dyn RegionSource, d: &mut DrawList) {
        if !self.draw_plan {
            return;
        }
        let region = r.region(&self.region_name(c.block));
        let rotation = if self.building_rotate {
            c.rotation as f32 * 90.0
        } else {
            self.rotation
        };
        if self.spin_sprite {
            Drawf::spin_sprite(d, &region, c.x + self.x, c.y + self.y, rotation);
        } else {
            sprite(d, &region, c.x + self.x, c.y + self.y, rotation);
        }
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource, _: &TextureRegion) -> Vec<TextureRegion> {
        vec![r.region(&self.region_name(b))]
    }
}
