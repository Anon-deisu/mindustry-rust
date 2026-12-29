// Source: core/src/mindustry/world/draw/DrawFrames.java
use super::{DrawBehavior, DrawContext, sprite};
use crate::{
    arc::math::{Mathf, Rand},
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    world::Block,
};
#[derive(Clone, Debug)]
pub struct DrawFrames {
    pub frames: i32,
    pub interval: f32,
    pub sine: bool,
}
impl Default for DrawFrames {
    fn default() -> Self {
        Self {
            frames: 3,
            interval: 5.0,
            sine: true,
        }
    }
}
impl DrawBehavior for DrawFrames {
    fn draw(&self, c: &DrawContext<'_>, r: &dyn RegionSource, d: &mut DrawList, _: &mut Rand) {
        let frame = if self.sine {
            Mathf::absin(c.total_progress, self.interval, self.frames as f32 - 0.001) as i32
        } else {
            ((c.total_progress / self.interval) % self.frames as f32) as i32
        };
        sprite(
            d,
            &r.region(&format!("{}-frame{frame}", c.block.name)),
            c.building.x,
            c.building.y,
            0.0,
        );
    }
    fn icons(&self, b: &Block, r: &dyn RegionSource, _: &TextureRegion) -> Vec<TextureRegion> {
        vec![r.region(&format!("{}-frame0", b.name))]
    }
}
