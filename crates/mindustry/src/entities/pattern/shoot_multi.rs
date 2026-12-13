// Source: core/src/mindustry/entities/pattern/ShootMulti.java
use super::{Pattern, Shot, ShotHandler, ShootPattern};
use crate::arc::math::Rand;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct ShootMulti {
    pub base: ShootPattern,
    pub source: Box<Pattern>,
    pub dest: Vec<Pattern>,
}
impl ShootMulti {
    pub fn new(source: Pattern, dest: Vec<Pattern>) -> Self {
        Self {
            base: ShootPattern::default(),
            source: Box::new(source),
            dest,
        }
    }
    pub fn flip(&mut self) {
        self.source.flip();
        for pattern in &mut self.dest {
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
        self.source.shoot(
            total_shots,
            random,
            &mut |source, random| {
                for pattern in &self.dest {
                    pattern.shoot(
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
                            handler(shot, random);
                        },
                        None,
                    );
                }
            },
            increment,
        );
    }
}
