// Source: core/src/mindustry/entities/abilities/StatusFieldAbility.java
use std::cell::Cell;
use super::{AbilityData, AbilityUnit, AbilityWorld};
use crate::{
    type_::StatusEffectRef,
    arc::{graphics::Color, math::Angles},
    entities::UnitRef,
    graphics::pal::Pal,
};

pub trait StatusFieldUnit: AbilityUnit {
    fn is_shooting(&self) -> bool;
}
pub trait StatusFieldWorld: AbilityWorld {
    /// The owner is passed separately because it is temporarily removed from the canonical unit map during its update.
    fn apply_status(
        &mut self,
        owner: &mut Self::Unit,
        target: &UnitRef,
        effect: &StatusEffectRef,
        duration: f32,
    ) -> std::io::Result<()>;
    fn status_position(&self, owner: &Self::Unit, target: &UnitRef) -> (f32, f32);
}

#[derive(Clone, Debug)]
pub struct StatusFieldAbility {
    pub base: AbilityData,
    pub effect: Option<StatusEffectRef>,
    pub duration: f32,
    pub reload: f32,
    pub range: f32,
    pub on_shoot: bool,
    pub apply_effect: String,
    pub active_effect: String,
    pub effect_x: f32,
    pub effect_y: f32,
    pub parentize_effects: bool,
    pub effect_size_param: bool,
    pub color: Color,
    pub timer: Cell<f32>,
}
impl Default for StatusFieldAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            effect: None,
            duration: 60.0,
            reload: 100.0,
            range: 20.0,
            on_shoot: false,
            apply_effect: "none".into(),
            active_effect: "overdriveWave".into(),
            effect_x: 0.0,
            effect_y: 0.0,
            parentize_effects: false,
            effect_size_param: true,
            color: Pal::ACCENT,
            timer: Cell::new(0.0),
        }
    }
}
impl StatusFieldAbility {
    pub fn new(effect: &StatusEffectRef, duration: f32, reload: f32, range: f32) -> Self {
        Self {
            effect: Some(effect.clone()),
            duration,
            reload,
            range,
            ..Self::default()
        }
    }
    pub fn update<W: StatusFieldWorld>(
        &self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) -> std::io::Result<()>
    where
        W::Unit: StatusFieldUnit,
    {
        self.timer.set(self.timer.get() + (delta));
        if self.timer.get() >= self.reload && (!self.on_shoot || unit.is_shooting()) {
            let (x, y) = unit.position();
            for other in world.nearby_allied(unit, unit.team(), x, y, self.range) {
                if let Some(effect) = self.effect.as_ref() {
                    world.apply_status(unit, &other.reference, effect, self.duration)?;
                }
                let (other_x, other_y) = world.status_position(unit, &other.reference);
                world.effect(
                    unit,
                    &self.apply_effect,
                    other_x,
                    other_y,
                    0.0,
                    if self.parentize_effects {
                        Some(other.reference.clone())
                    } else {
                        None
                    },
                );
            }
            let (x, y) = unit.position();
            let x = x + Angles::trnsx_xy(unit.rotation(), self.effect_y, self.effect_x);
            let y = y + Angles::trnsy_xy(unit.rotation(), self.effect_y, self.effect_x);
            world.colored_effect(
                unit,
                &self.active_effect,
                x,
                y,
                if self.effect_size_param {
                    self.range
                } else {
                    unit.rotation()
                },
                self.color,
                if self.parentize_effects {
                    Some(unit.unit_ref())
                } else {
                    None
                },
                None,
            );
            self.timer.set(0.0);
        }
        Ok(())
    }
}
