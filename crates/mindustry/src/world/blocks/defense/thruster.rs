// Source: core/src/mindustry/world/blocks/defense/Thruster.java
use super::wall::Wall;
use crate::{
    ContentId,
    graphics::draw::{DrawList, TextureRegion},
    world::Building,
};

#[derive(Clone, Debug)]
pub struct Thruster {
    pub wall: Wall,
}
impl Thruster {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut wall = Wall::new(id, name);
        wall.block.rotate = true;
        wall.block.quick_rotate = false;
        Self { wall }
    }
    pub fn draw_plan_region(
        &self,
        x: f32,
        y: f32,
        rotation: i32,
        region: &TextureRegion,
        top: &TextureRegion,
        draw: &mut DrawList,
    ) {
        draw.sprite(
            &region.name,
            x,
            y,
            region.width * region.scale,
            region.height * region.scale,
            0.0,
        );
        draw.sprite(
            &top.name,
            x,
            y,
            top.width * top.scale,
            top.height * top.scale,
            rotation as f32 * 90.0,
        );
    }
    pub fn draw_cached(
        &self,
        building: &Building,
        region: &TextureRegion,
        top: &TextureRegion,
        draw: &mut DrawList,
    ) {
        self.draw_plan_region(building.x, building.y, building.rotation, region, top, draw);
    }
}
