// Source: core/src/mindustry/entities/Mover.java
use std::rc::Rc;

/// The movement operations exposed by a live bullet to a shooting pattern.
pub trait MovingBullet {
    fn time(&self) -> f32;
    fn move_relative(&mut self, x: f32, y: f32, delta: f32);
}

pub type Mover = Rc<dyn Fn(&mut dyn MovingBullet, f32)>;
