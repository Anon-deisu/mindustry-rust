// Source: core/src/mindustry/entities/pattern/ShootHelix.java
use super::{ShootPattern, Shot, ShotHandler, TryShotHandler};
use crate::arc::math::{Mathf, Rand};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct ShootHelix {
    pub base: ShootPattern,
    pub scl: f32,
    pub mag: f32,
    pub offset: f32,
}
impl Default for ShootHelix {
    fn default() -> Self {
        Self {
            base: ShootPattern::default(),
            scl: 2.0,
            mag: 1.5,
            offset: Mathf::PI * 1.25,
        }
    }
}
impl ShootHelix {
    pub fn with_offset(scl: f32, mag: f32, offset: f32) -> Self {
        Self {
            offset,
            ..Self::new(scl, mag)
        }
    }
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
        _total_shots: i32,
        random: &mut Rand,
        handler: &mut TryShotHandler<'_, E>,
        _increment: Option<&mut dyn FnMut()>,
    ) -> Result<(), E> {
        for i in 0..self.base.shots {
            for sign in [-1.0, 1.0] {
                let (scl, mag, offset) = (self.scl, self.mag, self.offset);
                let mut shot = Shot::new(
                    0.0,
                    0.0,
                    0.0,
                    self.base.first_shot_delay + self.base.shot_delay * i as f32,
                );
                shot.mover = Some(Rc::new(move |bullet, delta| {
                    bullet.move_relative(
                        0.0,
                        Mathf::sin_scaled(bullet.time() + offset, scl, mag * sign),
                        delta,
                    );
                }));
                handler(shot, random)?;
            }
        }
        Ok(())
    }
}
