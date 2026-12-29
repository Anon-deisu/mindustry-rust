// Source: core/src/mindustry/world/draw/DrawBlurSpin.java
use super::{DrawBehavior, DrawContext};
use crate::{
    arc::math::Rand,
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
    },
    world::Block,
};
#[derive(Clone, Debug)]
pub struct DrawBlurSpin {
    pub suffix: String,
    pub rotate_speed: f32,
    pub x: f32,
    pub y: f32,
    pub blur_thresh: f32,
}
impl Default for DrawBlurSpin {
    fn default() -> Self {
        Self {
            suffix: String::new(),
            rotate_speed: 1.0,
            x: 0.0,
            y: 0.0,
            blur_thresh: 0.7,
        }
    }
}
impl DrawBlurSpin {
    pub fn new(suffix: impl Into<String>, speed: f32) -> Self {
        Self {
            suffix: suffix.into(),
            rotate_speed: speed,
            ..Self::default()
        }
    }
}
impl DrawBehavior for DrawBlurSpin {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        Drawf::spin_sprite(
            d,
            &r.region(&format!(
                "{}{}{}",
                c.block.name,
                self.suffix,
                if c.warmup > self.blur_thresh {
                    "-blur"
                } else {
                    ""
                }
            )),
            c.building.x + self.x,
            c.building.y + self.y,
            c.total_progress * self.rotate_speed,
        );
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource, _: &TextureRegion) -> Vec<TextureRegion> {
        vec![r.region(&format!("{}{}", b.name, self.suffix))]
    }
}
