// Source: core/src/mindustry/entities/abilities/RegenAbility.java
use super::{AbilityData, AbilityUnit};

#[derive(Clone, Debug, Default)]
pub struct RegenAbility {
    pub base: AbilityData,
    pub percent_amount: f32,
    pub amount: f32,
}
impl RegenAbility {
    pub fn update(&self, unit: &mut impl AbilityUnit, delta: f32) {
        unit.heal((unit.max_health() * self.percent_amount / 100.0 + self.amount) * delta);
    }
}
