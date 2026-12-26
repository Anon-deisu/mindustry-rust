// Source: core/src/mindustry/world/blocks/environment/WobbleProp.java
use super::Prop;
use crate::{
    arc::math::Mathf,
    graphics::draw::{DrawList, RegionSource, TextureRegion},
    world::{Block, Tile},
};

#[derive(Debug)]
pub struct WobbleProp {
    pub prop: Prop,
    pub wscl: f32,
    pub wmag: f32,
    pub wtscl: f32,
    pub wmag2: f32,
}
impl WobbleProp {
    pub fn new(block: &mut Block) -> Self {
        let prop = Prop::new(block);
        block.break_sound = "plantBreak".into();
        Self {
            prop,
            wscl: 25.0,
            wmag: 0.4,
            wtscl: 1.0,
            wmag2: 1.0,
        }
    }
    pub fn draw_base(
        &self,
        block: &Block,
        tile: &Tile,
        time: f32,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let region = variant_region(block, tile, regions);
        wobble(
            draw,
            &region,
            tile.worldx(),
            tile.worldy(),
            region.width * region.scale,
            region.height * region.scale,
            0.0,
            time,
            self.wscl,
            self.wmag,
            self.wtscl,
            self.wmag2,
        );
    }
}
pub(super) fn variant_region(
    block: &Block,
    tile: &Tile,
    regions: &impl RegionSource,
) -> TextureRegion {
    regions.region(&if block.variants > 0 {
        format!(
            "{}{}",
            block.name,
            Mathf::random_seed_int(tile.pos() as i64, 0, block.variants - 1) + 1
        )
    } else {
        block.name.clone()
    })
}
pub(super) fn wobble(
    draw: &mut DrawList,
    region: &TextureRegion,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    rotation: f32,
    time: f32,
    scale: f32,
    magnitude: f32,
    time_scale: f32,
    magnitude2: f32,
) {
    let (cos, sin) = (Mathf::cos_deg(rotation), Mathf::sin_deg(rotation));
    let points = [
        [-width / 2.0, -height / 2.0],
        [width / 2.0, -height / 2.0],
        [width / 2.0, height / 2.0],
        [-width / 2.0, height / 2.0],
    ]
    .map(|[vx, vy]| {
        let px = x + vx * cos - vy * sin;
        let py = y + vx * sin + vy * cos;
        [
            px + Mathf::sin_scaled(py * 3.0 + time, scale, magnitude)
                + Mathf::sin_scaled(px * 3.0 - time, 70.0 * time_scale, 0.8 * magnitude2),
            py + Mathf::cos_scaled(px * 3.0 + time + 8.0, scale + 6.0, magnitude * 1.1)
                + Mathf::sin_scaled(py * 3.0 - time, 50.0 * time_scale, 0.2 * magnitude2),
        ]
    });
    draw.textured_quad(&region.name, points, [draw.color; 4]);
}
