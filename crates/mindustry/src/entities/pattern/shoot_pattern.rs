// Source: core/src/mindustry/entities/pattern/ShootPattern.java
use super::{
    ShootAlternate, ShootBarrel, ShootHelix, ShootMulti, ShootSine, ShootSpread, ShootSummon,
};
use crate::arc::math::Rand;
use crate::entities::mover::Mover;

#[derive(Clone)]
pub struct Shot {
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub delay: f32,
    pub mover: Option<Mover>,
}
impl Shot {
    pub fn new(x: f32, y: f32, rotation: f32, delay: f32) -> Self {
        Self {
            x,
            y,
            rotation,
            delay,
            mover: None,
        }
    }
}

/// The RNG is passed through callbacks to retain nested ShootMulti draw order.
pub type ShotHandler<'a> = dyn FnMut(Shot, &mut Rand) + 'a;
pub type TryShotHandler<'a, E> = dyn FnMut(Shot, &mut Rand) -> Result<(), E> + 'a;

#[derive(Clone, Debug)]
pub struct ShootPattern {
    pub shots: i32,
    pub first_shot_delay: f32,
    pub shot_delay: f32,
}
impl Default for ShootPattern {
    fn default() -> Self {
        Self {
            shots: 1,
            first_shot_delay: 0.0,
            shot_delay: 0.0,
        }
    }
}
impl ShootPattern {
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
        for i in 0..self.shots {
            handler(
                Shot::new(
                    0.0,
                    0.0,
                    0.0,
                    self.first_shot_delay + self.shot_delay * i as f32,
                ),
                random,
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub enum Pattern {
    Single(ShootPattern),
    Alternate(ShootAlternate),
    Barrel(ShootBarrel),
    Helix(ShootHelix),
    Multi(ShootMulti),
    Sine(ShootSine),
    Spread(ShootSpread),
    Summon(ShootSummon),
}
impl Default for Pattern {
    fn default() -> Self {
        Self::Single(ShootPattern::default())
    }
}
impl Pattern {
    pub fn base(&self) -> &ShootPattern {
        match self {
            Self::Single(p) => p,
            Self::Alternate(p) => &p.base,
            Self::Barrel(p) => &p.base,
            Self::Helix(p) => &p.base,
            Self::Multi(p) => &p.base,
            Self::Sine(p) => &p.base,
            Self::Spread(p) => &p.base,
            Self::Summon(p) => &p.base,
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
        increment: Option<&mut dyn FnMut()>,
    ) -> Result<(), E> {
        match self {
            Self::Single(p) => p.try_shoot(total_shots, random, handler, increment),
            Self::Alternate(p) => p.try_shoot(total_shots, random, handler, increment),
            Self::Barrel(p) => p.try_shoot(total_shots, random, handler, increment),
            Self::Helix(p) => p.try_shoot(total_shots, random, handler, increment),
            Self::Multi(p) => p.try_shoot(total_shots, random, handler, increment),
            Self::Sine(p) => p.try_shoot(total_shots, random, handler, increment),
            Self::Spread(p) => p.try_shoot(total_shots, random, handler, increment),
            Self::Summon(p) => p.try_shoot(total_shots, random, handler, increment),
        }
    }
    pub fn flip(&mut self) {
        match self {
            Self::Alternate(p) => p.flip(),
            Self::Barrel(p) => p.flip(),
            Self::Multi(p) => p.flip(),
            Self::Single(_)
            | Self::Helix(_)
            | Self::Sine(_)
            | Self::Spread(_)
            | Self::Summon(_) => {}
        }
    }
}
