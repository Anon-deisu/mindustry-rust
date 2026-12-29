// Source: core/src/mindustry/world/blocks/defense/ForceProjector.java
use super::{lerp_delta, read_f32};
use crate::{
    TeamId,
    arc::{
        graphics::Color,
        math::{Mathf, geom::Intersector},
    },
    entities::entity_pool::EntityHandle,
    graphics::{
        draw::{BlendMode, DrawList, TextureRegion},
        drawf::{fill_poly, line_poly},
        layer::Layer,
    },
    world::{
        Block, Building,
        consumers::{ConsumeCoolant, Consumer, ConsumerRef},
        meta::{BlockFlag, BlockGroup, env},
    },
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct ForceProjector {
    pub timer_use: i32,
    pub phase_use_time: f32,
    pub phase_radius_boost: f32,
    pub phase_shield_boost: f32,
    pub radius: f32,
    pub sides: i32,
    pub shield_rotation: f32,
    pub shield_health: f32,
    pub cooldown_normal: f32,
    pub cooldown_liquid: f32,
    pub cooldown_broken_base: f32,
    pub coolant_consumption: f32,
    pub consume_coolant: bool,
    pub crash_damage_multiplier: f32,
    pub break_sound: String,
    pub hit_sound: String,
    pub hit_sound_volume: f32,
    pub absorb_effect: String,
    pub shield_break_effect: String,
    pub force_shrink_effect: String,
    pub item_consumer: Option<ConsumerRef>,
    pub coolant_consumer: Option<ConsumerRef>,
}
impl ForceProjector {
    pub fn new(block: &mut Block) -> Self {
        let timer_use = block.timers;
        block.timers += 1;
        block.update = true;
        block.solid = true;
        block.group = BlockGroup::Projectors;
        block.has_power = true;
        block.has_liquids = true;
        block.has_items = true;
        block.env_enabled |= env::SPACE;
        block.ambient_sound = "loopShield".into();
        block.ambient_sound_volume = 0.1;
        block.flags = vec![BlockFlag::Shield];
        let coolant = ConsumeCoolant::new(0.1);
        let coolant = block.add_consumer(Consumer::Coolant(coolant));
        {
            let mut base = coolant.base_mut();
            base.booster = true;
            base.optional = true;
            base.update = false;
        }
        Self {
            timer_use,
            phase_use_time: 350.0,
            phase_radius_boost: 80.0,
            phase_shield_boost: 400.0,
            radius: 101.7,
            sides: 6,
            shield_rotation: 0.0,
            shield_health: 700.0,
            cooldown_normal: 1.75,
            cooldown_liquid: 1.5,
            cooldown_broken_base: 0.35,
            coolant_consumption: 0.1,
            consume_coolant: true,
            crash_damage_multiplier: 2.0,
            break_sound: "shieldBreak".into(),
            hit_sound: "shieldHit".into(),
            hit_sound_volume: 0.12,
            absorb_effect: "absorb".into(),
            shield_break_effect: "shieldBreak".into(),
            force_shrink_effect: "forceShrink".into(),
            item_consumer: None,
            coolant_consumer: Some(coolant),
        }
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn init(&mut self, block: &mut Block) {
        block.clip_size = Mathf::max(
            block.clip_size,
            block.size as f32 * 8.0 + (self.radius + self.phase_radius_boost + 3.0) * 2.0,
        );
    }
    pub fn real_radius(&self, phase_heat: f32, radscl: f32) -> f32 {
        (self.radius + phase_heat * self.phase_radius_boost) * radscl
    }
    pub fn shield_capacity(&self, phase_heat: f32) -> f32 {
        self.shield_health + self.phase_shield_boost * phase_heat
    }
    pub fn buildup_for_shield(&self, phase_heat: f32, value: f64) -> f32 {
        Mathf::max(self.shield_capacity(phase_heat) - value as f32, 0.0)
    }
    pub fn remaining_shield(&self, phase_heat: f32, buildup: f32, broken: bool) -> f32 {
        if broken {
            0.0
        } else {
            Mathf::max(self.shield_capacity(phase_heat) - buildup, 0.0)
        }
    }
}

pub trait ShieldBullet {
    fn position(&self) -> (f32, f32);
    fn team(&self) -> TeamId;
    fn absorbable(&self) -> bool;
    fn absorbed(&self) -> bool;
    fn shield_damage(&self) -> f32;
    fn absorb(&mut self) -> std::io::Result<()>;
}
#[derive(Clone, Copy, Debug)]
pub struct ShieldBulletSnapshot {
    pub x: f32,
    pub y: f32,
    pub team: TeamId,
    pub absorbable: bool,
    pub absorbed: bool,
}
pub trait ForceContext {
    fn phase_valid(&self, building: &Building) -> bool;
    fn timer(&mut self, building: &mut Building, timer: i32, interval: f32) -> bool;
    fn consume(&mut self, building: &mut Building);
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool;
    fn reactor_smoke(&mut self, building: &Building);
    /// Applies the active ConsumeCoolant exactly once, returning its current liquid heat capacity.
    fn update_coolant(&mut self, building: &mut Building) -> Option<f32>;
    fn shield_break(&mut self, building: &Building, radius: f32);
    fn force_projector_break_trigger(&mut self, building: &mut Building) -> std::io::Result<()>;
    fn default_team(&self) -> TeamId;
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<EntityHandle>;
    fn bullet(&self, reference: &EntityHandle) -> ShieldBulletSnapshot;
    fn absorb_bullet(&mut self, reference: &EntityHandle, source: &mut Building) -> std::io::Result<()>;
    fn absorbed_bullet(&mut self, bullet: &EntityHandle, hit_sound_volume: f32);
    fn absorbed_bullet_damage(&self, bullet: &EntityHandle) -> f32;
    fn absorb_explosion_effect(&mut self, x: f32, y: f32);
    fn force_shrink(&mut self, building: &Building, radius: f32);
}

pub struct ForceBuild {
    pub base: Building,
    pub broken: bool,
    pub buildup: f32,
    pub radscl: f32,
    pub hit: f32,
    pub warmup: f32,
    pub phase_heat: f32,
}
impl ForceBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base,
            broken: true,
            buildup: 0.0,
            radscl: 0.0,
            hit: 0.0,
            warmup: 0.0,
            phase_heat: 0.0,
        }
    }
    pub fn shield_capacity(&self, block: &ForceProjector) -> f32 {
        block.shield_capacity(self.phase_heat)
    }
    pub fn set_shield(&mut self, block: &ForceProjector, value: f64) {
        self.buildup = block.buildup_for_shield(self.phase_heat, value);
    }
    pub fn real_radius(&self, block: &ForceProjector) -> f32 {
        block.real_radius(self.phase_heat, self.radscl)
    }
    pub fn shield(&self, block: &ForceProjector) -> f32 {
        block.remaining_shield(self.phase_heat, self.buildup, self.broken)
    }
    pub fn shield_fraction(&self, block: &ForceProjector) -> f32 {
        if self.broken {
            0.0
        } else {
            1.0 - self.buildup / self.shield_capacity(block)
        }
    }
    pub fn should_ambient_sound(&self, block: &ForceProjector) -> bool {
        !self.broken && self.real_radius(block) > 1.0
    }
    pub fn in_fog_to(&self, _viewer: TeamId) -> bool {
        false
    }
    pub fn picked_up(&mut self) {
        self.radscl = 0.0;
        self.warmup = 0.0;
    }
    pub fn on_removed(
        &self,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        context: &mut impl ForceContext,
    ) {
        let radius = definition.with_force(|config| self.real_radius(config));
        if !self.broken && radius > 1.0 {
            context.force_shrink(&self.base, radius);
        }
    }
    pub fn update_tile(
        &mut self,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        delta: f32,
        context: &mut impl ForceContext,
    ) -> std::io::Result<()> {
        let phase_valid = context.phase_valid(&self.base);
        self.phase_heat = lerp_delta(
            self.phase_heat,
            if phase_valid { 1.0 } else { 0.0 },
            0.1,
            delta,
        );
        if phase_valid
            && !self.broken
            && {
                let (timer, interval) =
                    definition.with_force(|config| (config.timer_use, config.phase_use_time));
                let interval = interval / self.base.time_scale;
                context.timer(&mut self.base, timer, interval)
            }
            && self.base.efficiency > 0.0
        {
            context.consume(&mut self.base);
        }
        self.radscl = lerp_delta(
            self.radscl,
            if self.broken { 0.0 } else { self.warmup },
            0.05,
            delta,
        );
        if context.chance_delta(
            (self.buildup / definition.with_force(|config| config.shield_health) * 0.1) as f64,
            delta,
        ) {
            context.reactor_smoke(&self.base);
        }
        self.warmup = lerp_delta(self.warmup, self.base.efficiency, 0.1, delta);
        if self.buildup > 0.0 {
            let mut scale = if !self.broken {
                definition.with_force(|config| config.cooldown_normal)
            } else {
                definition.with_force(|config| config.cooldown_broken_base)
            };
            if let Some(heat_capacity) = context.update_coolant(&mut self.base) {
                scale *= definition.with_force(|config| config.cooldown_liquid)
                    * (1.0 + (heat_capacity - 0.4) * 0.9);
            }
            self.buildup -= self.base.delta(delta) * scale;
        }
        if self.broken && self.buildup <= 0.0 {
            self.broken = false;
        }
        if self.buildup >= definition.with_force(|config| self.shield_capacity(config))
            && !self.broken
        {
            self.broken = true;
            self.buildup = definition.with_force(|config| config.shield_health);
            context.shield_break(
                &self.base,
                definition.with_force(|config| self.real_radius(config)),
            );
            if self.base.team != context.default_team() {
                context.force_projector_break_trigger(&mut self.base)?;
            }
        }
        if self.hit > 0.0 {
            self.hit -= 1.0 / 5.0 * delta;
        }
        self.deflect_bullets(definition, context)
    }
    pub fn deflect_bullets(
        &mut self,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        context: &mut impl ForceContext,
    ) -> std::io::Result<()> {
        let radius = definition.with_force(|config| self.real_radius(config));
        if radius > 0.0 && !self.broken {
            for reference in context.bullets_in_rect(
                self.base.x - radius,
                self.base.y - radius,
                radius * 2.0,
                radius * 2.0,
            ) {
                let bullet = context.bullet(&reference);
                if bullet.team != self.base.team
                    && bullet.absorbable
                    && !bullet.absorbed
                    && Intersector::is_in_regular_polygon(
                        definition.with_force(|config| config.sides),
                        self.base.x,
                        self.base.y,
                        definition.with_force(|config| self.real_radius(config)),
                        definition.with_force(|config| config.shield_rotation),
                        bullet.x,
                        bullet.y,
                    )
                {
                    context.absorb_bullet(&reference, &mut self.base)?;
                    context.absorbed_bullet(
                        &reference,
                        definition.with_force(|config| config.hit_sound_volume),
                    );
                    self.hit = 1.0;
                    self.buildup += context.absorbed_bullet_damage(&reference);
                }
            }
        }
        Ok(())
    }
    pub fn absorb_explosion(
        &mut self,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        center_x: f32,
        center_y: f32,
        x: f32,
        y: f32,
        damage: f32,
        effect: &mut (impl FnMut(f32, f32) + ?Sized),
    ) -> bool {
        Self::absorb_explosion_fields(
            definition, self.broken, self.phase_heat, self.radscl, &mut self.hit,
            &mut self.buildup, center_x, center_y, x, y, damage, effect,
        )
    }
    pub(super) fn absorb_explosion_fields(
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        broken: bool,
        phase_heat: f32,
        radscl: f32,
        hit: &mut f32,
        buildup: &mut f32,
        center_x: f32,
        center_y: f32,
        x: f32,
        y: f32,
        damage: f32,
        effect: &mut (impl FnMut(f32, f32) + ?Sized),
    ) -> bool {
        let absorb = !broken && definition.with_force(|config| {
            Intersector::is_in_regular_polygon(
                config.sides,
                center_x,
                center_y,
                config.real_radius(phase_heat, radscl),
                config.shield_rotation,
                x,
                y,
            )
        });
        if absorb {
            effect(x, y);
            *hit = 1.0;
            *buildup += damage * definition.with_force(|config| config.crash_damage_multiplier);
        }
        absorb
    }
    pub fn overwrote(&mut self, previous: &Self) {
        if previous.base.block == self.base.block {
            self.broken = previous.broken;
            self.buildup = previous.buildup;
        }
    }
    pub fn draw_overlay(
        &self,
        block: &ForceProjector,
        top: &TextureRegion,
        team_color: Color,
        animate: bool,
        draw: &mut DrawList,
    ) {
        Self::draw_overlay_fields(
            &self.base,
            block,
            self.buildup,
            self.broken,
            self.radscl,
            self.hit,
            self.phase_heat,
            top,
            team_color,
            animate,
            draw,
        );
    }
    pub fn draw_overlay_fields(
        building: &Building,
        block: &ForceProjector,
        buildup: f32,
        broken: bool,
        radscl: f32,
        hit: f32,
        phase_heat: f32,
        top: &TextureRegion,
        team_color: Color,
        animate: bool,
        draw: &mut DrawList,
    ) {
        if buildup > 0.0 {
            draw.color.a = buildup / block.shield_health * 0.75;
            draw.z = Layer::BLOCK_ADDITIVE;
            draw.blend = BlendMode::Additive;
            draw.sprite(
                &top.name,
                building.x,
                building.y,
                top.width * top.scale,
                top.height * top.scale,
                0.0,
            );
            draw.blend = BlendMode::Normal;
            draw.z = Layer::BLOCK;
            draw.reset();
        }
        Self::draw_shield_fields(
            building, block, broken, radscl, hit, phase_heat, team_color, animate, draw,
        );
    }
    pub fn draw_shield(
        &self,
        block: &ForceProjector,
        team_color: Color,
        animate: bool,
        draw: &mut DrawList,
    ) {
        Self::draw_shield_fields(
            &self.base,
            block,
            self.broken,
            self.radscl,
            self.hit,
            self.phase_heat,
            team_color,
            animate,
            draw,
        );
    }
    pub fn draw_shield_fields(
        building: &Building,
        block: &ForceProjector,
        broken: bool,
        radscl: f32,
        hit: f32,
        phase_heat: f32,
        team_color: Color,
        animate: bool,
        draw: &mut DrawList,
    ) {
        let radius = block.real_radius(phase_heat, radscl);
        if !broken && radius > 0.001 {
            draw.color = team_color;
            draw.color.lerp(Color::WHITE, Mathf::clamp(hit));
            if animate {
                draw.z = Layer::SHIELDS + 0.001 * hit;
            } else {
                draw.z = Layer::SHIELDS;
                draw.stroke = 1.5;
                draw.color.a = 0.09 + Mathf::clamp(0.08 * hit);
            }
            let (x, y) = (building.x, building.y);
            fill_poly(draw, x, y, block.sides, radius, block.shield_rotation);
            if !animate {
                draw.color.a = 1.0;
                line_poly(draw, x, y, block.sides, radius, block.shield_rotation);
            }
        }
        draw.reset();
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&[self.broken as u8])?;
        for value in [self.buildup, self.radscl, self.warmup, self.phase_heat] {
            write.write_all(&value.to_be_bytes())?;
        }
        Ok(())
    }
    pub fn read_state(&mut self, read: &mut impl Read) -> std::io::Result<()> {
        let mut broken = [0];
        read.read_exact(&mut broken)?;
        self.broken = broken[0] != 0;
        self.buildup = read_f32(read)?;
        self.radscl = read_f32(read)?;
        self.warmup = read_f32(read)?;
        self.phase_heat = read_f32(read)?;
        Ok(())
    }
}

impl crate::world::blocks::explosion_shield::ExplosionShield for ForceBuild {
    fn absorb_explosion(
        &mut self,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        center_x: f32,
        center_y: f32,
        x: f32,
        y: f32,
        damage: f32,
        effect: &mut dyn FnMut(f32, f32),
    ) -> bool {
        ForceBuild::absorb_explosion(self, definition, center_x, center_y, x, y, damage, effect)
    }
}
