// Source: core/src/mindustry/entities/pattern/ShootMulti.java
use super::{Pattern, ShootPattern, Shot, ShotHandler, TryShotHandler};
use crate::arc::math::Rand;
use std::rc::Rc;

#[derive(Clone, Debug, Default)]
pub struct ShootMulti {
    pub base: ShootPattern,
    pub source: Option<super::PatternRef>,
    pub dest: super::PatternArray,
}
impl ShootMulti {
    pub fn new(source: Pattern, dest: Vec<Pattern>) -> Self {
        Self {
            base: ShootPattern::default(),
            source: Some(source.into()),
            dest: dest.into(),
        }
    }
    pub fn flip(&mut self) {
        self.source = Some(self.source.as_ref().unwrap().source_copy_shallow());
        self.source.as_ref().unwrap().flip();
        self.dest = self.dest.source_copy_shallow();
        for i in 0..self.dest.len() {
            let pattern = self.dest.get(i).source_copy_shallow();
            self.dest.set(i, pattern.clone());
            pattern.flip();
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
        self.source.as_ref().unwrap().try_shoot(
            total_shots,
            random,
            &mut |source, random| {
                for pattern in self.dest.iter() {
                    pattern.try_shoot(
                        total_shots,
                        random,
                        &mut |dest, random| {
                            let mut shot = Shot::new(
                                source.x + dest.x,
                                source.y + dest.y,
                                source.rotation + dest.rotation,
                                source.delay + dest.delay,
                            );
                            shot.mover = match (source.mover.clone(), dest.mover) {
                                (None, None) => None,
                                (a, b) => Some(Rc::new(move |bullet, delta| {
                                    if let Some(a) = &a {
                                        a(bullet, delta);
                                    }
                                    if let Some(b) = &b {
                                        b(bullet, delta);
                                    }
                                })),
                            };
                            handler(shot, random)
                        },
                        None,
                    )?;
                }
                Ok(())
            },
            increment,
        )
    }
}
