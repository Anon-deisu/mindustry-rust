// Source: core/src/mindustry/type/StatusEffect.java
use crate::world::meta::{Stat, StatUnit, StatValue, Stats};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::{ContentRef, ContentType, UnlockableContent},
};
use std::collections::{HashMap, HashSet};

/// The original StatusEffect identity; loader ordinals are metadata, not equality.
pub type StatusEffectRef = ContentRef;

#[derive(Clone, Copy, Debug)]
pub enum StatusDamage {
    Transition,
    Fixed(f32),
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

#[derive(Debug)]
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
    pub affinities: HashSet<StatusEffectRef>,
    pub opposites: HashSet<StatusEffectRef>,
    pub outline: bool,
    pub transitions: HashMap<StatusEffectRef, StatusTransition>,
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
        statuses: &super::StatusEffectStore,
        emoji: impl Fn(&StatusEffect) -> String,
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
        let mut opposites: Vec<_> = self.opposites.iter().cloned().collect();
        opposites.sort_by_key(ContentRef::id);
        for reference in opposites {
            stats.add(
                Stat::OPPOSITES,
                StatValue::Text(format!("{}{}", emoji(statuses.resolve(&reference)), statuses.resolve(&reference))),
            );
        }
        let mut reacts = false;
        if self.reactive {
            if let Some(other) = statuses
                .iter()
                .find(|status| status.affinities.contains(&self.reference()))
            {
                if other.transition_damage > 0.0 {
                    stats.add(
                        Stat::REACTIVE,
                        StatValue::Text(format!(
                            "{}{} / [accent]{}[lightgray] {}",
                            emoji(other),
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
            let mut affinities: Vec<_> = self.affinities.iter().cloned().collect();
            affinities.sort_by_key(ContentRef::id);
            for reference in affinities {
                stats.add(
                    Stat::AFFINITIES,
                    StatValue::Text(format!("{}{}", emoji(statuses.resolve(&reference)), statuses.resolve(&reference))),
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
    pub fn reacts_with(&self, effect: &StatusEffectRef) -> bool {
        self.transitions.contains_key(effect)
    }
    pub fn trans(&mut self, effect: StatusEffectRef, handler: StatusTransition) {
        self.transitions.insert(effect, handler);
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

