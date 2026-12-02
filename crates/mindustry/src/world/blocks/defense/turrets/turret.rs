// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java
use super::{
    ItemTurret, LiquidTurret, PowerTurret, ReloadTurret, ReloadTurretBuild, item_turret::ItemEntry,
};
use crate::{
    ContentId, EntityId,
    arc::{graphics::Color, math::Vec2},
    entities::{
        Unit,
        bullet::{BulletDefinition, BulletType},
        pattern::Pattern,
        unit_sorts::UnitSort,
        units::weapon_mount::WeaponTargetId,
    },
    world::Building,
};
use std::io::{Read, Write};

#[derive(Clone, Debug)]
pub struct Turret {
    pub drawer: crate::world::draw::Drawer,
    pub base: ReloadTurret,
    pub timer_target: i32,
    pub target_interval: f32,
    pub new_target_interval: f32,
    pub max_ammo: i32,
    pub ammo_per_shot: i32,
    pub consume_ammo_once: bool,
    pub heat_requirement: f32,
    pub max_heat_efficiency: f32,
    pub inaccuracy: f32,
    pub velocity_rnd: f32,
    pub extra_velocity: f32,
    pub life_rnd: f32,
    pub extra_life: f32,
    pub scale_lifetime_offset: f32,
    pub shoot_cone: f32,
    pub shoot_x: f32,
    pub shoot_y: f32,
    pub x_rand: f32,
    pub draw_min_range: bool,
    pub tracking_range: f32,
    pub min_range: f32,
    pub min_warmup: f32,
    pub accurate_delay: bool,
    pub move_while_charging: bool,
    pub reload_while_charging: bool,
    pub warmup_maintain_time: f32,
    pub shoot: Pattern,
    pub target_air: bool,
    pub target_ground: bool,
    pub target_blocks: bool,
    pub target_healing: bool,
    pub player_controllable: bool,
    pub display_ammo_multiplier: bool,
    pub target_under_blocks: bool,
    pub always_shooting: bool,
    pub predict_target: bool,
    pub unit_sort: UnitSort,
    pub unit_filter: fn(&Unit) -> bool,
    pub building_filter: fn(&Building) -> bool,
    pub heat_color: Color,
    pub shoot_effect: Option<String>,
    pub smoke_effect: Option<String>,
    pub ammo_use_effect: String,
    pub shoot_sound: String,
    pub shoot_sound_volume: f32,
    pub charge_sound: String,
    pub loop_sound: String,
    pub loop_sound_volume: f32,
    pub sound_pitch_min: f32,
    pub sound_pitch_max: f32,
    pub ammo_eject_back: f32,
    pub shoot_warmup_speed: f32,
    pub linear_warmup: bool,
    pub recoil: f32,
    pub recoils: i32,
    pub recoil_time: f32,
    pub recoil_pow: f32,
    pub cooldown_time: f32,
    pub elevation: f32,
    pub shake: f32,
}
impl std::ops::Deref for Turret {
    type Target = ReloadTurret;
    fn deref(&self) -> &ReloadTurret {
        &self.base
    }
}
impl std::ops::DerefMut for Turret {
    fn deref_mut(&mut self) -> &mut ReloadTurret {
        &mut self.base
    }
}
impl Turret {
    pub const LOGIC_CONTROL_COOLDOWN: f32 = 120.0;
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut base = ReloadTurret::new(id, name);
        let timer_target = base.block.timers;
        base.block.timers += 1;
        base.block.liquid_capacity = 20.0;
        base.block.outlined_icon = 1;
        base.block.draw_liquid_light = false;
        base.block.sync = true;
        base.block.rotate = true;
        base.block.quick_rotate = false;
        base.block.draw_arrow = false;
        base.block.ignore_line_rotation = true;
        base.block.rotate_draw_editor = false;
        base.block.visual_rotation_offset = -90.0;
        base.block.region_rotated1 = 1;
        base.block.region_rotated2 = 2;
        Self {
            drawer: crate::world::draw::DrawTurret::default().into(),
            base,
            timer_target,
            target_interval: 20.0,
            new_target_interval: -1.0,
            max_ammo: 30,
            ammo_per_shot: 1,
            consume_ammo_once: true,
            heat_requirement: -1.0,
            max_heat_efficiency: 3.0,
            inaccuracy: 0.0,
            velocity_rnd: 0.0,
            extra_velocity: 0.0,
            life_rnd: 0.0,
            extra_life: 0.0,
            scale_lifetime_offset: 0.0,
            shoot_cone: 8.0,
            shoot_x: 0.0,
            shoot_y: f32::NEG_INFINITY,
            x_rand: 0.0,
            draw_min_range: false,
            tracking_range: 0.0,
            min_range: 0.0,
            min_warmup: 0.0,
            accurate_delay: true,
            move_while_charging: true,
            reload_while_charging: true,
            warmup_maintain_time: 0.0,
            shoot: Pattern::default(),
            target_air: true,
            target_ground: true,
            target_blocks: true,
            target_healing: false,
            player_controllable: true,
            display_ammo_multiplier: true,
            target_under_blocks: true,
            always_shooting: false,
            predict_target: true,
            unit_sort: UnitSort::Closest,
            unit_filter: |_| true,
            building_filter: |_| true,
            heat_color: Color::rgba8888(0xab3400ff),
            shoot_effect: None,
            smoke_effect: None,
            ammo_use_effect: "none".into(),
            shoot_sound: "shootDuo".into(),
            shoot_sound_volume: 1.0,
            charge_sound: "none".into(),
            loop_sound: "none".into(),
            loop_sound_volume: 0.5,
            sound_pitch_min: 0.9,
            sound_pitch_max: 1.1,
            ammo_eject_back: 1.0,
            shoot_warmup_speed: 0.1,
            linear_warmup: false,
            recoil: 1.0,
            recoils: -1,
            recoil_time: -1.0,
            recoil_pow: 1.8,
            cooldown_time: 20.0,
            elevation: -1.0,
            shake: 0.0,
        }
    }
    pub fn init(&mut self) {
        if self.shoot_y == f32::NEG_INFINITY {
            self.shoot_y = self.block.size as f32 * 4.0;
        }
        if self.elevation < 0.0 {
            self.elevation = self.block.size as f32 / 2.0;
        }
        if self.recoil_time < 0.0 {
            self.recoil_time = self.reload;
        }
        if self.cooldown_time < 0.0 {
            self.cooldown_time = self.reload;
        }
        if self.new_target_interval <= 0.0 {
            self.new_target_interval = self.target_interval;
        }
        if !self.target_ground {
            self.disable_overlap_check = true;
        }
        self.base.base.init();
        self.tracking_range = self.range.max(self.tracking_range);
    }
    pub fn limit_range(&self, bullet: &mut BulletType, margin: f32) {
        bullet.lifetime =
            (bullet.range_change + self.range + margin + bullet.extra_range_margin + 10.0)
                / bullet.speed;
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug)]
pub enum TurretDefinition {
    Base(Turret),
    Item(ItemTurret),
    Power(PowerTurret),
    Liquid(LiquidTurret),
}
impl std::ops::Deref for TurretDefinition {
    type Target = Turret;
    fn deref(&self) -> &Turret {
        match self {
            Self::Base(v) => v,
            Self::Item(v) => &v.turret,
            Self::Power(v) => &v.turret,
            Self::Liquid(v) => &v.turret,
        }
    }
}
impl std::ops::DerefMut for TurretDefinition {
    fn deref_mut(&mut self) -> &mut Turret {
        match self {
            Self::Base(v) => v,
            Self::Item(v) => &mut v.turret,
            Self::Power(v) => &mut v.turret,
            Self::Liquid(v) => &mut v.turret,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TurretPlayerControl {
    pub player: EntityId,
    pub aim: Vec2,
    pub shooting: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurretTargetId {
    Entity(WeaponTargetId),
    Fire(EntityId),
}
#[derive(Clone, Debug)]
pub enum TurretEvent {
    Beam {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        target: Vec2,
    },
    Effect {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
    },
    Sound {
        name: String,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
    Loop {
        building: EntityId,
        name: String,
        x: f32,
        y: f32,
        playing: bool,
        volume: f32,
    },
    Shake {
        x: f32,
        y: f32,
        intensity: f32,
    },
    Trigger(String),
    FogChanged(EntityId),
}

#[derive(Clone)]
pub struct TurretBuild {
    pub block: ContentId,
    pub control_unit_id:EntityId,
    pub base: ReloadTurretBuild,
    pub recoil_offset: Vec2,
    pub ammo: Vec<ItemEntry>,
    pub total_ammo: i32,
    pub cur_recoil: f32,
    pub heat: f32,
    pub logic_control_time: f32,
    pub cur_recoils: Option<Vec<f32>>,
    pub shoot_warmup: f32,
    pub charge: f32,
    pub warmup_hold: f32,
    pub total_shots: i32,
    pub barrel_counter: i32,
    pub logic_shooting: bool,
    pub target: Option<TurretTargetId>,
    pub target_pos: Vec2,
    pub player_control: Option<TurretPlayerControl>,
    pub was_shooting: bool,
    pub is_shooting: bool,
    pub queued_bullets: i32,
    pub heat_req: f32,
    pub side_heat: [f32; 4],
    pub last_range_change: f32,
    pub events: Vec<TurretEvent>,
}
impl Default for TurretBuild {
    fn default() -> Self {
        Self {
            block: -1,
            control_unit_id:crate::entities::entity_group::next_id(),
            base: ReloadTurretBuild::default(),
            recoil_offset: Vec2::ZERO,
            ammo: Vec::new(),
            total_ammo: 0,
            cur_recoil: 0.0,
            heat: 0.0,
            logic_control_time: -1.0,
            cur_recoils: None,
            shoot_warmup: 0.0,
            charge: 0.0,
            warmup_hold: 0.0,
            total_shots: 0,
            barrel_counter: 0,
            logic_shooting: false,
            target: None,
            target_pos: Vec2::ZERO,
            player_control: None,
            was_shooting: false,
            is_shooting: false,
            queued_bullets: 0,
            heat_req: 0.0,
            side_heat: [0.0; 4],
            last_range_change: 0.0,
            events: Vec::new(),
        }
    }
}
impl std::ops::Deref for TurretBuild {
    type Target = ReloadTurretBuild;
    fn deref(&self) -> &ReloadTurretBuild {
        &self.base
    }
}
impl std::ops::DerefMut for TurretBuild {
    fn deref_mut(&mut self) -> &mut ReloadTurretBuild {
        &mut self.base
    }
}
impl std::fmt::Debug for TurretBuild {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TurretBuild")
            .field("base", &self.base)
            .field("ammo", &self.ammo)
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}
impl TurretBuild {
    pub fn charging(&self, config: &Turret) -> bool {
        self.queued_bullets > 0 && config.shoot.base().first_shot_delay > 0.0
    }
    pub fn logic_controlled(&self) -> bool {
        self.logic_control_time > 0.0
    }
    pub fn controlled(&self) -> bool {
        self.player_control.is_some()
    }
    pub fn should_consume(&self, config: &Turret) -> bool {
        self.is_shooting || self.reload_counter < config.reload
    }
    pub fn can_consume(&self, config: &Turret, building: &Building) -> bool {
        !(config.heat_requirement > 0.0 && self.heat_req <= 0.0)
            && building.potential_efficiency > 0.0
    }
    pub fn peek_ammo(&self, config: &TurretDefinition, building: &Building) -> Option<ContentId> {
        match config {
            TurretDefinition::Item(c) => self.ammo.last().and_then(|entry| c.bullet(entry.item)),
            TurretDefinition::Power(c) => Some(c.shoot_type),
            TurretDefinition::Liquid(c) => c.bullet(building.liquids.as_ref().unwrap().current()),
            TurretDefinition::Base(_) => None,
        }
    }
    pub fn has_ammo(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        bullets: &[BulletDefinition],
        cheating: bool,
    ) -> bool {
        match config {
            TurretDefinition::Power(_) => true,
            TurretDefinition::Liquid(_) => self.peek_ammo(config, building).is_some_and(|id| {
                building.liquids.as_ref().unwrap().current_amount()
                    >= 1.0 / bullets[id as usize].ammo_multiplier
            }),
            _ => {
                if self.ammo.len() >= 2 && self.ammo.last().unwrap().amount < config.ammo_per_shot {
                    if let Some(index) = self
                        .ammo
                        .iter()
                        .position(|entry| entry.amount >= config.ammo_per_shot)
                    {
                        let last = self.ammo.len() - 1;
                        self.ammo.swap(index, last);
                    }
                }
                self.can_consume(config, building)
                    && self
                        .ammo
                        .last()
                        .is_some_and(|entry| entry.amount >= config.ammo_per_shot || cheating)
            }
        }
    }
    pub fn use_ammo(
        &mut self,
        config: &TurretDefinition,
        building: &mut Building,
        bullets: &[BulletDefinition],
        cheating: bool,
    ) -> ContentId {
        let bullet = self.peek_ammo(config, building).unwrap();
        if cheating {
            return bullet;
        }
        match config {
            TurretDefinition::Power(_) => {}
            TurretDefinition::Liquid(_) => {
                let liquid = building.liquids.as_ref().unwrap().current();
                building
                    .liquids
                    .as_mut()
                    .unwrap()
                    .remove(liquid, 1.0 / bullets[bullet as usize].ammo_multiplier);
            }
            _ => {
                let entry = self.ammo.last_mut().unwrap();
                entry.amount -= config.ammo_per_shot;
                if entry.amount <= 0 {
                    self.ammo.pop();
                }
                self.total_ammo = (self.total_ammo - config.ammo_per_shot).max(0);
            }
        }
        bullet
    }
    pub fn range(
        &self,
        config: &TurretDefinition,
        building: &Building,
        bullets: &[BulletDefinition],
    ) -> f32 {
        config.range
            + self
                .peek_ammo(config, building)
                .map_or(0.0, |id| bullets[id as usize].range_change)
    }
    pub fn min_range(
        &self,
        config: &TurretDefinition,
        building: &Building,
        bullets: &[BulletDefinition],
    ) -> f32 {
        config.min_range
            + self
                .peek_ammo(config, building)
                .map_or(0.0, |id| bullets[id as usize].min_range_change)
    }
    pub fn progress(&self, config: &Turret) -> f32 {
        (self.reload_counter / config.reload).clamp(0.0, 1.0)
    }
    pub fn control_shoot(&mut self, x: f32, y: f32, shooting: bool) {
        if !self.controlled() {
            self.target_pos = Vec2::new(x * 8.0, y * 8.0);
            self.logic_control_time = Turret::LOGIC_CONTROL_COOLDOWN;
            self.logic_shooting = shooting;
        }
    }
    pub fn write_base(&self, output: &mut impl Write) -> std::io::Result<()> {
        output.write_all(&self.reload_counter.to_be_bytes())?;
        output.write_all(&self.rotation.to_be_bytes())
    }
    pub fn read_base(&mut self, input: &mut impl Read, revision: i8) -> std::io::Result<()> {
        if revision >= 1 {
            self.reload_counter = super::super::read_f32(input)?;
            self.rotation = super::super::read_f32(input)?;
        }
        Ok(())
    }
}
