// Source: core/src/mindustry/type/StatusEffect.java
use crate::world::meta::{Stat, StatUnit, StatValue, Stats};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    ctype::{ContentType, UnlockableContent},
    entities::units::StatusEntryRef,
    game::event_type::Trigger,
};
use std::{collections::{HashMap, HashSet}, io};

pub trait StatusTarget {
    fn definition(&self, id: ContentId) -> &StatusEffect;
    fn random(&mut self) -> &mut Rand;
    fn damage_continuous_pierce(&mut self, amount: f32, delta: f32) -> io::Result<()>;
    fn damage_pierce(&mut self, amount: f32) -> io::Result<()>;
    fn damage(&mut self, amount: f32) -> io::Result<()>;
    fn heal(&mut self, amount: f32);
    fn position(&self) -> (f32, f32);
    fn hit_size(&self) -> f32;
    fn bounds(&self) -> f32;
    fn on_wave_team(&self) -> bool;
    fn in_fog_to_player(&self) -> bool;
    fn emit_effect(&mut self, effect: &str, x: f32, y: f32, color: Color, parentize: bool);
    fn trigger(&mut self, trigger: Trigger) -> io::Result<()>;
}

#[derive(Clone, Copy, Debug)]
pub enum StatusDamage {
    Transition,
    Fixed(f32),
}
impl StatusDamage {
    fn value(self, current: f32) -> f32 {
        match self {
            Self::Transition => current,
            Self::Fixed(value) => value,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum StatusTransition {
    Opposite,
    Damage {
        amount: StatusDamage,
        piercing: bool,
        wave_trigger: Option<Trigger>,
    },
    Burning {
        amount: StatusDamage,
        duration_cap: f32,
    },
    ChangeExtend,
}

#[derive(Clone, Debug)]
pub struct StatusEffect {
    pub unlockable: UnlockableContent,
    pub damage_multiplier: f32,
    pub health_multiplier: f32,
    pub speed_multiplier: f32,
    pub reload_multiplier: f32,
    pub build_speed_multiplier: f32,
    pub drag_multiplier: f32,
    pub transition_damage: f32,
    pub disarm: bool,
    pub damage: f32,
    pub interval_damage_time: f32,
    pub interval_damage: f32,
    pub interval_damage_pierce: bool,
    pub effect_chance: f32,
    pub parentize_effect: bool,
    pub permanent: bool,
    pub reactive: bool,
    pub dynamic: bool,
    pub show: bool,
    pub color: Color,
    pub effect: String,
    pub apply_effect: String,
    pub apply_extend: bool,
    pub apply_color: Color,
    pub parentize_apply_effect: bool,
    pub affinities: HashSet<ContentId>,
    pub opposites: HashSet<ContentId>,
    pub outline: bool,
    pub transitions: HashMap<ContentId, StatusTransition>,
    pub(crate) init_block: Option<fn(&mut [StatusEffect], ContentId)>,
}
impl StatusEffect {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut unlockable = UnlockableContent::new(id, ContentType::Status, name);
        unlockable.all_database_tabs = true;
        Self {
            unlockable,
            damage_multiplier: 1.0,
            health_multiplier: 1.0,
            speed_multiplier: 1.0,
            reload_multiplier: 1.0,
            build_speed_multiplier: 1.0,
            drag_multiplier: 1.0,
            transition_damage: 0.0,
            disarm: false,
            damage: 0.0,
            interval_damage_time: 0.0,
            interval_damage: 0.0,
            interval_damage_pierce: false,
            effect_chance: 0.15,
            parentize_effect: false,
            permanent: false,
            reactive: false,
            dynamic: false,
            show: true,
            color: Color::WHITE,
            effect: "none".to_owned(),
            apply_effect: "none".to_owned(),
            apply_extend: false,
            apply_color: Color::WHITE,
            parentize_apply_effect: false,
            affinities: HashSet::new(),
            opposites: HashSet::new(),
            outline: true,
            transitions: HashMap::new(),
            init_block: None,
        }
    }
    pub(crate) fn init(all: &mut [StatusEffect], id: ContentId) {
        if let Some(run) = all[id as usize].init_block {
            run(all, id);
        }
    }
    pub fn is_hidden(&self) -> bool {
        self.localized_name == self.name || !self.show
    }
    pub fn show_unlock(&self) -> bool {
        false
    }
    pub fn compute_stats(
        &self,
        statuses: &[StatusEffect],
        emoji: impl Fn(ContentId) -> String,
        damage_label: &str,
    ) -> Stats {
        let mut stats = Stats::default();
        for (stat, value) in [
            (Stat::DAMAGE_MULTIPLIER, self.damage_multiplier),
            (Stat::HEALTH_MULTIPLIER, self.health_multiplier),
            (Stat::SPEED_MULTIPLIER, self.speed_multiplier),
            (Stat::RELOAD_MULTIPLIER, self.reload_multiplier),
            (Stat::BUILD_SPEED_MULTIPLIER, self.build_speed_multiplier),
        ] {
            if value != 1.0 {
                stats.add_mult_modifier(stat, value);
            }
        }
        if self.damage > 0.0 {
            stats.add_number(Stat::DAMAGE, self.damage * 60.0, StatUnit::PER_SECOND);
        }
        if self.damage < 0.0 {
            stats.add_number(Stat::HEALING, -self.damage * 60.0, StatUnit::PER_SECOND);
        }
        if self.interval_damage_time > 0.0 && self.interval_damage > 0.0 {
            stats.add_value(Stat::DAMAGE, self.interval_damage);
            stats.add_number(
                Stat::FREQUENCY,
                60.0 / self.interval_damage_time,
                StatUnit::PER_SECOND,
            );
        }
        let mut opposites: Vec<_> = self.opposites.iter().copied().collect();
        opposites.sort();
        for id in opposites {
            stats.add(
                Stat::OPPOSITES,
                StatValue::Text(format!("{}{}", emoji(id), statuses[id as usize])),
            );
        }
        let mut reacts = false;
        if self.reactive {
            if let Some(other) = statuses
                .iter()
                .find(|status| status.affinities.contains(&self.id))
            {
                if other.transition_damage > 0.0 {
                    stats.add(
                        Stat::REACTIVE,
                        StatValue::Text(format!(
                            "{}{} / [accent]{}[lightgray] {}",
                            emoji(other.id),
                            other,
                            other.transition_damage as i32,
                            damage_label
                        )),
                    );
                    reacts = true;
                }
            }
        }
        if !reacts {
            let mut affinities: Vec<_> = self.affinities.iter().copied().collect();
            affinities.sort();
            for id in affinities {
                stats.add(
                    Stat::AFFINITIES,
                    StatValue::Text(format!("{}{}", emoji(id), statuses[id as usize])),
                );
            }
            if !self.affinities.is_empty() && self.transition_damage != 0.0 {
                stats.add(
                    Stat::AFFINITIES,
                    StatValue::Text(format!(
                        "/ [accent]{} {}",
                        self.transition_damage as i32, damage_label
                    )),
                );
            }
        }
        stats
    }
    pub fn reacts_with(&self, effect: ContentId) -> bool {
        self.transitions.contains_key(&effect)
    }
    pub fn trans(&mut self, effect: ContentId, handler: StatusTransition) {
        self.transitions.insert(effect, handler);
    }
    pub fn affinity(&mut self, effect: &mut Self, handler: StatusTransition) {
        self.affinities.insert(effect.id);
        effect.affinities.insert(self.id);
        self.trans(effect.id, handler);
    }
    pub fn opposite(&mut self, other: &mut Self) {
        self.opposites.insert(other.id);
        other.opposites.insert(self.id);
        self.trans(other.id, StatusTransition::Opposite);
        other.trans(self.id, StatusTransition::Opposite);
    }
    /// Keep the selected entry, not a borrow of the unit's status list, across
    /// damage. UnitDeath and its listeners run before the next interval/effect.
    pub fn update(
        unit: &mut impl StatusTarget,
        entry: &StatusEntryRef,
        delta: f32,
        headless: bool,
    ) -> io::Result<()> {
        let id = entry.borrow().effect;
        let damage = unit.definition(id).damage;
        if damage > 0.0 {
            unit.damage_continuous_pierce(damage, delta)?;
        } else if damage < 0.0 {
            unit.heal(-damage * delta);
        }
        let interval = unit.definition(id).interval_damage_time;
        if interval > 0.0 {
            let mut entry = entry.borrow_mut();
            entry.damage_time += delta;
            if entry.damage_time >= interval {
                entry.damage_time %= interval;
                drop(entry);
                let effect = unit.definition(id);
                let amount = effect.interval_damage;
                if effect.interval_damage_pierce {
                    unit.damage_pierce(amount)?;
                } else {
                    unit.damage(amount)?;
                }
            }
        }
        let chance = unit.definition(id).effect_chance;
        if !headless
            && unit.definition(id).effect != "none"
            && Mathf::chance_delta(unit.random(), chance as f64, delta)
            && !unit.in_fog_to_player()
        {
            let radius = unit.hit_size() / 2.0;
            let length = unit.random().random(-radius, radius);
            let angle = unit.random().random(0.0, Mathf::PI2);
            let (x, y) = unit.position();
            let effect = unit.definition(id);
            let (name, color, parentize) = (
                effect.effect.clone(),
                effect.color,
                effect.parentize_effect,
            );
            unit.emit_effect(
                &name,
                x + Mathf::cos(angle) * length,
                y + Mathf::sin(angle) * length,
                color,
                parentize,
            );
        }
        Ok(())
    }

    pub fn apply_transition(
        unit: &mut impl StatusTarget,
        to: ContentId,
        entry: &StatusEntryRef,
        time: f32,
    ) -> io::Result<bool> {
        let id = entry.borrow().effect;
        let effect = unit.definition(id);
        let Some(&transition) = effect.transitions.get(&to) else {
            return Ok(false);
        };
        let damage = effect.transition_damage;
        match transition {
            StatusTransition::Opposite => {
                let mut entry = entry.borrow_mut();
                entry.time -= time * 0.5;
                if entry.time <= 0.0 {
                    entry.set(to, time);
                }
            }
            StatusTransition::Damage {
                amount,
                piercing,
                wave_trigger,
            } => {
                let amount = amount.value(damage);
                if piercing {
                    unit.damage_pierce(amount)?;
                } else {
                    unit.damage(amount)?;
                }
                if let Some(trigger) = wave_trigger
                    && unit.on_wave_team()
                {
                    unit.trigger(trigger)?;
                }
            }
            StatusTransition::Burning {
                amount,
                duration_cap,
            } => {
                unit.damage_pierce(amount.value(damage))?;
                let (x, y) = unit.position();
                let radius = unit.bounds() / 2.0;
                let x = x + unit.random().random(-radius, radius);
                let y = y + unit.random().random(-radius, radius);
                unit.emit_effect("burning", x, y, Color::WHITE, false);
                let mut entry = entry.borrow_mut();
                let duration = Mathf::min(time + entry.time, duration_cap);
                entry.set(id, duration);
            }
            StatusTransition::ChangeExtend => {
                let mut entry = entry.borrow_mut();
                let duration = entry.time + time;
                entry.set(to, duration);
            }
        }
        Ok(true)
    }

    pub fn applied(&self, extend: bool, emit: impl FnOnce(&str, Color, bool)) {
        if !extend || self.apply_extend {
            emit(&self.apply_effect, self.apply_color, self.parentize_apply_effect);
        }
    }
}
impl std::ops::Deref for StatusEffect {
    type Target = UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.unlockable
    }
}
impl std::ops::DerefMut for StatusEffect {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.unlockable
    }
}
impl std::fmt::Display for StatusEffect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.localized_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affinity_and_opposite_update_both_statuses() {
        let mut first = StatusEffect::new(1, "first");
        let mut second = StatusEffect::new(2, "second");
        first.affinity(
            &mut second,
            StatusTransition::Damage {
                amount: StatusDamage::Fixed(8.0),
                piercing: true,
                wave_trigger: None,
            },
        );
        assert!(first.affinities.contains(&second.id));
        assert!(second.affinities.contains(&first.id));
        assert!(first.reacts_with(second.id));
        assert!(!second.reacts_with(first.id));

        first.opposite(&mut second);
        assert!(first.opposites.contains(&second.id));
        assert!(second.opposites.contains(&first.id));
        assert!(first.reacts_with(second.id));
        assert!(second.reacts_with(first.id));
        assert!(matches!(
            first.transitions.get(&second.id),
            Some(StatusTransition::Opposite)
        ));
    }

    struct Unit {
        status: StatusEffect,
        random: Rand,
        effects: Vec<(f32, f32)>,
    }
    impl StatusTarget for Unit {
        fn definition(&self, _: ContentId) -> &StatusEffect {
            &self.status
        }
        fn random(&mut self) -> &mut Rand {
            &mut self.random
        }
        fn damage_continuous_pierce(&mut self, _: f32, _: f32) -> io::Result<()> {
            Ok(())
        }
        fn damage_pierce(&mut self, _: f32) -> io::Result<()> {
            Ok(())
        }
        fn damage(&mut self, _: f32) -> io::Result<()> {
            Ok(())
        }
        fn heal(&mut self, _: f32) {}
        fn position(&self) -> (f32, f32) {
            (20.0, 40.0)
        }
        fn hit_size(&self) -> f32 {
            8.0
        }
        fn bounds(&self) -> f32 {
            8.0
        }
        fn on_wave_team(&self) -> bool {
            false
        }
        fn in_fog_to_player(&self) -> bool {
            false
        }
        fn emit_effect(&mut self, _: &str, x: f32, y: f32, _: Color, _: bool) {
            self.effects.push((x, y));
        }
        fn trigger(&mut self, _: Trigger) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn status_effect_particle_uses_random_signed_radius() {
        let mut effect = StatusEffect::new(0, "test");
        effect.effect = "particle".into();
        effect.effect_chance = 1.0;
        let random = Rand::new(25);
        let mut expected_random = random.clone();
        expected_random.next_float();
        let radius = expected_random.range(4.0);
        let angle = expected_random.random(0.0, Mathf::PI2);
        let expected = (
            20.0 + Mathf::cos(angle) * radius,
            40.0 + Mathf::sin(angle) * radius,
        );
        let mut unit = Unit {
            status: effect,
            random,
            effects: Vec::new(),
        };
        let entry = crate::entities::units::StatusEntry::default().into_ref();
        entry.borrow_mut().set(0, 60.0);
        StatusEffect::update(&mut unit, &entry, 1.0, false).unwrap();

        let actual = unit.effects[0];
        assert!((actual.0 - expected.0).abs() < 0.0001);
        assert!((actual.1 - expected.1).abs() < 0.0001);
    }
}
