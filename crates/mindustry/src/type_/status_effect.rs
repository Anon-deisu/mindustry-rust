// Source: core/src/mindustry/type/StatusEffect.java
use crate::world::meta::{Stat, StatUnit, StatValue, Stats};
use crate::{
    ContentId, TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    ctype::{ContentType, UnlockableContent},
    entities::units::StatusEntry,
};
use std::collections::{HashMap, HashSet};

pub trait StatusTarget {
    fn damage_continuous_pierce(&mut self, amount: f32, delta: f32, random: &mut Rand);
    fn damage_pierce(&mut self, amount: f32, random: &mut Rand);
    fn damage(&mut self, amount: f32, random: &mut Rand);
    fn heal(&mut self, amount: f32);
    fn position(&self) -> (f32, f32);
    fn hit_size(&self) -> f32;
    fn bounds(&self) -> f32;
    fn team(&self) -> TeamId;
    fn in_fog_to_player(&self) -> bool;
    fn emit_effect(&mut self, effect: &str, x: f32, y: f32, color: Color, parentize: bool);
    fn trigger(&mut self, trigger: &str);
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
        wave_trigger: Option<&'static str>,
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
    pub fn update(
        &self,
        unit: &mut impl StatusTarget,
        entry: &mut StatusEntry,
        delta: f32,
        headless: bool,
        random: &mut Rand,
    ) {
        if self.damage > 0.0 {
            unit.damage_continuous_pierce(self.damage, delta, random);
        } else if self.damage < 0.0 {
            unit.heal(-self.damage * delta);
        }
        if self.interval_damage_time > 0.0 {
            entry.damage_time += delta;
            if entry.damage_time >= self.interval_damage_time {
                entry.damage_time %= self.interval_damage_time;
                if self.interval_damage_pierce {
                    unit.damage_pierce(self.interval_damage, random);
                } else {
                    unit.damage(self.interval_damage, random);
                }
            }
        }
        if !headless
            && self.effect != "none"
            && Mathf::chance_delta(random, self.effect_chance as f64, delta)
            && !unit.in_fog_to_player()
        {
            let length = random.range(unit.hit_size() / 2.0);
            let angle = random.random(0.0, Mathf::PI2);
            let (x, y) = unit.position();
            unit.emit_effect(
                &self.effect,
                x + Mathf::cos(angle) * length,
                y + Mathf::sin(angle) * length,
                self.color,
                self.parentize_effect,
            );
        }
    }
    pub fn apply_transition(
        &self,
        unit: &mut impl StatusTarget,
        to: ContentId,
        entry: &mut StatusEntry,
        time: f32,
        wave_team: TeamId,
        random: &mut Rand,
    ) -> bool {
        let Some(transition) = self.transitions.get(&to) else {
            return false;
        };
        match *transition {
            StatusTransition::Opposite => {
                entry.time -= time * 0.5;
                if entry.time <= 0.0 {
                    entry.time = time;
                    entry.effect = to;
                }
            }
            StatusTransition::Damage {
                amount,
                piercing,
                wave_trigger,
            } => {
                let amount = amount.value(self.transition_damage);
                if piercing {
                    unit.damage_pierce(amount, random);
                } else {
                    unit.damage(amount, random);
                }
                if unit.team() == wave_team {
                    if let Some(trigger) = wave_trigger {
                        unit.trigger(trigger);
                    }
                }
            }
            StatusTransition::Burning {
                amount,
                duration_cap,
            } => {
                unit.damage_pierce(amount.value(self.transition_damage), random);
                let (x, y) = unit.position();
                let half_bounds = unit.bounds() / 2.0;
                unit.emit_effect(
                    "burning",
                    x + random.range(half_bounds),
                    y + random.range(half_bounds),
                    Color::WHITE,
                    false,
                );
                entry.set(self.id, (time + entry.time).min(duration_cap));
            }
            StatusTransition::ChangeExtend => {
                entry.set(to, entry.time + time);
            }
        }
        true
    }
    pub fn applied(&self, unit: &mut impl StatusTarget, extend: bool) {
        if !extend || self.apply_extend {
            let (x, y) = unit.position();
            unit.emit_effect(
                &self.apply_effect,
                x,
                y,
                self.apply_color,
                self.parentize_apply_effect,
            );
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
