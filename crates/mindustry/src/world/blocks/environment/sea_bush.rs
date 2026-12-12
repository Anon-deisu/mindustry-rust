// Source: core/src/mindustry/world/blocks/environment/SeaBush.java
use super::Prop;
use crate::{
    arc::math::{Angles, Mathf, Rand},
    graphics::draw::{DrawList, Primitive, RegionSource},
    world::{draw::sprite, Block, Tile},
};
#[derive(Debug)]
pub struct SeaBush {
    pub prop: Prop,
    pub lobes_min: i32,
    pub lobes_max: i32,
    pub bot_angle: f32,
    pub origin: f32,
    pub scl_min: f32,
    pub scl_max: f32,
    pub mag_min: f32,
    pub mag_max: f32,
    pub time_range: f32,
    pub spread: f32,
}
impl SeaBush {
    pub fn new(block: &mut Block) -> Self {
        let prop = Prop::new(block);
        block.variants = 0;
        block.obstructs_light = false;
        Self {
            prop,
            lobes_min: 7,
            lobes_max: 7,
            bot_angle: 60.0,
            origin: 0.1,
            scl_min: 30.0,
            scl_max: 50.0,
            mag_min: 5.0,
            mag_max: 15.0,
            time_range: 40.0,
            spread: 0.0,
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
        draw.z = self.prop.layer;
        let mut random = Rand::new(tile.pos() as i64);
        let offset = random.random_max(180.0);
        let lobes = random.random_int(self.lobes_min, self.lobes_max);
        // ContentRegions loads @-bot with the unnumbered @ as its default.
        // Block.load then replaces only the main region with variant one.
        let base = regions.region(&block.name);
        let bottom = regions.region(&format!("{}-bot", block.name));
        let bottom = if regions.is_found(&bottom) { &bottom } else { &base };
        let region = if block.variants == 0 {
            base.clone()
        } else {
            regions.region(&format!("{}1", block.name))
        };
        for i in 0..lobes {
            let base_angle = i as f32 / lobes as f32 * 360.0 + offset + random.range(self.spread);
            let angle = base_angle
                + Mathf::sin_scaled(
                    time + random.random(0.0, self.time_range),
                    random.random(self.scl_min, self.scl_max),
                    random.random(self.mag_min, self.mag_max),
                );
            let (width, height) = (region.width * region.scale, region.height * region.scale);
            let region = if Angles::angle_dist(base_angle, 225.0) <= self.bot_angle {
                bottom
            } else {
                &region
            };
            draw.push(Primitive::Sprite {
                region: region.name.clone(),
                center: [
                    tile.worldx() - Mathf::cos_deg(angle) * self.origin + width * 0.5,
                    tile.worldy() - Mathf::sin_deg(angle) * self.origin,
                ],
                size: [width, height],
                origin: [self.origin * 4.0, height / 2.0],
                rotation: angle,
            });
        }
        let center = regions.region(&format!("{}-center", block.name));
        if regions.is_found(&center) {
            sprite(draw, &center, tile.worldx(), tile.worldy(), 0.0);
        }
    }
}
