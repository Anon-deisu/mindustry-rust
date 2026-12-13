// Source: core/src/mindustry/entities/comp/StatusComp.java
// Source: core/src/mindustry/type/StatusEffect.java
// Source: core/src/mindustry/entities/comp/ShieldComp.java
//! Live status dispatch. Synchronous damage retains the selected Unit allocation
//! and observes its real status entries, including from a detached update owner.
use std::io;
use crate::{
    TeamId,
    arc::{graphics::Color, math::{Mathf, Vec2}},
    core::{World, runtime_context::UnitFrameContext},
    entities::{Unit, UnitRef, UnitWorld, CombatWorld, UnitCombatAccess,
        comp::{ParentTransform, unit_comp::UnitEvent}, effect::EffectData, units::StatusEntryRef},
    type_::{StatusDamage, StatusEffectRef, StatusTransition},
};

impl UnitWorld {
    pub fn set_status_duration_ref(
        &mut self, world: &mut World, combat: &mut CombatWorld,
        reference: &UnitRef, effect: &StatusEffectRef, duration: f32,
        detached: Option<&mut Unit>, frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let wave_team = frame.state.rules.borrow().wave_team;
        StatusFrame { world, units: self, combat, reference, detached, frame }
            .apply(effect, duration, true, wave_team)
    }

    pub(crate) fn apply_status_frame(
        &mut self, world: &mut World, combat: &mut CombatWorld,
        reference: &UnitRef, effect: &StatusEffectRef, duration: f32, wave_team: TeamId,
        detached: Option<&mut Unit>, frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        StatusFrame { world, units: self, combat, reference, detached, frame }
            .apply(effect, duration, false, wave_team)
    }

    pub fn update_statuses_ref(
        &mut self, world: &mut World, combat: &mut CombatWorld,
        reference: &UnitRef, delta: f32, headless: bool,
        detached: Option<&mut Unit>, frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        StatusFrame { world, units: self, combat, reference, detached, frame }
            .update(delta, headless)
    }
}

struct StatusFrame<'a, 'frame, 'services> {
    world: &'a mut World,
    units: &'a mut UnitWorld,
    combat: &'a mut CombatWorld,
    reference: &'a UnitRef,
    detached: Option<&'a mut Unit>,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
}
impl StatusFrame<'_, '_, '_> {
    fn unit(&self) -> &Unit {
        self.units.resolve_ref(self.world, self.reference, self.detached.as_deref())
    }
    fn unit_mut(&mut self) -> &mut Unit {
        self.units.resolve_ref_mut(self.world, self.reference, self.detached.as_deref_mut())
    }
    fn damage(&mut self, amount: f32, piercing: bool, with_effect: bool) -> io::Result<()> {
        UnitCombatAccess::new(self.units).damage_ref_frame(
            self.world, self.combat, self.frame, self.reference, amount,
            if piercing { None } else { Some(1.0) }, with_effect,
            self.detached.as_deref_mut(),
        )
    }
    fn applied(&mut self, effect: &StatusEffectRef, extend: bool) {
        let unit = self.units.resolve_ref(self.world, self.reference, self.detached.as_deref());
        super::comp::status_comp::emit_status_applied(
            self.units.status_effects.resolve(effect), unit, extend,
            &self.world.timers, self.frame,
        );
    }
    fn emit_effect(&mut self, effect: &str, x: f32, y: f32, color: Color, parentize: bool) {
        let unit = self.units.resolve_ref(self.world, self.reference, self.detached.as_deref());
        self.frame.emit_effect_data_with_parent(
            &self.world.timers, effect, x, y, 0.0, color,
            parentize.then(|| std::rc::Rc::new(unit.unit_ref()) as EffectData),
            parentize.then_some(unit.id),
            |_| Some(ParentTransform {
                position: Vec2::new(unit.x, unit.y), rotation: Some(unit.rotation),
            }),
        );
    }
    fn apply(&mut self, effect: &StatusEffectRef, duration: f32, shorten: bool, _wave_team: TeamId) -> io::Result<()> {
        let unit = self.unit();
        if effect == self.units.status_none()
            || self.units.resolve_unit_type(unit.type_ref()).immunities.contains(effect) {
            return Ok(());
        }
        if shorten && duration == 0.0 {
            if unit.has_effect(effect) { self.unit_mut().unapply(effect); }
            return Ok(());
        }
        if self.frame.state.is_campaign() {
            let mut event = None;
            self.units.status_effects.resolve(effect).unlock(&mut crate::ctype::RuntimeUnlockContext {
                state: self.frame.state,
                network_client: self.frame.services.net.client(),
                settings: self.frame.services.settings,
                unlocked_event: |content| event = Some(crate::game::event_type::UnlockEvent::new(content)),
            });
            if let Some(mut event) = event {
                self.frame.fire_combat_event(
                    self.world, self.units, self.combat, &mut event,
                    self.detached.as_deref_mut(), None, None,
                )?;
            }
        }
        let mut index = 0;
        while index < self.unit().statuses.len() {
            let entry = self.unit().statuses[index].clone();
            let existing = entry.borrow().effect.clone();
            if existing.as_ref() == Some(effect) {
                let mut entry = entry.borrow_mut();
                entry.time = if shorten { duration } else { Mathf::max(entry.time, duration) };
                drop(entry);
                self.applied(effect, true);
                return Ok(());
            }
            if self.transition(existing.as_ref().unwrap(), effect, &entry, duration)? { return Ok(()); }
            index += 1;
        }
        if !self.units.status_effects.resolve(effect).reactive {
            let entry = StatusEntryRef::obtain();
            {
                let mut state = entry.borrow_mut();
                state.damage_time = 0.0;
                state.set(effect.clone(), duration);
            }
            let unit = self.unit_mut();
            unit.applied.insert(effect.id());
            unit.statuses.push(entry);
            self.applied(effect, false);
        }
        Ok(())
    }
    fn transition(&mut self, from: &StatusEffectRef, to: &StatusEffectRef, reference: &StatusEntryRef, time: f32) -> io::Result<bool> {
        let Some(transition) = self.units.status_effects.resolve(from).transitions.get(to).copied() else {
            return Ok(false);
        };
        match transition {
            StatusTransition::Opposite => {
                let mut entry = reference.borrow_mut();
                entry.time -= time * 0.5;
                if entry.time <= 0.0 { entry.set(to.clone(), time); }
            }
            StatusTransition::Damage { amount, piercing, wave_trigger } => {
                let amount = match amount {
                    StatusDamage::Transition => self.units.status_effects.resolve(from).transition_damage,
                    StatusDamage::Fixed(value) => value,
                };
                self.damage(amount, piercing, true)?;
                if self.unit().team == self.frame.state.rules.borrow().wave_team {
                    if let Some(trigger) = wave_trigger {
                        let trigger = crate::game::event_type::Trigger::ALL.into_iter()
                            .find(|value| value.name() == trigger).unwrap();
                        self.frame.fire_combat_trigger(
                            self.world, self.units, self.combat, trigger,
                            self.detached.as_deref_mut(), None,
                        )?;
                    }
                }
            }
            StatusTransition::Burning { amount, duration_cap } => {
                let amount = match amount {
                    StatusDamage::Transition => self.units.status_effects.resolve(from).transition_damage,
                    StatusDamage::Fixed(value) => value,
                };
                self.damage(amount, true, true)?;
                let unit = self.unit();
                let (x, y, half_bounds) = (unit.x, unit.y, unit.bounds() / 2.0);
                let x = x + self.world.rng.random(-half_bounds, half_bounds);
                let y = y + self.world.rng.random(-half_bounds, half_bounds);
                self.emit_effect("burning", x, y, Color::WHITE, false);
                let mut entry = reference.borrow_mut();
                let duration = Mathf::min(time + entry.time, duration_cap);
                entry.set(from.clone(), duration);
            }
            StatusTransition::ChangeExtend => {
                let mut entry = reference.borrow_mut();
                let duration = entry.time + time;
                entry.set(to.clone(), duration);
            }
        }
        Ok(true)
    }
    fn update(&mut self, delta: f32, headless: bool) -> io::Result<()> {
        let unit = self.unit_mut();
        unit.applied.clear();
        unit.armor_override = -1.0;
        unit.speed_multiplier = 1.0;
        unit.damage_multiplier = 1.0;
        unit.health_multiplier = 1.0;
        unit.reload_multiplier = 1.0;
        unit.build_speed_multiplier = 1.0;
        unit.drag_multiplier = 1.0;
        unit.disarmed = false;
        let mut index = 0;
        while index < self.unit().statuses.len() {
            let reference = self.unit().statuses[index].clone();
            index += 1;
            let effect = {
                let mut entry = reference.borrow_mut();
                entry.time = Mathf::max(entry.time - delta, 0.0);
                entry.effect.clone()
            };
            if effect.is_none() || (reference.borrow().time <= 0.0
                && !self.units.status_effects.resolve(effect.as_ref().unwrap()).permanent) {
                let unit = self.unit_mut();
                if let Some(effect) = effect.as_ref() {
                    unit.events.push(UnitEvent::StatusRemoved { unit: unit.id, effect: effect.id() });
                }
                reference.free();
                index -= 1;
                unit.statuses.remove(index);
                continue;
            }
            let effect = effect.as_ref().unwrap();
            // The loop retains only this original entry, not a copy of the Seq.
            // Callbacks may remove/free/re-obtain it before update_effect returns.
            let definition = self.units.status_effects.resolve(effect);
            let unit = super::unit_ref::resolve_parts_mut(
                &mut self.units.units, &mut self.units.block_units, &mut self.units.retired_units,
                &mut self.world.payloads.states, &mut self.world.retired_buildings,
                self.reference, self.detached.as_deref_mut(),
            );
            unit.applied.insert(effect.id());
            {
                let entry = reference.borrow();
                if definition.dynamic {
                    unit.speed_multiplier *= entry.speed_multiplier;
                    unit.health_multiplier *= entry.health_multiplier;
                    unit.damage_multiplier *= entry.damage_multiplier;
                    unit.reload_multiplier *= entry.reload_multiplier;
                    unit.build_speed_multiplier *= entry.build_speed_multiplier;
                    unit.drag_multiplier *= entry.drag_multiplier;
                    if entry.armor_override >= 0.0 { unit.armor_override = entry.armor_override; }
                } else {
                    unit.speed_multiplier *= definition.speed_multiplier;
                    unit.health_multiplier *= definition.health_multiplier;
                    unit.damage_multiplier *= definition.damage_multiplier;
                    unit.reload_multiplier *= definition.reload_multiplier;
                    unit.build_speed_multiplier *= definition.build_speed_multiplier;
                    unit.drag_multiplier *= definition.drag_multiplier;
                }
            }
            unit.disarmed |= definition.disarm;
            self.update_effect(effect, &reference, delta, headless)?;
        }
        Ok(())
    }
    fn update_effect(&mut self, effect: &StatusEffectRef, reference: &StatusEntryRef, delta: f32, headless: bool) -> io::Result<()> {
        let damage = self.units.status_effects.resolve(effect).damage;
        if damage > 0.0 {
            let with_effect = self.unit().hit_time <= -20.0 + super::comp::HealthComp::HIT_DURATION;
            self.damage(damage * delta, true, with_effect)?;
        } else if damage < 0.0 {
            self.unit_mut().heal(-damage * delta);
        }
        let interval = self.units.status_effects.resolve(effect).interval_damage_time;
        if interval > 0.0 {
            let mut entry = reference.borrow_mut();
            entry.damage_time += delta;
            if entry.damage_time >= interval {
                entry.damage_time %= interval;
                drop(entry);
                let definition = self.units.status_effects.resolve(effect);
                self.damage(definition.interval_damage, definition.interval_damage_pierce, true)?;
            }
        }
        let definition = self.units.status_effects.resolve(effect);
        if !headless && definition.effect != "none"
            && Mathf::chance_delta(&mut self.world.rng, definition.effect_chance as f64, delta)
            && !self.unit().in_fog_to_player(self.frame) {
            let hit_size = self.units.resolve_unit_type(self.unit().type_ref()).hit_size;
            let length = self.world.rng.random(-hit_size / 2.0, hit_size / 2.0);
            let angle = self.world.rng.random(0.0, Mathf::PI2);
            let unit = self.unit();
            let (x, y) = (unit.x + Mathf::cos(angle) * length, unit.y + Mathf::sin(angle) * length);
            let definition = self.units.status_effects.resolve(effect);
            let (effect, color, parentize) = (definition.effect.clone(), definition.color, definition.parentize_effect);
            self.emit_effect(&effect, x, y, color, parentize);
        }
        Ok(())
    }
}
