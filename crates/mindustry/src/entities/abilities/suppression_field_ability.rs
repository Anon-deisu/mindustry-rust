// Source: core/src/mindustry/entities/abilities/SuppressionFieldAbility.java
use std::cell::Cell;
use super::{
    AbilityData, AbilityUnit, StatusFieldWorld,
    energy_field_ability::{circle, circle_outline},
};
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand},
    },
    graphics::{draw::DrawList, layer::Layer, pal::Pal},
};

pub trait SuppressionFieldWorld: StatusFieldWorld {
    fn apply_suppression(
        &mut self,
        owner: &Self::Unit,
        x: f32,
        y: f32,
        range: f32,
        reload: f32,
        max_delay: f32,
        apply_particle_chance: f32,
        effect_color: Color,
    );
}
#[derive(Clone, Debug)]
pub struct SuppressionFieldAbility {
    pub base: AbilityData,
    pub reload: f32,
    pub max_delay: f32,
    pub range: f32,
    pub orb_radius: f32,
    pub orb_mid_scl: f32,
    pub orb_sin_scl: f32,
    pub orb_sin_mag: f32,
    pub color: Color,
    pub layer: f32,
    pub x: f32,
    pub y: f32,
    pub particles: i32,
    pub particle_size: f32,
    pub particle_len: f32,
    pub rotate_scl: f32,
    pub particle_life: f32,
    pub active: bool,
    pub particle_interp: fn(f32) -> f32,
    pub particle_color: Color,
    pub effect_color: Color,
    pub apply_particle_chance: f32,
    pub timer: Cell<f32>,
}
impl Default for SuppressionFieldAbility {
    fn default() -> Self {
        Self {
            base: AbilityData::default(),
            reload: 90.0,
            max_delay: 90.0,
            range: 200.0,
            orb_radius: 4.1,
            orb_mid_scl: 0.33,
            orb_sin_scl: 8.0,
            orb_sin_mag: 1.0,
            color: Pal::SUPPRESS,
            layer: Layer::EFFECT,
            x: 0.0,
            y: 0.0,
            particles: 15,
            particle_size: 4.0,
            particle_len: 7.0,
            rotate_scl: 3.0,
            particle_life: 110.0,
            active: true,
            particle_interp: |f| {
                let v = Mathf::slope(f) - 1.0;
                (1.0 - v * v).sqrt()
            },
            particle_color: Pal::SAP,
            effect_color: Pal::SAP_BULLET,
            apply_particle_chance: 13.0,
            timer: 0.0.into(),
        }
    }
}
impl SuppressionFieldAbility {
    pub fn init(&mut self) {
        if !self.active {
            self.base.display = false;
        }
    }
    pub fn update<W: SuppressionFieldWorld>(
        &self,
        unit: &mut W::Unit,
        world: &mut W,
        delta: f32,
    ) {
        if !self.active {
            return;
        }
        self.timer.set(self.timer.get() + (delta));
        if self.timer.get() >= self.max_delay {
            let (x, y) = unit.position();
            let rx = x + Angles::trnsx_xy(unit.rotation() - 90.0, self.x, self.y);
            let ry = y + Angles::trnsy_xy(unit.rotation() - 90.0, self.x, self.y);
            world.apply_suppression(
                unit,
                rx,
                ry,
                self.range,
                self.reload,
                self.max_delay,
                self.apply_particle_chance,
                self.effect_color,
            );
            self.timer.set(0.0);
        }
    }
    /// Java identityHashCode is a rendering seed supplied by the ability instance owner.
    pub fn draw(
        &self,
        unit: &impl AbilityUnit,
        draw: &mut DrawList,
        time: f32,
        identity_hash: i32,
    ) {
        draw.z = self.layer;
        let radius = self.orb_radius + Mathf::absin(time, self.orb_sin_scl, self.orb_sin_mag);
        let (x, y) = unit.position();
        let rx = x + Angles::trnsx_xy(unit.rotation() - 90.0, self.x, self.y);
        let ry = y + Angles::trnsy_xy(unit.rotation() - 90.0, self.x, self.y);
        let mut rand = Rand::new((unit.id() as i32).wrapping_add(identity_hash) as i64);
        draw.color = self.particle_color;
        for _ in 0..self.particles {
            let fin = (rand.random_max(1.0) + time / self.particle_life) % 1.0;
            let angle = rand.random_max(360.0) + (time / self.rotate_scl + unit.rotation()) % 360.0;
            let length = self.particle_len * (self.particle_interp)(1.0 - fin);
            circle(
                draw,
                rx + Angles::trnsx(angle, length),
                ry + Angles::trnsy(angle, length),
                self.particle_size * Mathf::slope(fin),
            );
        }
        draw.stroke = 2.0;
        draw.color = self.color;
        circle_outline(draw, rx, ry, radius);
        circle(draw, rx, ry, radius * self.orb_mid_scl);
        draw.reset();
    }
}
