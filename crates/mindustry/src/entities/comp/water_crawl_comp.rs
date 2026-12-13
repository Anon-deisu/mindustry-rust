// Source: core/src/mindustry/entities/comp/WaterCrawlComp.java
use super::{unit_comp::Unit, vel_comp::water_solid};
use crate::{content::Blocks, core::World};

impl Unit {
    pub(super) fn water_floor_speed_multiplier(&self, world: &World) -> f32 {
        let air = world.block_ref(Blocks::AIR);
        let floor = if self.is_flying() {
            &air
        } else {
            world
                .tile_world(self.x, self.y)
                .filter(|tile| tile.block == air)
                .map_or(&air, |tile| &tile.floor)
        };
        (if world.floor(floor).unwrap().shallow {
            1.0
        } else {
            1.3
        }) * self.speed_multiplier
    }

    pub(super) fn on_water_solid(&self, world: &World) -> bool {
        water_solid(world, self.tile_x(), self.tile_y())
    }

    pub fn on_liquid(&self, world: &World) -> bool {
        world
            .tile_world(self.x, self.y)
            .is_some_and(|tile| world.floor(&tile.floor).unwrap().is_liquid)
    }
}
