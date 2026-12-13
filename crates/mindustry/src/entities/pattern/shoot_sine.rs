// Source: core/src/mindustry/entities/pattern/ShootSine.java
use super::{ShootPattern, Shot, ShotHandler};
use crate::arc::math::{Mathf, Rand};

#[derive(Clone, Debug)]
pub struct ShootSine {
    pub base: ShootPattern,
    pub scl: f32,
    pub mag: f32,
}
impl Default for ShootSine {
    fn default() -> Self {
        Self {
            base: ShootPattern::default(),
            scl: 4.0,
            mag: 20.0,
        }
    }
}
impl ShootSine {
    pub fn new(scl: f32, mag: f32) -> Self {
        Self {
            scl,
            mag,
            ..Self::default()
        }
    }
    pub fn shoot(
        &self,
        total_shots: i32,
        random: &mut Rand,
        handler: &mut ShotHandler<'_>,
        _increment: Option<&mut dyn FnMut()>,
    ) {
        for i in 0..self.base.shots {
            let angle = Mathf::sin_scaled(i.wrapping_add(total_shots) as f32, self.scl, self.mag);
            handler(
                Shot::new(
                    0.0,
                    0.0,
                    angle,
                    self.base.first_shot_delay + self.base.shot_delay * i as f32,
                ),
                random,
            );
        }
    }
}
