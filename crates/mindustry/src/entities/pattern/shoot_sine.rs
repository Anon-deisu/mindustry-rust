// Source: core/src/mindustry/entities/pattern/ShootSine.java
use super::{ShootPattern, Shot, ShotHandler, TryShotHandler};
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
        total_shots: i32,
        random: &mut Rand,
        handler: &mut TryShotHandler<'_, E>,
        _increment: Option<&mut dyn FnMut()>,
    ) -> Result<(), E> {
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
            )?;
        }
        Ok(())
    }
}
