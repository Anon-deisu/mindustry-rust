// Source: core/src/mindustry/entities/Effect.java (shockwaveDust)
// Source: core/src/mindustry/world/Tile.java (getFloorColor)
// Source: core/src/mindustry/world/Block.java (getColor)

use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf},
    },
    core::World,
    entities::{CombatWorld, combat_world::CombatEvent, simulation_timers::SimulationTask},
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
    pub fn run(self, world: &mut World, combat: &mut CombatWorld) {
        let radius = 1.0 + 12.0 * self.ring as f32;
        let rays = Mathf::ceil(radius * Mathf::PI * 2.0 / 6.0 * self.density);
        for ray in 0..rays {
            if world.rng.chance((0.7 - self.ring as f32 * 0.02) as f64) {
                let angle = ray as f32 * 360.0 / rays as f32;
                let ox = Angles::trnsx(angle, radius);
                let oy = Angles::trnsy(angle, radius);
                if let Some(tile) = world.tile_world(self.x + ox, self.y + oy) {
                    let (x, y) = (tile.worldx(), tile.worldy());
                    let minimap_color = world.environment.minimap_color(tile, &tile.floor);
                    let mut color = match minimap_color {
                        Some(value) if value != 0 => Color::rgba8888(value as u32),
                        _ => world.resolve_block(&tile.floor).map_color,
                    };
                    let rotation = angle + world.rng.range(30.0);
                    color.mul(1.7 + world.rng.range(0.15));
                    combat.events.push(CombatEvent::Effect {
                        name: "podLandDust".into(),
                        x,
                        y,
                        rotation,
                        color,
                    });
                }
            }
        }
    }
}
