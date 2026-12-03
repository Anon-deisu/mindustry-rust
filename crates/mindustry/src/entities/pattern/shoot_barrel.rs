// Source: core/src/mindustry/entities/pattern/ShootBarrel.java
use super::{ShootPattern, Shot, ShotHandler, TryShotHandler};
use crate::arc::math::Rand;

#[derive(Clone, Debug)]
pub struct ShootBarrel {
    pub base: ShootPattern,
    pub barrels: Vec<f32>,
    pub barrel_offset: i32,
}
impl Default for ShootBarrel {
    fn default() -> Self {
        Self {
            base: ShootPattern::default(),
            barrels: vec![0.0, 0.0, 0.0],
            barrel_offset: 0,
        }
    }
}
impl ShootBarrel {
    pub fn flip(&mut self) {
        for barrel in self.barrels.chunks_exact_mut(3) {
            barrel[0] *= -1.0;
            barrel[2] *= -1.0;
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
        mut increment: Option<&mut dyn FnMut()>,
    ) -> Result<(), E> {
        for i in 0..self.base.shots {
            let index = ((i.wrapping_add(total_shots).wrapping_add(self.barrel_offset)
                % (self.barrels.len() / 3) as i32)
                * 3) as usize;
            handler(
                Shot::new(
                    self.barrels[index],
                    self.barrels[index + 1],
                    self.barrels[index + 2],
                    self.base.first_shot_delay + self.base.shot_delay * i as f32,
                ),
                random,
            )?;
            if let Some(increment) = increment.as_deref_mut() {
                increment();
            }
        }
        Ok(())
    }
}
