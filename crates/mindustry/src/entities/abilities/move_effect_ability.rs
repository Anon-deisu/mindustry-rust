// Source: core/src/mindustry/entities/abilities/MoveEffectAbility.java
use std::cell::Cell;
use super::{AbilityData, AbilityUnit, AbilityWorld};
use crate::{
    TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
};

pub trait MoveEffectUnit: AbilityUnit {
    fn velocity(&self) -> (f32, f32);
    fn in_fog_to_player(&self) -> bool;
}
pub trait MoveEffectWorld: AbilityWorld {
    fn headless(&self) -> bool;
    fn team_color(&self, team: TeamId) -> Color;
}

#[derive(Clone, Debug)]
pub struct MoveEffectAbility {
    pub base: AbilityData,
    pub min_velocity: f32,
    pub interval: f32,
    pub chance: f32,
    pub amount: i32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub range_x: f32,
    pub range_y: f32,
    pub range_length_min: f32,
    pub range_length_max: f32,
    pub rotate_effect: bool,
    pub effect_param: f32,
    pub team_color: bool,
    pub parentize_effects: bool,
    pub color: Color,
    pub effect: String,
    pub counter: Cell<f32>,
}
impl Default for MoveEffectAbility {
    fn default() -> Self {
        Self {
            base: AbilityData {
                display: false,
                data: 0.0.into(),
                ..AbilityData::default()
            },
            min_velocity: 0.08,
            interval: 3.0,
            chance: 0.0,
            amount: 1,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            range_x: 0.0,
            range_y: 0.0,
            range_length_min: 0.0,
            range_length_max: 0.0,
            rotate_effect: false,
            effect_param: 3.0,
            team_color: false,
            parentize_effects: false,
            color: Color::WHITE,
            effect: "missileTrail".into(),
            counter: 0.0.into(),
        }
    }
}
impl MoveEffectAbility {
    pub fn new(x: f32, y: f32, color: Color, effect: impl Into<String>, interval: f32) -> Self {
        Self {
            x,
            y,
            color,
            effect: effect.into(),
            interval,
            ..Self::default()
        }
    }
    pub fn update<W: MoveEffectWorld>(
        &self,
        unit: &W::Unit,
        world: &mut W,
        delta: f32,
    )
    where
        W::Unit: MoveEffectUnit,
    {
        if world.headless() {
            return;
        }
        self.counter.set(self.counter.get() + (delta));
        let (vx, vy) = unit.velocity();
        if vx * vx + vy * vy >= self.min_velocity * self.min_velocity
            && (self.counter.get() >= self.interval
                || (self.chance > 0.0 && world.chance_delta(self.chance as f64, delta)))
            && !unit.in_fog_to_player()
        {
            let mut offset = Vec2::default();
            if self.range_length_max > 0.0 {
                offset.trns_xy(unit.rotation() - 90.0, self.x, self.y);
                let length = world.random_range(self.range_length_min, self.range_length_max);
                let angle = world.random_range(0.0, Mathf::PI2);
                offset.x += Mathf::cos(angle) * length;
                offset.y += Mathf::sin(angle) * length;
            } else {
                let x = self.x + world.random_signed(self.range_x);
                let y = self.y + world.random_signed(self.range_y);
                offset.trns_xy(unit.rotation() - 90.0, x, y);
            }
            self.counter.set(self.counter.get() % (self.interval));
            let (x, y) = unit.position();
            let color = if self.team_color {
                world.team_color(unit.team())
            } else {
                self.color
            };
            for _ in 0..self.amount {
                world.colored_effect(
                    unit,
                    &self.effect,
                    x + offset.x,
                    y + offset.y,
                    (if self.rotate_effect {
                        unit.rotation()
                    } else {
                        self.effect_param
                    }) + self.rotation,
                    color,
                    if self.parentize_effects {
                        Some(unit.unit_ref())
                    } else {
                        None
                    },
                    None,
                );
            }
        }
    }
}
