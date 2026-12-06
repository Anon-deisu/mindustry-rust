// Source: core/src/mindustry/entities/abilities/ShieldRegenFieldAbility.java
use std::cell::Cell;
use super::{AbilityData, AbilityUnit, AbilityWorld};

#[derive(Clone, Debug)]
pub struct ShieldRegenFieldAbility {
    pub base: AbilityData,
    pub amount: f32,
    pub max: f32,
    pub reload: f32,
    pub range: f32,
    pub apply_effect: String,
    pub active_effect: String,
    pub sound: String,
    pub sound_volume: f32,
    pub parentize_effects: bool,
    pub timer: Cell<f32>,
    pub applied: Cell<bool>,
}
impl Default for ShieldRegenFieldAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            amount: 1.0,
            max: 100.0,
            reload: 100.0,
            range: 60.0,
            apply_effect: "shieldApply".into(),
            active_effect: "shieldWave".into(),
            sound: "shieldWave".into(),
            sound_volume: 0.7,
            parentize_effects: false,
            timer: 0.0.into(),
            applied: false.into(),
        }
    }
}
impl ShieldRegenFieldAbility {
    pub fn new(amount: f32, max: f32, reload: f32, range: f32) -> Self {
        Self {
            amount,
            max,
            reload,
            range,
            ..Self::default()
        }
    }
    pub fn update<W: AbilityWorld>(
        &self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) {
        self.timer.set(self.timer.get() + (delta));
        if self.timer.get() >= self.reload {
            self.applied.set(false);
            let (x, y) = unit.position();
            for other in world.nearby_allied(unit, unit.team(), x, y, self.range) {
                if other.shield < self.max {
                    let shield = (other.shield + self.amount).min(self.max);
                    if other.reference == unit.unit_ref() {
                        unit.set_shield(shield);
                        unit.set_shield_alpha(1.0);
                    } else {
                        world.set_unit_shield(&other.reference, shield, 1.0);
                    }
                    world.colored_effect(
                        unit,
                        &self.apply_effect,
                        other.x,
                        other.y,
                        0.0,
                        other.shield_color,
                        if self.parentize_effects {
                            Some(other.reference.clone())
                        } else {
                            None
                        },
                        None,
                    );
                    self.applied.set(true);
                }
            }
            if self.applied.get() {
                world.colored_effect(
                    unit,
                    &self.active_effect,
                    x,
                    y,
                    0.0,
                    world.unit_shield_color(unit),
                    None,
                    None,
                );
                let pitch = 1.0 + world.random_signed(0.1);
                world.sound(&self.sound, x, y, pitch, self.sound_volume);
            }
            self.timer.set(0.0);
        }
    }
}
