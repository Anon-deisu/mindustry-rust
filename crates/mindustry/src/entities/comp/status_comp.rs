// Source: core/src/mindustry/entities/comp/StatusComp.java
use super::unit_comp::{Unit, UnitEvent};
use crate::{
    ContentId, TeamId,
    arc::{
        graphics::Color,
        math::{Rand, Vec2},
        util::time::DelayQueue,
    },
    core::runtime_context::UnitFrameContext,
    entities::{
        comp::ParentTransform, effect::EffectData, simulation_timers::SimulationTask,
        units::StatusEntry,
    },
    type_::{StatusEffect, StatusTarget, UnitType},
};

impl Unit {
    pub fn has_effect(&self, effect: ContentId) -> bool {
        self.applied.contains(&effect)
    }
    pub fn is_boss(&self, boss: ContentId) -> bool {
        self.has_effect(boss)
    }
    /// Returns the live applied-status bit set, matching `StatusComp.statusBits()`.
    /// The set is rebuilt during status updates and is intentionally retained by
    /// explicit clear/unapply operations until the next update, like the source.
    pub fn status_bits(&self) -> &std::collections::HashSet<ContentId> {
        &self.applied
    }
    pub fn get_duration(&self, effect: ContentId) -> f32 {
        self.statuses
            .iter()
            .find(|e| e.effect == effect)
            .map_or(0.0, |e| e.time)
    }
    pub fn apply_status(
        &mut self,
        effect: ContentId,
        duration: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        wave_team: TeamId,
        random: &mut Rand,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        self.apply_status_duration(
            effect, duration, false, def, statuses, wave_team, random, timers, frame,
        );
    }
    pub fn set_duration(
        &mut self,
        effect: ContentId,
        duration: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        wave_team: TeamId,
        random: &mut Rand,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        self.apply_status_duration(
            effect, duration, true, def, statuses, wave_team, random, timers, frame,
        );
    }
    fn apply_status_duration(
        &mut self,
        effect: ContentId,
        duration: f32,
        shorten: bool,
        def: &UnitType,
        statuses: &[StatusEffect],
        wave_team: TeamId,
        random: &mut Rand,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if effect == crate::content::StatusEffects::NONE || def.immunities.contains(&effect) {
            return;
        }
        if shorten && duration == 0.0 {
            if self.has_effect(effect) {
                self.unapply(effect);
            }
            return;
        }
        let incoming = &statuses[effect as usize];
        // All teams reveal statuses in campaign, including reactive-only effects.
        if frame.state.is_campaign() {
            incoming.unlock(&mut crate::ctype::RuntimeUnlockContext {
                state: frame.state,
                network_client: frame.services.net.client(),
                settings: frame.services.settings,
                unlocked_event: |content| self.events.push(UnitEvent::StatusUnlocked(content)),
            });
        }
        let mut entries = std::mem::take(&mut self.statuses);
        for entry in &mut entries {
            if entry.effect == effect {
                entry.time = if shorten {
                    duration
                } else {
                    entry.time.max(duration)
                };
                incoming.applied(
                    &mut UnitStatusTarget {
                        unit: self,
                        def,
                        timers,
                        frame,
                    },
                    true,
                );
                self.statuses = entries;
                return;
            }
            if statuses[entry.effect as usize].apply_transition(
                &mut UnitStatusTarget {
                    unit: self,
                    def,
                    timers,
                    frame,
                },
                effect,
                entry,
                duration,
                wave_team,
                random,
            ) {
                self.statuses = entries;
                return;
            }
        }
        if !incoming.reactive {
            let mut entry = StatusEntry::default();
            entry.set(effect, duration);
            entries.push(entry);
            self.applied.insert(effect);
            incoming.applied(
                &mut UnitStatusTarget {
                    unit: self,
                    def,
                    timers,
                    frame,
                },
                false,
            );
        }
        self.statuses = entries;
    }
    pub fn clear_statuses(&mut self) {
        for entry in &self.statuses {
            self.events.push(UnitEvent::StatusRemoved {
                unit: self.id,
                effect: entry.effect,
            });
        }
        self.statuses.clear();
    }
    pub fn unapply(&mut self, effect: ContentId) {
        let before = self.statuses.len();
        self.statuses.retain(|entry| entry.effect != effect);
        if self.statuses.len() != before {
            self.events.push(UnitEvent::StatusRemoved {
                unit: self.id,
                effect,
            });
        }
    }

    /// Override the effective movement speed through the dynamic status entry.
    /// The value is expressed in world units per second, matching `statusSpeed`.
    pub fn status_speed(
        &mut self,
        speed: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let entry = self.apply_dynamic_status(
            crate::content::StatusEffects::DYNAMIC,
            statuses,
            def,
            timers,
            frame,
        );
        entry.speed_multiplier = speed / (def.speed * 60.0 / crate::world::TILE_SIZE);
    }

    /// Override the damage multiplier through the dynamic status entry.
    pub fn status_damage_multiplier(
        &mut self,
        damage_multiplier: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let entry = self.apply_dynamic_status(
            crate::content::StatusEffects::DYNAMIC,
            statuses,
            def,
            timers,
            frame,
        );
        entry.damage_multiplier = damage_multiplier;
    }

    /// Override the reload multiplier through the dynamic status entry.
    pub fn status_reload_multiplier(
        &mut self,
        reload_multiplier: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let entry = self.apply_dynamic_status(
            crate::content::StatusEffects::DYNAMIC,
            statuses,
            def,
            timers,
            frame,
        );
        entry.reload_multiplier = reload_multiplier;
    }

    /// Override max health through the dynamic status entry.
    pub fn status_max_health(
        &mut self,
        health: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let max_health = self.health_comp.max_health;
        let entry = self.apply_dynamic_status(
            crate::content::StatusEffects::DYNAMIC,
            statuses,
            def,
            timers,
            frame,
        );
        entry.health_multiplier = health / max_health;
    }

    /// Override build speed through the dynamic status entry.
    pub fn status_build_speed(
        &mut self,
        build_speed: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let entry = self.apply_dynamic_status(
            crate::content::StatusEffects::DYNAMIC,
            statuses,
            def,
            timers,
            frame,
        );
        entry.build_speed_multiplier = build_speed / def.build_speed;
    }

    /// Override drag through the dynamic status entry. Zero base drag maps to
    /// a zero multiplier, as in the Java implementation.
    pub fn status_drag(
        &mut self,
        drag: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let entry = self.apply_dynamic_status(
            crate::content::StatusEffects::DYNAMIC,
            statuses,
            def,
            timers,
            frame,
        );
        entry.drag_multiplier = if def.drag == 0.0 { 0.0 } else { drag / def.drag };
    }

    /// Override armor through the dynamic status entry.
    pub fn status_armor(
        &mut self,
        armor: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let entry = self.apply_dynamic_status(
            crate::content::StatusEffects::DYNAMIC,
            statuses,
            def,
            timers,
            frame,
        );
        entry.armor_override = armor;
    }
    pub fn apply_dynamic_status(
        &mut self,
        dynamic: ContentId,
        statuses: &[StatusEffect],
        def: &UnitType,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> &mut StatusEntry {
        if self.has_effect(dynamic)
            && let Some(index) = self
                .statuses
                .iter()
                .position(|entry| statuses[entry.effect as usize].dynamic)
        {
            return &mut self.statuses[index];
        }
        let mut entry = StatusEntry::default();
        entry.set(dynamic, f32::INFINITY);
        self.statuses.push(entry);
        self.applied.insert(dynamic);
        statuses[dynamic as usize].applied(
            &mut UnitStatusTarget {
                unit: self,
                def,
                timers,
                frame,
            },
            false,
        );
        self.statuses.last_mut().unwrap()
    }
    pub fn update_statuses(
        &mut self,
        def: &UnitType,
        statuses: &[StatusEffect],
        delta: f32,
        headless: bool,
        random: &mut Rand,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        self.applied.clear();
        self.armor_override = -1.0;
        self.speed_multiplier = 1.0;
        self.damage_multiplier = 1.0;
        self.health_multiplier = 1.0;
        self.reload_multiplier = 1.0;
        self.build_speed_multiplier = 1.0;
        self.drag_multiplier = 1.0;
        self.disarmed = false;
        let entries = std::mem::take(&mut self.statuses);
        for mut entry in entries {
            entry.time = (entry.time - delta).max(0.0);
            let effect = &statuses[entry.effect as usize];
            if entry.time <= 0.0 && !effect.permanent {
                self.events.push(UnitEvent::StatusRemoved {
                    unit: self.id,
                    effect: entry.effect,
                });
                continue;
            }
            self.applied.insert(entry.effect);
            if effect.dynamic {
                self.speed_multiplier *= entry.speed_multiplier;
                self.damage_multiplier *= entry.damage_multiplier;
                self.health_multiplier *= entry.health_multiplier;
                self.reload_multiplier *= entry.reload_multiplier;
                self.build_speed_multiplier *= entry.build_speed_multiplier;
                self.drag_multiplier *= entry.drag_multiplier;
                if entry.armor_override >= 0.0 {
                    self.armor_override = entry.armor_override;
                }
            } else {
                self.speed_multiplier *= effect.speed_multiplier;
                self.damage_multiplier *= effect.damage_multiplier;
                self.health_multiplier *= effect.health_multiplier;
                self.reload_multiplier *= effect.reload_multiplier;
                self.build_speed_multiplier *= effect.build_speed_multiplier;
                self.drag_multiplier *= effect.drag_multiplier;
            }
            self.disarmed |= effect.disarm;
            effect.update(
                &mut UnitStatusTarget {
                    unit: self,
                    def,
                    timers,
                    frame,
                },
                &mut entry,
                delta,
                headless,
                random,
            );
            self.statuses.push(entry);
        }
    }
}
struct UnitStatusTarget<'a, 'frame, 'services> {
    unit: &'a mut Unit,
    def: &'a UnitType,
    timers: &'a DelayQueue<SimulationTask>,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
}
impl StatusTarget for UnitStatusTarget<'_, '_, '_> {
    fn damage_continuous_pierce(&mut self, amount: f32, delta: f32) {
        let effect = self.unit.hit_time <= -20.0 + super::HealthComp::HIT_DURATION;
        let result = self.unit.shield_comp.damage_pierce(
            &mut self.unit.health_comp,
            amount * delta,
            self.unit.health_multiplier,
            self.unit.rule_health_multiplier,
            self.def.killable,
            effect,
        );
        self.unit.process_damage(result, self.def);
    }
    fn damage_pierce(&mut self, amount: f32) {
        let result = self.unit.shield_comp.damage_pierce(
            &mut self.unit.health_comp,
            amount,
            self.unit.health_multiplier,
            self.unit.rule_health_multiplier,
            self.def.killable,
            true,
        );
        self.unit.process_damage(result, self.def);
    }
    fn damage(&mut self, amount: f32) {
        let result = self.unit.shield_comp.damage(
            &mut self.unit.health_comp,
            amount,
            self.unit.armor_override,
            self.unit.health_multiplier,
            self.unit.rule_health_multiplier,
            self.def.killable,
        );
        self.unit.process_damage(result, self.def);
    }
    fn heal(&mut self, amount: f32) {
        self.unit.heal(amount);
    }
    fn position(&self) -> (f32, f32) {
        (self.unit.x, self.unit.y)
    }
    fn hit_size(&self) -> f32 {
        self.def.hit_size
    }
    fn bounds(&self) -> f32 {
        self.unit.bounds()
    }
    fn team(&self) -> TeamId {
        self.unit.team
    }
    fn in_fog_to_player(&self) -> bool {
        self.unit.in_fog_to_player(self.frame)
    }
    fn emit_effect(&mut self, effect: &str, x: f32, y: f32, color: Color, parentize: bool) {
        let unit = &*self.unit;
        self.frame.emit_effect_data_with_parent(
            self.timers,
            effect,
            x,
            y,
            0.0,
            color,
            parentize.then(|| std::rc::Rc::new(unit.unit_ref()) as EffectData),
            parentize.then_some(unit.id),
            |_| {
                Some(ParentTransform {
                    position: Vec2::new(unit.x, unit.y),
                    rotation: Some(unit.rotation),
                })
            },
        );
    }
    fn trigger(&mut self, trigger: crate::game::event_type::Trigger) {
        self.unit.events.push(UnitEvent::Trigger(trigger));
    }
}
