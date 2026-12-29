// Source: core/src/mindustry/entities/Effect.java (shockwaveDust)
// Source: core/src/mindustry/world/Tile.java (getFloorColor)
// Source: core/src/mindustry/world/Block.java (getColor)

use crate::{
    arc::math::{Angles, Mathf},
    core::{World, runtime_context::UnitFrameContext},
    entities::simulation_timers::SimulationTask,
};

/// The source lambda captures the center, density and ring index, not tiles,
/// floor colors or random samples. Those are read when this Time.run fires.
#[derive(Clone, Debug)]
pub struct ShockwaveDustTask {
    x: f32,
    y: f32,
    density: f32,
    ring: i32,
}

pub fn schedule(world: &World, x: f32, y: f32, radius: f32, density: f32) {
    let waves = Mathf::ceil(radius / 12.0).max(1);
    for ring in 0..waves {
        world.timers.schedule(
            ring as f32 * 3.5,
            SimulationTask::ShockwaveDust(ShockwaveDustTask {
                x,
                y,
                density,
                ring,
            }),
        );
    }
}

impl ShockwaveDustTask {
    pub fn run(self, world: &mut World, frame: &mut UnitFrameContext<'_, '_>) {
        let radius = 1.0 + 12.0 * self.ring as f32;
        let rays = Mathf::ceil(radius * Mathf::PI * 2.0 / 6.0 * self.density);
        for ray in 0..rays {
            if Mathf::random_range(0.0, 1.0) < 0.7 - self.ring as f32 * 0.02 {
                let angle = ray as f32 * 360.0 / rays as f32;
                let ox = Angles::trnsx(angle, radius);
                let oy = Angles::trnsy(angle, radius);
                if let Some(tile) = world.tile_world(self.x + ox, self.y + oy) {
                    let (x, y) = (tile.worldx(), tile.worldy());
                    let rotation = angle + Mathf::random_range(-30.0, 30.0);
                    let mut color =
                        crate::graphics::minimap_renderer::block_color(world, tile, &tile.floor);
                    color.mul(1.7 + Mathf::random_range(-0.15, 0.15));
                    frame.emit_plain_effect(&world.timers, "podLandDust", x, y, rotation, color);
                }
            }
        }
    }
}
