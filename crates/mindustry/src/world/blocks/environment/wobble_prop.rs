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
/// Block.load replaces the base region with variantRegions[0] after @Load fields.
pub(super) fn base_region(block: &Block, regions: &impl RegionSource) -> TextureRegion {
    if block.variants == 0 {
        regions.region(&block.name)
    } else {
        regions.region(&format!("{}1", block.name))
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
    // Arc Draw.rectv derives the fourth corner before applying the displacement.
    let (ox, oy) = (width / 2.0, height / 2.0);
    let (x, y) = (x - ox + ox, y - oy + oy);
    let (fx, fy, fx2, fy2) = (-ox, -oy, width - ox, height - oy);
    let (cos, sin) = (Mathf::cos_deg(rotation), Mathf::sin_deg(rotation));
    let p1 = [cos * fx - sin * fy + x, sin * fx + cos * fy + y];
    let p2 = [cos * fx - sin * fy2 + x, sin * fx + cos * fy2 + y];
    let p3 = [cos * fx2 - sin * fy2 + x, sin * fx2 + cos * fy2 + y];
    let p4 = [p1[0] + (p3[0] - p2[0]), p3[1] - (p2[1] - p1[1])];
    // TexturedQuad traverses the lower edge first instead of the left edge.
    let points = [p1, p4, p3, p2].map(|[px, py]| {
        let dx = Mathf::sin_scaled(py * 3.0 + time, scale, magnitude)
            + Mathf::sin_scaled(px * 3.0 - time, 70.0 * time_scale, 0.8 * magnitude2);
        let dy = Mathf::cos_scaled(px * 3.0 + time + 8.0, scale + 6.0, magnitude * 1.1)
            + Mathf::sin_scaled(py * 3.0 - time, 50.0 * time_scale, 0.2 * magnitude2);
        [px + dx, py + dy]
    });
    draw.textured_quad(&region.name, points, [draw.color; 4]);
}
