// Source: core/src/mindustry/entities/part/EffectSpawnerPart.java
use super::{PartParams, PartProgress};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    graphics::{draw::DrawList, layer::Layer},
};
use std::cell::Cell;

#[derive(Clone, Debug)]
pub struct PartEffect {
    pub effect: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub color: Color,
}
pub struct PartEffectContext<'a> {
    pub time: f32,
    pub delta: f32,
    pub paused: bool,
    pub random: &'a mut Rand,
    pub events: &'a mut Vec<PartEffect>,
}
#[derive(Clone, Debug)]
pub struct EffectSpawnerPart {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation: f32,
    pub mirror: bool,
    pub effect_rot: f32,
    pub effect_rand_rot: f32,
    pub effect_interval: f32,
    pub effect_interval_from: f32,
    pub effect_chance: f32,
    pub effect: String,
    pub effect_color: Color,
    pub use_progress: bool,
    pub progress: PartProgress,
    pub debug_draw: bool,
    pub effect_interval_state: Cell<f32>,
}
impl Default for EffectSpawnerPart {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
            rotation: 0.0,
            mirror: false,
            effect_rot: 0.0,
            effect_rand_rot: 0.0,
            effect_interval: 0.0,
            effect_interval_from: 0.0,
            effect_chance: 0.1,
            effect: "sparkShoot".into(),
            effect_color: Color::WHITE,
            use_progress: true,
            progress: PartProgress::Warmup,
            debug_draw: false,
            effect_interval_state: Cell::new(0.0),
        }
    }
}
impl EffectSpawnerPart {
    pub fn draw(&self, p: &PartParams, d: &mut DrawList) {
        if self.debug_draw {
            for i in 0..if self.mirror { 2 } else { 1 } {
                let sign = if i == 0 { 1.0 } else { -1.0 };
                let rotation = p.rotation + self.rotation * sign;
                let cos = Mathf::cos_deg(p.rotation - 90.0);
                let sin = Mathf::sin_deg(p.rotation - 90.0);
                let (x, y) = (
                    p.x + self.x * sign * cos - self.y * sin,
                    p.y + self.x * sign * sin + self.y * cos,
                );
                let z = d.z;
                d.z = Layer::BUILD_BEAM;
                d.color = Color::new(1.0, 0.0, 0.0, 1.0);
                d.sprite("error", x, y, self.width, self.height, rotation - 90.0);
                d.color = Color::WHITE;
                d.z = z;
            }
        }
    }
    pub fn spawn_effects(&self, p: &PartParams, c: &mut PartEffectContext<'_>) {
        if c.paused {
            return;
        }
        let progress = self.progress.get_clamp(p, c.time, true);
        let interval = if self.effect_interval_from > 0.0 {
            self.effect_interval_from
                + (self.effect_interval - self.effect_interval_from) * progress
        } else {
            self.effect_interval
        };
        for i in 0..if self.mirror { 2 } else { 1 } {
            let emit = if interval > 0.0 {
                self.effect_interval_state
                    .set(self.effect_interval_state.get() + c.delta);
                self.effect_interval_state.get() >= interval
            } else {
                let chance = self.effect_chance * if self.use_progress { progress } else { 1.0 };
                (c.random.next_float() as f64) < chance as f64 * c.delta as f64
            };
            if emit {
                let sign = if i == 0 { 1.0 } else { -1.0 };
                let rotation = p.rotation + self.rotation * sign;
                let cos = Mathf::cos_deg(p.rotation - 90.0);
                let sin = Mathf::sin_deg(p.rotation - 90.0);
                let (mut x, mut y) = (
                    p.x + self.x * sign * cos - self.y * sin,
                    p.y + self.x * sign * sin + self.y * cos,
                );
                let rx = c.random.random(-self.height * 0.5, self.height * 0.5);
                let ry = c.random.random(-self.width * 0.5, self.width * 0.5);
                let cos = Mathf::cos_deg(rotation);
                let sin = Mathf::sin_deg(rotation);
                x += rx * cos - ry * sin;
                y += rx * sin + ry * cos;
                let random_rotation = c.random.random(-self.effect_rand_rot, self.effect_rand_rot);
                c.events.push(PartEffect {
                    effect: self.effect.clone(),
                    x,
                    y,
                    rotation: rotation + self.effect_rot * sign + random_rotation,
                    color: self.effect_color,
                });
                if interval > 0.0 {
                    self.effect_interval_state
                        .set(self.effect_interval_state.get() % interval);
                }
            }
        }
    }
}
