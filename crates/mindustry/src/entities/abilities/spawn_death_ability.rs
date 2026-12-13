// Source: core/src/mindustry/entities/abilities/SpawnDeathAbility.java
use super::{AbilityData, AbilityUnit};
use crate::{
    TeamId,
    entities::UnitRef,
    ctype::ContentRef,
    arc::math::{Mathf, Vec2},
};

pub trait SpawnDeathWorld {
    fn is_client(&self) -> bool;
    fn random_int_max(&mut self, max: i32) -> i32;
    fn random_max(&mut self, max: f32) -> f32;
    fn random_signed(&mut self, amount: f32) -> f32;
    fn spawn_unit(
        &mut self,
        unit_type: &ContentRef,
        team: TeamId,
        x: f32,
        y: f32,
    ) -> std::io::Result<UnitRef>;
    fn set_unit_rotation(&mut self, unit: &UnitRef, rotation: f32);
}

#[derive(Clone, Debug)]
pub struct SpawnDeathAbility {
    pub base: AbilityData,
    pub unit: Option<ContentRef>,
    pub amount: i32,
    pub rand_amount: i32,
    pub spread: f32,
    pub face_outwards: bool,
}
impl Default for SpawnDeathAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            unit: None,
            amount: 1,
            rand_amount: 0,
            spread: 8.0,
            face_outwards: true,
        }
    }
}
impl SpawnDeathAbility {
    pub fn new(unit: ContentRef, amount: i32, spread: f32) -> Self {
        Self {
            unit: Some(unit),
            amount,
            spread,
            ..Self::default()
        }
    }
    pub fn death(
        &self,
        unit: &impl AbilityUnit,
        world: &mut impl SpawnDeathWorld,
    ) -> std::io::Result<()> {
        if !world.is_client() {
            let count = self
                .amount
                .wrapping_add(world.random_int_max(self.rand_amount));
            for _ in 0..count {
                let length = world.random_max(self.spread);
                let angle = world.random_max(Mathf::PI2);
                let offset = Vec2::new(Mathf::cos(angle) * length, Mathf::sin(angle) * length);
                let (x, y) = unit.position();
                let spawned = world.spawn_unit(
                    self.unit.as_ref().unwrap(),
                    unit.team(),
                    x + offset.x,
                    y + offset.y,
                )?;
                let rotation = if self.face_outwards {
                    offset.angle()
                } else {
                    unit.rotation() + world.random_signed(5.0)
                };
                world.set_unit_rotation(&spawned, rotation);
            }
        }
        Ok(())
    }
}
