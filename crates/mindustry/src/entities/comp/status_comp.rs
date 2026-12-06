// Source: core/src/mindustry/entities/comp/StatusComp.java
use super::unit_comp::{Unit, UnitEvent};
use crate::{
    ContentId,
    arc::{math::Vec2, util::time::DelayQueue},
    core::runtime_context::UnitFrameContext,
    entities::{comp::ParentTransform, effect::EffectData, simulation_timers::SimulationTask, units::StatusEntryRef},
    type_::{StatusEffect, UnitType},
};

impl Unit {
    pub fn has_effect(&self, effect: ContentId) -> bool { self.applied.contains(&effect) }
    pub fn is_boss(&self, boss: ContentId) -> bool { self.has_effect(boss) }
    pub fn get_duration(&self, effect: ContentId) -> f32 {
        self.statuses.iter().find(|entry| entry.borrow().effect == effect)
            .map_or(0.0, |entry| entry.borrow().time)
    }
    pub fn clear_statuses(&mut self) {
        for entry in &self.statuses {
            self.events.push(UnitEvent::StatusRemoved { unit: self.id, effect: entry.borrow().effect });
        }
        // Source clearStatuses does not free entries or clear applied bits.
        self.statuses.clear();
    }
    pub fn unapply(&mut self, effect: ContentId) {
        let mut index = 0;
        while index < self.statuses.len() {
            if self.statuses[index].borrow().effect == effect {
                self.events.push(UnitEvent::StatusRemoved { unit: self.id, effect });
                self.statuses[index].free();
                self.statuses.remove(index);
            } else { index += 1; }
        }
        // Applied bits are rebuilt by StatusComp.update, not unapply.
    }
    pub fn apply_dynamic_status(
        &mut self, dynamic: ContentId, statuses: &[StatusEffect], _def: &UnitType,
        timers: &DelayQueue<SimulationTask>, frame: &mut UnitFrameContext<'_, '_>,
    ) -> StatusEntryRef {
        if self.has_effect(dynamic) {
            if let Some(entry) = self.statuses.iter().find(|entry| statuses[entry.borrow().effect as usize].dynamic) {
                return entry.clone();
            }
        }
        let entry = StatusEntryRef::obtain();
        entry.borrow_mut().set(dynamic, f32::INFINITY);
        self.statuses.push(entry.clone());
        self.applied.insert(dynamic);
        emit_status_applied(&statuses[dynamic as usize], self, false, timers, frame);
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
