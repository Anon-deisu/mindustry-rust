// Source: core/src/mindustry/entities/abilities/RepairFieldAbility.java
// Source: core/src/mindustry/entities/comp/HealthComp.java (damaged)
use std::cell::Cell;
use super::{AbilityData, AbilityUnit, AbilityWorld};
use crate::arc::math::Mathf;

#[derive(Clone, Debug)]
pub struct RepairFieldAbility {
    pub base: AbilityData,
    pub amount: f32,
    pub reload: f32,
    pub range: f32,
    pub heal_percent: f32,
    pub heal_effect: String,
    pub active_effect: String,
    pub sound: String,
    pub sound_volume: f32,
    pub parentize_effects: bool,
    pub same_type_heal_mult: f32,
    pub max_targets: i32,
    pub smart_heal: bool,
    pub smart_heal_percent: f32,
    pub smart_heal_strength: f32,
    pub smart_downtime: f32,
    pub smart_interval: f32,
    pub rand_desync: f32,
    pub heal_timer: Cell<f32>,
    pub down_timer: Cell<f32>,
    pub health_missing: Cell<f32>,
    pub sum_max_health: Cell<f32>,
    pub sum_type_mult: Cell<f32>,
    pub health_change: Cell<f32>,
    pub has_healed: Cell<bool>,
    pub heal_now: Cell<bool>,
}
impl Default for RepairFieldAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            amount: 1.0,
            reload: 100.0,
            range: 60.0,
            heal_percent: 0.0,
            heal_effect: "heal".into(),
            active_effect: "healWaveDynamic".into(),
            sound: "healWave".into(),
            sound_volume: 0.5,
            parentize_effects: false,
            same_type_heal_mult: 1.0,
            max_targets: -1,
            smart_heal: false,
            smart_heal_percent: 0.0,
            smart_heal_strength: 1.0,
            smart_downtime: 60.0 * 8.0,
            smart_interval: 20.0,
            rand_desync: -1.0,
            heal_timer: 0.0.into(),
            down_timer: 0.0.into(),
            health_missing: 0.0.into(),
            sum_max_health: 0.0.into(),
            sum_type_mult: 0.0.into(),
            health_change: 0.0.into(),
            has_healed: false.into(),
            heal_now: false.into(),
        }
    }
}
impl RepairFieldAbility {
    pub fn new(amount: f32, reload: f32, range: f32) -> Self {
        Self {
            amount,
            reload,
            range,
            ..Self::default()
        }
    }
    pub fn with_percent(amount: f32, reload: f32, range: f32, heal_percent: f32) -> Self {
        Self {
            amount,
            reload,
            range,
            heal_percent,
            ..Self::default()
        }
    }
    pub fn update<W: AbilityWorld>(
        &self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) {
        self.heal_timer.set(self.heal_timer.get() + (delta));
        self.down_timer.set(if self.smart_heal
            && self.health_change.get() >= self.health_missing.get()
            && self.health_missing.get() > 0.0
        {
            self.down_timer.get() + delta
        } else {
            0.0
        });
        if self.heal_timer.get() >= self.reload {
            let mut targets = Vec::with_capacity(50);
            self.has_healed.set(false);
            self.heal_now.set(false);
            self.health_change.set(self.health_missing.get());
            self.health_missing.set(0.0);
            self.sum_max_health.set(0.0);
            self.sum_type_mult.set(0.0);
            let limit = self.max_targets >= 0;
            let percent = self.heal_percent / 100.0;
            let (x, y) = unit.position();
            for other in world.nearby_allied(unit, unit.team(), x, y, self.range) {
                if limit && targets.len() as i32 >= self.max_targets + 2 {
                    continue;
                }
                if other.health < other.max_health - 0.001 {
                    if self.smart_heal {
                        self.health_missing.set(self.health_missing.get() + (other.max_health - other.health));
                        self.sum_max_health.set(self.sum_max_health.get() + (other.max_health));
                        self.sum_type_mult.set(self.sum_type_mult.get() + (if unit.unit_type() == other.unit_type {
                            self.same_type_heal_mult
                        } else {
                            1.0
                        }));
                        if other.health / other.max_health < self.smart_heal_percent {
                            self.heal_now.set(true);
                        }
                    }
                    targets.push(other);
                }
            }
            let count = targets.len();
            let ratio =
                self.amount + percent * self.sum_max_health.get() * (self.sum_type_mult.get() / count as f32);
            let divisor = if limit {
                self.max_targets as f32
            } else {
                count as f32
            };
            let required = (self.health_missing.get() * 0.7 + self.health_missing.get() / divisor * 0.3)
                / self.smart_heal_strength
                / ratio;
            if required >= 1.0
                || !self.smart_heal
                || self.heal_now.get()
                || self.down_timer.get() >= self.smart_downtime
            {
                if limit {
                    let penalize_same = self.same_type_heal_mult < 1.0;
                    targets.sort_by(|a, b| {
                        let priority = |target: &super::ability::AbilityTarget| {
                            Mathf::dst2(target.x, target.y, x, y)
                                + if penalize_same && target.unit_type == unit.unit_type() {
                                    6400.0
                                } else {
                                    0.0
                                }
                        };
                        priority(a).total_cmp(&priority(b))
                    });
                }
                let length = if limit {
                    count.min(self.max_targets as usize)
                } else {
                    count
                };
                for other in &targets[..length] {
                    if other.health < other.max_health - 0.001 {
                        let mult = if unit.unit_type() == other.unit_type {
                            self.same_type_heal_mult
                        } else {
                            1.0
                        };
                        let amount = (self.amount + percent * other.max_health) * mult;
                        if other.reference == unit.unit_ref() {
                            unit.heal(amount);
                        } else {
                            world.heal_unit(&other.reference, amount);
                        }
                        world.effect(
                            unit,
                            &self.heal_effect,
                            other.x,
                            other.y,
                            0.0,
                            if self.parentize_effects {
                                Some(other.reference.clone())
                            } else {
                                None
                            },
                        );
                        self.has_healed.set(true);
                    }
                }
                if self.has_healed.get() {
                    self.heal_timer.set(0.0);
                    world.effect(unit, &self.active_effect, x, y, self.range, None);
                    let pitch = 1.0 + world.random_signed(0.1);
                    world.sound(&self.sound, x, y, pitch, self.sound_volume);
                }
            } else if self.smart_heal && count > 0 {
                self.heal_timer.set(if self.reload >= 2.0 * self.smart_interval {
                    self.reload - self.smart_interval
                } else {
                    self.smart_interval
                });
            } else if self.rand_desync > 0.0 {
                self.heal_timer.set(world.random_max(self.rand_desync) * self.reload);
            } else {
                self.heal_timer.set(0.0);
            }
        }
    }
}
