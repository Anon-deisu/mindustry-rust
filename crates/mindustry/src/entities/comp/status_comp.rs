// Source: core/src/mindustry/entities/comp/StatusComp.java
use super::unit_comp::{Unit, UnitEvent};
use crate::{
    arc::{math::Vec2, util::time::DelayQueue},
    core::runtime_context::UnitFrameContext,
    entities::{comp::ParentTransform, effect::EffectData, simulation_timers::SimulationTask, units::StatusEntryRef},
    type_::{StatusEffect, StatusEffectRef, StatusEffectStore, UnitType},
};

impl Unit {
    pub fn has_effect(&self, effect: &StatusEffectRef) -> bool { self.applied.contains(&effect.id()) }
    pub fn is_boss(&self, boss: &StatusEffectRef) -> bool { self.has_effect(boss) }
    pub fn get_duration(&self, effect: &StatusEffectRef) -> f32 {
        self.statuses.iter().find(|entry| entry.borrow().effect.as_ref() == Some(effect))
            .map_or(0.0, |entry| entry.borrow().time)
    }
    pub fn clear_statuses(&mut self) {
        for entry in &self.statuses {
            self.events.push(UnitEvent::StatusRemoved { unit: self.id, effect: entry.borrow().effect.as_ref().unwrap().id() });
        }
        // Source clearStatuses does not free entries or clear applied bits.
        self.statuses.clear();
    }
    pub fn unapply(&mut self, effect: &StatusEffectRef) {
        let mut index = 0;
        while index < self.statuses.len() {
            if self.statuses[index].borrow().effect.as_ref() == Some(effect) {
                self.events.push(UnitEvent::StatusRemoved { unit: self.id, effect: effect.id() });
                self.statuses[index].free();
                self.statuses.remove(index);
            } else { index += 1; }
        }
        // Applied bits are rebuilt by StatusComp.update, not unapply.
    }
    pub fn apply_dynamic_status(
        &mut self, dynamic: &StatusEffectRef, statuses: &StatusEffectStore, _def: &UnitType,
        timers: &DelayQueue<SimulationTask>, frame: &mut UnitFrameContext<'_, '_>,
    ) -> StatusEntryRef {
        if self.has_effect(dynamic) {
            if let Some(entry) = self.statuses.iter().find(|entry| statuses.resolve(entry.borrow().effect.as_ref().unwrap()).dynamic) {
                return entry.clone();
            }
        }
        let entry = StatusEntryRef::obtain();
        entry.borrow_mut().set(dynamic.clone(), f32::INFINITY);
        self.statuses.push(entry.clone());
        self.applied.insert(dynamic.id());
        emit_status_applied(statuses.resolve(dynamic), self, false, timers, frame);
        entry
    }
}

pub(crate) fn emit_status_applied(
    effect: &StatusEffect, unit: &Unit, extend: bool,
    timers: &DelayQueue<SimulationTask>, frame: &mut UnitFrameContext<'_, '_>,
) {
    if !extend || effect.apply_extend {
        frame.emit_effect_data_with_parent(
            timers, &effect.apply_effect, unit.x, unit.y, 0.0, effect.apply_color,
            effect.parentize_apply_effect.then(|| std::rc::Rc::new(unit.unit_ref()) as EffectData),
            effect.parentize_apply_effect.then_some(unit.id),
            |_| Some(ParentTransform {
                position: Vec2::new(unit.x, unit.y), rotation: Some(unit.rotation),
            }),
        );
    }
}
