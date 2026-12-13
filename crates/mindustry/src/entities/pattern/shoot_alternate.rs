// Source: core/src/mindustry/entities/pattern/ShootAlternate.java
use super::{ShootPattern, Shot, ShotHandler};
use crate::arc::math::Rand;

#[derive(Clone, Debug)]
pub struct ShootAlternate {
    pub base: ShootPattern,
    pub barrels: i32,
    pub spread: f32,
    pub barrel_offset: i32,
    pub mirror: bool,
}
impl Default for ShootAlternate {
    fn default() -> Self {
        Self {
            base: ShootPattern::default(),
            barrels: 2,
            spread: 5.0,
            barrel_offset: 0,
            mirror: false,
        }
    }
}
impl ShootAlternate {
    pub fn new(spread: f32) -> Self {
        Self {
            spread,
            ..Self::default()
        }
    }
    pub fn flip(&mut self) {
        self.mirror = !self.mirror;
    }
    pub fn shoot(
        &self,
        total_shots: i32,
        random: &mut Rand,
        handler: &mut ShotHandler<'_>,
        mut increment: Option<&mut dyn FnMut()>,
    ) {
        for i in 0..self.base.shots {
            let index = (total_shots.wrapping_add(i).wrapping_add(self.barrel_offset)
                % self.barrels) as f32
                - (self.barrels - 1) as f32 / 2.0;
            handler(
                Shot::new(
                    index * self.spread * if self.mirror { -1.0 } else { 1.0 },
                    0.0,
                    0.0,
                    self.base.first_shot_delay + self.base.shot_delay * i as f32,
                ),
                random,
            );
            if let Some(increment) = increment.as_deref_mut() {
                increment();
            }
        }
    }
}
