// Source: core/src/mindustry/world/blocks/units/RepairTurret.java
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rect, Vec2},
    },
    core::World,
    entities::{Unit, UnitCombatAccess, unit_ref::UnitRef},
    graphics::draw::TextureRegion,
    world::{
        Block, Building,
        meta::{BlockFlag, BlockGroup, BlockStatus, env},
    },
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct RepairTurret {
    pub timer_target: i32,
    pub timer_effect: i32,
    pub repair_radius: f32,
    pub repair_speed: f32,
    pub power_use: f32,
    pub length: f32,
    pub beam_width: f32,
    pub pulse_radius: f32,
    pub pulse_stroke: f32,
    pub accept_coolant: bool,
    pub coolant_use: f32,
    pub cool_effect: String,
    pub coolant_multiplier: f32,
    pub base_region: Option<TextureRegion>,
    pub laser: Option<TextureRegion>,
    pub laser_end: Option<TextureRegion>,
    pub laser_top: Option<TextureRegion>,
    pub laser_top_end: Option<TextureRegion>,
    pub laser_color: Color,
    pub laser_top_color: Color,
}
impl RepairTurret {
    pub fn new(block: &mut Block) -> Self {
        let timer_target = block.timers;
        block.timers += 1;
        let timer_effect = block.timers;
        block.timers += 1;
        block.update = true;
        block.solid = true;
        block.flags = vec![BlockFlag::Repair];
        block.has_power = true;
        block.outline_icon = true;
        block.group = BlockGroup::Projectors;
        block.env_enabled |= env::SPACE;
        block.ambient_sound = "beamHeal".into();
        block.ambient_sound_volume = 1.0;
        Self {
            timer_target,
            timer_effect,
            repair_radius: 50.0,
            repair_speed: 0.3,
            power_use: 0.0,
            length: 5.0,
            beam_width: 1.0,
            pulse_radius: 6.0,
            pulse_stroke: 2.0,
            accept_coolant: false,
            coolant_use: 0.5,
            cool_effect: "fuelburn".into(),
            coolant_multiplier: 1.0,
            base_region: None,
            laser: None,
            laser_end: None,
            laser_top: None,
            laser_top_end: None,
            laser_color: Color::value_of("98ffa9").unwrap(),
            laser_top_color: Color::WHITE,
        }
    }
}

pub struct RepairPointBuild {
    pub target: Option<UnitRef>,
    pub offset: Vec2,
    pub last_end: Vec2,
    pub strength: f32,
    pub rotation: f32,
}
impl Default for RepairPointBuild {
    fn default() -> Self {
        Self {
            target: None,
            offset: Vec2::ZERO,
            last_end: Vec2::ZERO,
            strength: 0.0,
            rotation: 90.0,
        }
    }
}
impl RepairPointBuild {
    pub fn should_consume(&self, building: &Building) -> bool {
        self.target.is_some() && building.enabled
    }
    pub fn should_ambient_sound(&self, building: &Building) -> bool {
        self.target.is_some() && building.efficiency > 0.0
    }
    pub fn status(&self, building: &Building, tick: f64) -> BlockStatus {
        if Mathf::equal_tolerance(building.potential_efficiency, 0.0, 0.01) {
            BlockStatus::NoInput
        } else {
            building.status(tick, self.should_consume(building), true)
        }
    }
    pub fn update_tile(
        &mut self,
        building: &mut Building,
        world: &mut World,
        units: &mut UnitCombatAccess<'_>,
        delta: f32,
        mut detached_unit: Option<&mut Unit>,
    ) {
        let definition = world.defense.blocks[&building.block.object_id()].clone();
        let definition = definition.borrow();
        let crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(config) =
            &*definition
        else {
            unreachable!()
        };
        let radius = config.repair_radius;
        let repair_speed = config.repair_speed;
        let timer_target = config.timer_target;
        let multiplier = if config.accept_coolant {
            1.0 + world.liquids[building.liquids.as_ref().unwrap().current() as usize].heat_capacity
                * config.coolant_multiplier
                * building.optional_efficiency
        } else {
            1.0
        };
        drop(definition);
        if let Some(target) = &self.target {
            let unit = units.resolve_ref(world, target, detached_unit.as_deref());
            if unit.dead
                || Mathf::dst(unit.x, unit.y, building.x, building.y) - unit.hit_size / 2.0 > radius
                || unit.health >= unit.max_health
            {
                self.target = None;
            }
        }
        if self.target.is_none() {
            self.offset.set_zero();
        }
        let mut healed = false;
        if let Some(target) = &self.target {
            if building.efficiency > 0.0 {
                let unit = units.resolve_ref_mut(world, target, detached_unit.as_deref_mut());
                let angle = Angles::angle_between(
                    building.x,
                    building.y,
                    unit.x + self.offset.x,
                    unit.y + self.offset.y,
                );
                if Angles::angle_dist(angle, self.rotation) < 30.0 {
                    healed = true;
                    unit.heal(repair_speed * self.strength * building.edelta(delta) * multiplier);
                }
                self.rotation = Mathf::slerp_delta(
                    self.rotation,
                    angle,
                    0.5 * building.efficiency * building.time_scale,
                    delta,
                );
            }
        }
        // The source passes 0.08 * Time.delta into lerpDelta itself.
        self.strength = Mathf::lerp_delta(
            self.strength,
            if healed { 1.0 } else { 0.0 },
            0.08 * delta,
            delta,
        );
        if building.timer(timer_target as usize, 20.0, world.time) {
            self.target = None;
            let mut distance = 0.0;
            for reference in units.units_in_rect(
                world,
                Some(building.team),
                Rect::new(
                    building.x - radius,
                    building.y - radius,
                    radius * 2.0,
                    radius * 2.0,
                ),
                detached_unit.as_deref(),
            ) {
                let unit = units.resolve_ref(world, &reference, detached_unit.as_deref());
                if !unit.within(building.x, building.y, radius + unit.hit_size / 2.0)
                    || !unit.is_valid()
                    || !unit.health_comp.damaged()
                {
                    continue;
                }
                let candidate = Mathf::dst2(unit.x, unit.y, building.x, building.y);
                if self.target.is_none() || candidate < distance {
                    self.target = Some(reference);
                    distance = candidate;
                }
            }
        }
    }
    pub fn write_state(&self, output: &mut impl Write) -> std::io::Result<()> {
        output.write_all(&self.rotation.to_be_bytes())
    }
    pub fn read_state(&mut self, input: &mut impl Read, revision: i8) -> std::io::Result<()> {
        if revision >= 1 {
            self.rotation = crate::world::blocks::defense::read_f32(input)?;
        }
        Ok(())
    }
}

impl crate::world::blocks::rot_block::RotBlock for RepairPointBuild {
    fn build_rotation(&self, _building: &Building) -> f32 {
        self.rotation
    }
}
