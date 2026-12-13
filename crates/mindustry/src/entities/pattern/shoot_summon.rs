// Source: core/src/mindustry/entities/pattern/ShootSummon.java
use super::{ShootPattern, Shot, ShotHandler};
use crate::arc::math::{Rand, Vec2};

#[derive(Clone, Debug, Default)]
pub struct ShootSummon {
    pub base: ShootPattern,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub spread: f32,
}
impl ShootSummon {
    pub fn new(x: f32, y: f32, radius: f32, spread: f32) -> Self {
        Self {
            x,
            y,
            radius,
            spread,
            ..Self::default()
        }
    }
    pub fn shoot(
        &self,
        _total_shots: i32,
        random: &mut Rand,
        handler: &mut ShotHandler<'_>,
        _increment: Option<&mut dyn FnMut()>,
    ) {
        for i in 0..self.base.shots {
            let angle = random.random_max(360.0);
            let length = random.random_max(self.radius);
            let mut offset = Vec2::new(0.0, 0.0);
            offset.trns(angle, length);
            let rotation = random.range(self.spread);
            handler(
                Shot::new(
                    self.x + offset.x,
                    self.y + offset.y,
                    rotation,
                    self.base.first_shot_delay + self.base.shot_delay * i as f32,
                ),
                random,
            );
        }
    }
}
