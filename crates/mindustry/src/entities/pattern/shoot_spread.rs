// Source: core/src/mindustry/entities/pattern/ShootSpread.java
use super::{ShootPattern, Shot, ShotHandler, TryShotHandler};
use crate::arc::math::Rand;

#[derive(Clone, Debug)]
pub struct ShootSpread {
    pub base: ShootPattern,
    pub spread: f32,
}
impl Default for ShootSpread {
    fn default() -> Self {
        Self {
            base: ShootPattern::default(),
            spread: 5.0,
        }
    }
}
impl ShootSpread {
    pub fn new(shots: i32, spread: f32) -> Self {
        Self {
            base: ShootPattern {
                shots,
                ..ShootPattern::default()
            },
            spread,
        }
    }
    pub fn circle(points: i32) -> Self {
        Self::new(points, 360.0 / points as f32)
    }
    pub fn shoot(
        &self,
        total_shots: i32,
        random: &mut Rand,
        handler: &mut ShotHandler<'_>,
        increment: Option<&mut dyn FnMut()>,
    ) {
        match self.try_shoot(
            total_shots,
            random,
            &mut |shot, random| {
                handler(shot, random);
                Ok::<(), std::convert::Infallible>(())
            },
            increment,
        ) {
            Ok(()) => (),
            Err(never) => match never {},
        }
    }
    pub fn try_shoot<E>(
        &self,
        _total_shots: i32,
        random: &mut Rand,
        handler: &mut TryShotHandler<'_, E>,
        _increment: Option<&mut dyn FnMut()>,
    ) -> Result<(), E> {
        for i in 0..self.base.shots {
            let angle = i as f32 * self.spread - (self.base.shots - 1) as f32 * self.spread / 2.0;
            handler(
                Shot::new(
                    0.0,
                    0.0,
                    angle,
                    self.base.first_shot_delay + self.base.shot_delay * i as f32,
                ),
                random,
            )?;
        }
        Ok(())
    }
}
