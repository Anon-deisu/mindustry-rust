// Source: core/src/mindustry/entities/comp/StatusComp.java
use super::unit_comp::Unit;
use std::{cell::RefMut, io};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Vec2},
        util::time::DelayQueue,
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitCombatAccess, UnitRef, UnitWorld,
        comp::ParentTransform, effect::EffectData, simulation_timers::SimulationTask,
        units::{StatusEntry, StatusEntryPool},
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
            .find(|entry| entry.borrow().effect == effect)
            .map_or(0.0, |entry| entry.borrow().time)
    }
    pub fn clear_statuses(&mut self) {
        self.statuses.clear();
    }

    fn emit_status_effect(
        &self,
        effect: &str,
        x: f32,
        y: f32,
        color: Color,
        parentize: bool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        frame.emit_effect_data_with_parent(
            timers,
            effect,
            x,
            y,
            0.0,
            color,
            parentize.then(|| std::rc::Rc::new(self.unit_ref()) as EffectData),
            parentize.then_some(self.id),
            |_| {
                Some(ParentTransform {
                    position: Vec2::new(self.x, self.y),
                    rotation: Some(self.rotation),
                })
            },
        );
    }

    /// Override the effective movement speed through the dynamic status entry.
    /// The value is expressed in world units per second, matching `statusSpeed`.
    pub fn status_speed(
        &mut self,
        speed: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        pool: &mut StatusEntryPool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let mut entry = self.apply_dynamic_status(statuses, pool, timers, frame);
        entry.speed_multiplier = speed / (def.speed * 60.0 / crate::world::TILE_SIZE);
    }

    /// Override the damage multiplier through the dynamic status entry.
    pub fn status_damage_multiplier(
        &mut self,
        damage_multiplier: f32,
        statuses: &[StatusEffect],
        pool: &mut StatusEntryPool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let mut entry = self.apply_dynamic_status(statuses, pool, timers, frame);
        entry.damage_multiplier = damage_multiplier;
    }

    /// Override the reload multiplier through the dynamic status entry.
    pub fn status_reload_multiplier(
        &mut self,
        reload_multiplier: f32,
        statuses: &[StatusEffect],
        pool: &mut StatusEntryPool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let mut entry = self.apply_dynamic_status(statuses, pool, timers, frame);
        entry.reload_multiplier = reload_multiplier;
    }

    /// Override max health through the dynamic status entry.
    pub fn status_max_health(
        &mut self,
        health: f32,
        statuses: &[StatusEffect],
        pool: &mut StatusEntryPool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let max_health = self.health_comp.max_health;
        let mut entry = self.apply_dynamic_status(statuses, pool, timers, frame);
        entry.health_multiplier = health / max_health;
    }

    /// Override build speed through the dynamic status entry.
    pub fn status_build_speed(
        &mut self,
        build_speed: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        pool: &mut StatusEntryPool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let mut entry = self.apply_dynamic_status(statuses, pool, timers, frame);
        entry.build_speed_multiplier = build_speed / def.build_speed;
    }

    /// Override drag through the dynamic status entry. Zero base drag maps to
    /// a zero multiplier, as in the Java implementation.
    pub fn status_drag(
        &mut self,
        drag: f32,
        def: &UnitType,
        statuses: &[StatusEffect],
        pool: &mut StatusEntryPool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let mut entry = self.apply_dynamic_status(statuses, pool, timers, frame);
        entry.drag_multiplier = if def.drag == 0.0 { 0.0 } else { drag / def.drag };
    }

    /// Override armor through the dynamic status entry.
    pub fn status_armor(
        &mut self,
        armor: f32,
        statuses: &[StatusEffect],
        pool: &mut StatusEntryPool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let mut entry = self.apply_dynamic_status(statuses, pool, timers, frame);
        entry.armor_override = armor;
    }
    pub fn apply_dynamic_status(
        &mut self,
        statuses: &[StatusEffect],
        pool: &mut StatusEntryPool,
        timers: &DelayQueue<SimulationTask>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> RefMut<'_, StatusEntry> {
        let dynamic = crate::content::StatusEffects::DYNAMIC;
        if self.has_effect(dynamic)
            && let Some(index) = self
                .statuses
                .iter()
                .position(|entry| statuses[entry.borrow().effect as usize].dynamic)
        {
            return self.statuses[index].borrow_mut();
        }
        let entry = pool.obtain();
        entry.borrow_mut().set(dynamic, f32::INFINITY);
        self.statuses.push(entry);
        self.applied.insert(dynamic);
        statuses[dynamic as usize].applied(false, |effect, color, parentize| {
            self.emit_status_effect(effect, self.x, self.y, color, parentize, timers, frame);
        });
        self.statuses.last().unwrap().borrow_mut()
    }

    pub fn update_statuses(
        &mut self,
        units: &mut UnitWorld,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        self.applied.clear();
        self.armor_override = -1.0;
        self.speed_multiplier = 1.0;
        self.damage_multiplier = 1.0;
        self.health_multiplier = 1.0;
        self.reload_multiplier = 1.0;
        self.build_speed_multiplier = 1.0;
        self.drag_multiplier = 1.0;
        self.disarmed = false;
        let reference = self.unit_ref();
        let mut index = 0;
        while index < self.statuses.len() {
            let selected = self.statuses[index].clone();
            let mut entry = selected.borrow_mut();
            entry.time = Mathf::max(entry.time - delta, 0.0);
            if entry.effect == -1
                || (entry.time <= 0.0 && !units.status_effects[entry.effect as usize].permanent)
            {
                units.status_pool.free(self.statuses.remove(index));
                continue;
            }
            index += 1;
            let effect = &units.status_effects[entry.effect as usize];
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
            drop(entry);
            let headless = frame.services.headless;
            StatusEffect::update(
                &mut UnitStatusTarget {
                    units,
                    world,
                    combat,
                    frame,
                    reference: &reference,
                    detached: Some(self),
                },
                &selected,
                delta,
                headless,
            )?;
        }
        Ok(())
    }
}

impl UnitWorld {
    pub fn apply_status_ref(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &UnitRef,
        effect: ContentId,
        duration: f32,
        detached: Option<&mut Unit>,
    ) -> io::Result<()> {
        UnitStatusTarget {
            units: self,
            world,
            combat,
            frame,
            reference,
            detached,
        }
        .apply(effect, duration, false)
    }

    pub fn set_duration_ref(
        &mut self,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &UnitRef,
        effect: ContentId,
        duration: f32,
    ) -> io::Result<()> {
        UnitStatusTarget {
            units: self,
            world,
            combat,
            frame,
            reference,
            detached: None,
        }
        .apply(effect, duration, true)
    }

    pub fn unapply_status_ref(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        effect: ContentId,
        detached: Option<&mut Unit>,
    ) {
        let unit = self.resolve_ref_mut(world, reference, detached);
        if let Some(index) = unit.statuses.iter().position(|e| e.borrow().effect == effect) {
            let entry = unit.statuses.remove(index);
            self.status_pool.free(entry);
        }
    }
}

struct UnitStatusTarget<'a, 'frame, 'services> {
    units: &'a mut UnitWorld,
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    reference: &'a UnitRef,
    detached: Option<&'a mut Unit>,
}

impl UnitStatusTarget<'_, '_, '_> {
    fn unit(&self) -> &Unit {
        self.units.resolve_ref(self.world, self.reference, self.detached.as_deref())
    }

    fn unit_mut(&mut self) -> &mut Unit {
        self.units.resolve_ref_mut(self.world, self.reference, self.detached.as_deref_mut())
    }

    fn apply(&mut self, effect: ContentId, duration: f32, shorten: bool) -> io::Result<()> {
        if effect == crate::content::StatusEffects::NONE
            || effect == -1
            || self.units.unit_type(self.unit().type_id).immunities.contains(&effect)
        {
            return Ok(());
        }
        if shorten && duration == 0.0 {
            if self.unit().has_effect(effect) {
                self.units.unapply_status_ref(
                    self.world,
                    self.reference,
                    effect,
                    self.detached.as_deref_mut(),
                );
            }
            return Ok(());
        }

        // UnlockEvent runs before the first status lookup, even for a reactive
        // effect which will not insert an entry.
        if self.frame.state.is_campaign() {
            let mut unlocked = None;
            self.units.status_effects[effect as usize].unlock(&mut crate::ctype::RuntimeUnlockContext {
                state: self.frame.state,
                network_client: self.frame.services.net.client(),
                settings: self.frame.services.settings,
                unlocked_event: |content| unlocked = Some(content),
            });
            if let Some(content) = unlocked {
                self.frame.fire_combat_event(
                    self.world,
                    self.units,
                    self.combat,
                    &mut crate::game::event_type::UnlockEvent { content },
                    self.detached.as_deref_mut(),
                    None,
                    None,
                )?;
            }
        }
        let mut index = 0;
        while let Some(selected) = self.unit().statuses.get(index).cloned() {
            if selected.borrow().effect == effect {
                let mut entry = selected.borrow_mut();
                entry.time = if shorten {
                    duration
                } else {
                    Mathf::max(entry.time, duration)
                };
                drop(entry);
                self.applied(effect, true);
                return Ok(());
            }
            if StatusEffect::apply_transition(self, effect, &selected, duration)? {
                return Ok(());
            }
            index += 1;
        }
        if !self.definition(effect).reactive {
            let entry = self.units.status_pool.obtain();
            entry.borrow_mut().damage_time = 0.0;
            entry.borrow_mut().set(effect, duration);
            let unit = self.unit_mut();
            unit.applied.insert(effect);
            unit.statuses.push(entry);
            self.applied(effect, false);
        }
        Ok(())
    }

    fn applied(&mut self, effect: ContentId, extend: bool) {
        let unit = self.units.resolve_ref(self.world, self.reference, self.detached.as_deref());
        self.units.status_effects[effect as usize].applied(extend, |name, color, parentize| {
            unit.emit_status_effect(
                name, unit.x, unit.y, color, parentize, &self.world.timers, self.frame,
            );
        });
    }

    fn damage_frame(&mut self, amount: f32, armor: Option<f32>, with_effect: bool) -> io::Result<()> {
        UnitCombatAccess::new(self.units).damage_ref_frame(
            self.world,
            self.combat,
            self.frame,
            self.reference,
            amount,
            armor,
            with_effect,
            self.detached.as_deref_mut(),
        )
    }
}

impl StatusTarget for UnitStatusTarget<'_, '_, '_> {
    fn definition(&self, id: ContentId) -> &StatusEffect {
        &self.units.status_effects[id as usize]
    }
    fn random(&mut self) -> &mut Rand {
        &mut self.world.rng
    }
    fn damage_continuous_pierce(&mut self, amount: f32, delta: f32) -> io::Result<()> {
        let effect = self.unit().hit_time <= -20.0 + super::HealthComp::HIT_DURATION;
        self.damage_frame(amount * delta, None, effect)
    }
    fn damage_pierce(&mut self, amount: f32) -> io::Result<()> {
        self.damage_frame(amount, None, true)
    }
    fn damage(&mut self, amount: f32) -> io::Result<()> {
        self.damage_frame(amount, Some(1.0), true)
    }
    fn heal(&mut self, amount: f32) {
        self.unit_mut().heal(amount);
    }
    fn position(&self) -> (f32, f32) {
        let unit = self.unit();
        (unit.x, unit.y)
    }
    fn hit_size(&self) -> f32 {
        self.units.unit_type(self.unit().type_id).hit_size
    }
    fn bounds(&self) -> f32 {
        self.unit().bounds()
    }
    fn on_wave_team(&self) -> bool {
        self.unit().team == self.frame.state.rules.wave_team
    }
    fn in_fog_to_player(&self) -> bool {
        self.unit().in_fog_to_player(self.frame)
    }
    fn emit_effect(&mut self, effect: &str, x: f32, y: f32, color: Color, parentize: bool) {
        let unit = self.units.resolve_ref(self.world, self.reference, self.detached.as_deref());
        unit.emit_status_effect(effect, x, y, color, parentize, &self.world.timers, self.frame);
    }
    fn trigger(&mut self, trigger: crate::game::event_type::Trigger) -> io::Result<()> {
        self.frame.fire_trigger_with_detached(
            self.world,
            self.units,
            trigger,
            self.detached.as_deref_mut(),
            None,
        )
    }
}
