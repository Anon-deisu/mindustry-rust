// Source: core/src/mindustry/entities/Damage.java (dynamicExplosion overloads)
use crate::{TeamId, arc::math::Mathf};

#[derive(Clone, Debug)]
pub enum ExplosionTask {
    Lightning {
        x: f32,
        y: f32,
        power: f32,
        length: i32,
    },
    Fireball {
        x: f32,
        y: f32,
    },
    Wave {
        x: f32,
        y: f32,
        radius: f32,
        explosiveness: f32,
        damage: f32,
        wave: i32,
        waves: i32,
        ignore_team: Option<TeamId>,
    },
}
pub trait DynamicExplosionContext {
    fn random_max(&mut self, max: f32) -> f32;
    fn schedule(&mut self, delay: f32, task: ExplosionTask);
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32);
    fn shake(&mut self, x: f32, y: f32, intensity: f32, duration: f32);
}
pub fn dynamic_explosion(
    context: &mut impl DynamicExplosionContext,
    x: f32,
    y: f32,
    flammability: f32,
    explosiveness: f32,
    power: f32,
    radius: f32,
    damage: bool,
    fire: bool,
    ignore_team: Option<TeamId>,
    explosion_fx: &str,
    base_shake: f32,
) {
    if damage {
        let mut i = 0;
        while (i as f32) < Mathf::clamp_range(power / 700.0, 0.0, 8.0) {
            let length = 5 + ((Mathf::pow(power, 0.98) / 500.0) as i32).clamp(1, 18);
            let delay = i as f32 * 0.8 + context.random_max(4.0);
            context.schedule(
                delay,
                ExplosionTask::Lightning {
                    x,
                    y,
                    power,
                    length,
                },
            );
            i += 1;
        }
        if fire {
            let mut i = 0;
            while (i as f32) < Mathf::clamp_range(flammability / 4.0, 0.0, 30.0) {
                context.schedule(i as f32 / 2.0, ExplosionTask::Fireball { x, y });
                i += 1;
            }
        }
        let waves = if explosiveness <= 2.0 {
            0
        } else {
            ((explosiveness / 11.0) as i32).clamp(1, 25)
        };
        let damage_per_wave = explosiveness / 2.0;
        for wave in 0..waves {
            context.schedule(
                wave as f32 * 2.0,
                ExplosionTask::Wave {
                    x,
                    y,
                    radius,
                    explosiveness,
                    damage: damage_per_wave,
                    wave,
                    waves,
                    ignore_team,
                },
            );
        }
    }
    if explosiveness > 15.0 {
        context.effect("shockwave", x, y, 0.0);
    }
    if explosiveness > 30.0 {
        context.effect("bigShockwave", x, y, 0.0);
    }
    let shake = (explosiveness / 4.0 + base_shake).min(9.0);
    context.shake(x, y, shake, shake);
    context.effect(explosion_fx, x, y, radius / 8.0);
}
