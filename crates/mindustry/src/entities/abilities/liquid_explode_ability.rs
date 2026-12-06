// Source: core/src/mindustry/entities/abilities/LiquidExplodeAbility.java
use super::{AbilityData, AbilityUnit, AbilityWorld};
use crate::{
    ctype::ContentRef,
    arc::{math::Mathf, util::noise::Simplex},
};

#[derive(Clone, Debug)]
pub struct LiquidExplodeAbility {
    pub base: AbilityData,
    pub liquid: Option<ContentRef>,
    pub amount: f32,
    pub rad_amount_scale: f32,
    pub rad_scale: f32,
    pub noise_mag: f32,
    pub noise_scl: f32,
}
impl LiquidExplodeAbility {
    pub fn new(water: ContentRef) -> Self {
        Self {
            base: AbilityData::default(),
            liquid: Some(water),
            amount: 120.0,
            rad_amount_scale: 5.0,
            rad_scale: 1.0,
            noise_mag: 6.5,
            noise_scl: 5.0,
        }
    }
}
impl LiquidExplodeAbility {
    pub fn death<W: AbilityWorld>(&self, unit: &mut W::Unit, world: &mut W) -> std::io::Result<()> {
        let (tx, ty) = unit.tile_position();
        let rad = ((unit.hit_size() / 8.0 * self.rad_scale) as i32).max(1);
        let real_noise = unit.hit_size() / self.noise_mag;
        for x in -rad..=rad {
            for y in -rad..=rad {
                if (x * x + y * y) as f32
                    <= (rad * rad) as f32
                        - Simplex::noise2d(
                            0,
                            2.0,
                            0.5,
                            (1.0f32 / self.noise_scl) as f64,
                            (x + tx) as f64,
                            (y + ty) as f64,
                        ) * real_noise
                            * real_noise
                {
                    let scaling = (1.0 - Mathf::dst(x as f32, y as f32, 0.0, 0.0) / rad as f32)
                        * self.rad_amount_scale;
                    if let Some(tile) = world.tile(tx + x, ty + y) {
                        world.deposit(unit, tile, self.liquid.as_ref().unwrap(), self.amount * scaling)?;
                    }
                }
            }
        }
        Ok(())
    }
}
