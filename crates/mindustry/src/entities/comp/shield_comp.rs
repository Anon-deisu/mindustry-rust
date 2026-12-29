// Source: core/src/mindustry/entities/comp/ShieldComp.java
use super::{HealthComp, HealthEvent};
use crate::arc::math::Mathf;

#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct ShieldDamage {
    pub health_event: HealthEvent,
    check_shield_break: bool,
}
impl ShieldDamage {
    /// rawDamage reads shield *after* the synchronous kill callback.
    pub fn shield_broken(self, shield: &ShieldComp) -> bool {
        self.check_shield_break && shield.shield <= 0.0001
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ShieldComp {
    pub shield: f32,
    pub armor: f32,
    pub shield_alpha: f32,
}
impl ShieldComp {
    pub fn update(&mut self, delta: f32) {
        self.shield_alpha -= delta / 15.0;
        if self.shield_alpha < 0.0 {
            self.shield_alpha = 0.0;
        }
    }
    pub fn damage(
        &mut self,
        health: &mut HealthComp,
        amount: f32,
        armor_override: f32,
        health_multiplier: f32,
        rule_unit_health: f32,
        killable: bool,
    ) -> ShieldDamage {
        let armor = if armor_override >= 0.0 {
            armor_override
        } else {
            self.armor
        };
        self.raw_damage(
            health,
            super::super::damage::apply_armor(amount, armor) / health_multiplier / rule_unit_health,
            killable,
        )
    }
    pub fn damage_pierce(
        &mut self,
        health: &mut HealthComp,
        amount: f32,
        health_multiplier: f32,
        rule_unit_health: f32,
        killable: bool,
        with_effect: bool,
    ) -> ShieldDamage {
        let previous = health.hit_time;
        let result = self.raw_damage(
            health,
            amount / health_multiplier / rule_unit_health,
            killable,
        );
        if !with_effect {
            health.hit_time = previous;
        }
        result
    }
    pub fn damage_armor_mult(
        &mut self,
        health: &mut HealthComp,
        amount: f32,
        armor_mult: f32,
        armor_override: f32,
        health_multiplier: f32,
        rule_unit_health: f32,
        killable: bool,
        with_effect: bool,
    ) -> ShieldDamage {
        let previous = health.hit_time;
        let armor = if armor_override >= 0.0 {
            armor_override * armor_mult
        } else {
            self.armor * armor_mult
        };
        let result = self.raw_damage(
            health,
            super::super::damage::apply_armor(amount, armor) / health_multiplier / rule_unit_health,
            killable,
        );
        if !with_effect {
            health.hit_time = previous;
        }
        result
    }
    pub fn raw_damage(
        &mut self,
        health: &mut HealthComp,
        mut amount: f32,
        killable: bool,
    ) -> ShieldDamage {
        let had_shields = self.shield > 0.0001;
        if health.health.is_nan() {
            health.health = 0.0;
        }
        if had_shields {
            self.shield_alpha = 1.0;
        }
        let shield_damage = Mathf::min(Mathf::max_zero(self.shield), amount);
        self.shield -= shield_damage;
        health.hit_time = 1.0;
        amount -= shield_damage;
        let mut result = ShieldDamage {
            health_event: HealthEvent::Unchanged,
            check_shield_break: false,
        };
        if amount > 0.0 && killable {
            health.health -= amount;
            if health.health <= 0.0 && !health.dead {
                result.health_event = HealthEvent::Killed;
            }
            result.check_shield_break = had_shields;
        }
        result
    }
}
