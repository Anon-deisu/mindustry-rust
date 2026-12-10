// Source: core/src/mindustry/entities/abilities/LiquidRegenAbility.java
// Source: core/src/mindustry/entities/comp/HealthComp.java (damaged)
use super::{AbilityData, AbilityUnit, AbilityWorld};
use crate::{
    ctype::ContentRef,
    arc::math::{Mathf, Vec2},
};

#[derive(Clone, Debug)]
pub struct LiquidRegenAbility {
    pub base: AbilityData,
    pub liquid: Option<ContentRef>,
    pub slurp_speed: f32,
    pub regen_per_slurp: f32,
    pub slurp_effect_chance: f32,
    pub slurp_effect: String,
}
impl Default for LiquidRegenAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            liquid: None,
            slurp_speed: 5.0,
            regen_per_slurp: 6.0,
            slurp_effect_chance: 0.4,
            slurp_effect: "heal".into(),
        }
    }
}
impl LiquidRegenAbility {
    pub fn update<W: AbilityWorld>(&self, unit: &mut W::Unit, world: &mut W, delta: f32) {
        if unit.health() < unit.max_health() - 0.001 && !unit.is_flying() {
            let mut healed = false;
            let (tx, ty) = unit.tile_position();
            let rad = ((unit.hit_size() / 8.0 * 0.6) as i32).max(1);
            for x in -rad..=rad {
                for y in -rad..=rad {
                    if x * x + y * y <= rad * rad {
                        if let Some(tile) = world.tile(tx + x, ty + y) {
                            if let Some((liquid, amount)) = world.puddle(tile) {
                                if Some(&liquid) == self.liquid.as_ref() {
                                    let taken = amount.min(self.slurp_speed * delta);
                                    world.remove_puddle_liquid(tile, taken);
                                    unit.heal(taken * self.regen_per_slurp);
                                    healed = true;
                                }
                            }
                        }
                    }
                }
            }
            if healed && world.chance_delta(self.slurp_effect_chance as f64, delta) {
                let length = world.random_max(unit.hit_size() / 2.0);
                let mut offset = Vec2::default();
                let angle = world.random_range(0.0, Mathf::PI2);
                offset.set(Mathf::cos(angle) * length, Mathf::sin(angle) * length);
                let (x, y) = unit.position();
                world.effect(
                    unit,
                    &self.slurp_effect,
                    x + offset.x,
                    y + offset.y,
                    unit.rotation(),
                    Some(unit.unit_ref()),
                );
            }
        }
    }
}
