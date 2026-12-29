// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java
use super::{
    ContinuousLiquidState, ContinuousLiquidTurret, ContinuousState, ContinuousTurret, ItemTurret,
    LaserState, LaserTurret, LiquidTurret, PayloadAmmoState, PayloadAmmoTurret, PowerTurret,
    ReloadTurret, ReloadTurretBuild, item_turret::ItemEntry,
};
use crate::{
    ContentId, EntityId,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    entities::{
        Unit,
        bullet::{BulletDefinition, BulletType},
        pattern::Pattern,
        unit_sorts::UnitSort,
        units::weapon_mount::WeaponTargetRef,
    },
    world::Building,
};
use std::io::{Read, Write};

#[derive(Debug)]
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
    pub fn new(block: &mut crate::world::Block) -> Self {
        let base = ReloadTurret::new(block);
        let timer_target = block.timers;
        block.timers += 1;
        block.liquid_capacity = 20.0;
        block.outlined_icon = 1;
        block.draw_liquid_light = false;
        block.sync = true;
        block.rotate = true;
        block.quick_rotate = false;
        block.draw_arrow = false;
        block.ignore_line_rotation = true;
        block.rotate_draw_editor = false;
        block.visual_rotation_offset = -90.0;
        block.region_rotated1 = 1;
        block.region_rotated2 = 2;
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
    pub fn init(&mut self, block: &mut crate::world::Block) {
        if self.shoot_y == f32::NEG_INFINITY {
            self.shoot_y = block.size as f32 * 4.0;
        }
        if self.elevation < 0.0 {
            self.elevation = block.size as f32 / 2.0;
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
        self.base.base.init(block);
        self.tracking_range = Mathf::max(self.range, self.tracking_range);
    }
    pub(super) fn init_ammo_range(
        &self,
        block: &mut crate::world::Block,
        ammo: &[(ContentId, ContentId)],
        bullets: &[BulletDefinition],
    ) {
        if self.target_ground {
            for &(_, bullet) in ammo {
                block.place_overlap_range = Mathf::max(
                    block.place_overlap_range,
                    self.range + bullets[bullet as usize].range_change + self.place_overlap_margin,
                );
            }
        }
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

#[derive(Debug)]
pub enum TurretDefinition {
    Base(Turret),
    Item(ItemTurret),
    Power(PowerTurret),
    Liquid(LiquidTurret),
    Continuous(ContinuousTurret),
    ContinuousLiquid(ContinuousLiquidTurret),
    Laser(LaserTurret),
    PayloadAmmo(PayloadAmmoTurret),
}
impl std::ops::Deref for TurretDefinition {
    type Target = Turret;
    fn deref(&self) -> &Turret {
        match self {
            Self::Base(v) => v,
            Self::Item(v) => &v.turret,
            Self::Power(v) => &v.turret,
            Self::Liquid(v) => &v.turret,
            Self::Continuous(v) => &v.turret,
            Self::ContinuousLiquid(v) => &v.continuous.turret,
            Self::Laser(v) => &v.power.turret,
            Self::PayloadAmmo(v) => &v.turret,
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
            Self::Continuous(v) => &mut v.turret,
            Self::ContinuousLiquid(v) => &mut v.continuous.turret,
            Self::Laser(v) => &mut v.power.turret,
            Self::PayloadAmmo(v) => &mut v.turret,
        }
    }
}
impl TurretDefinition {
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        self.drawer.visit_block_refs(visitor);
        if let Self::PayloadAmmo(config) = self {
            config.visit_block_refs(visitor);
        }
    }
}

#[derive(Clone, Debug)]
pub struct TurretPlayerControl {
    pub player: EntityId,
    pub aim: Vec2,
    pub shooting: bool,
}
/// Turret.BulletEntry retains the source pooled Bullet allocation, not its resettable entity ID.
#[derive(Clone, Debug)]
pub struct BulletEntry {
    pub bullet: crate::entities::entity_pool::EntityHandle,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub life: f32,
}
#[derive(Clone, Debug, Default)]
pub enum TurretSpecialState {
    #[default]
    Base,
    Continuous(ContinuousState),
    ContinuousLiquid(ContinuousLiquidState),
    Laser(LaserState),
    PayloadAmmo(PayloadAmmoState),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurretTargetId {
    Entity(WeaponTargetRef),
    Fire(crate::entities::entity_pool::EntityHandle),
}
/// TurretBuild.soundLoop captures its source and base volume when the
/// building is constructed, not on every lookup of the mutable definition.
#[derive(Clone, Debug)]
pub struct TurretLoop {
    pub name: String,
    pub base_volume: f32,
}

#[derive(Clone, Debug)]
pub enum TurretEvent {
    Sound {
        name: String,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
    Ambient {
        name: String,
        x: f32,
        y: f32,
        volume: f32,
    },
    Loop {
        object: u64,
        source: TurretLoop,
        x: f32,
        y: f32,
        playing: bool,
        volume_scl: f32,
    },
    StopLoop {
        object: u64,
    },
    Shake {
        x: f32,
        y: f32,
        intensity: f32,
    },
    Trigger(String),
}

#[derive(Clone)]
pub struct TurretBuild {
    pub special: TurretSpecialState,
    pub control_unit_id: EntityId,
    pub base: ReloadTurretBuild,
    pub recoil_offset: Vec2,
    /// hasAmmo may promote a different entry, even during a status query.
    pub ammo: std::cell::RefCell<Vec<ItemEntry>>,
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
    pub sound_loop: Option<TurretLoop>,
    pub events: Vec<TurretEvent>,
}
impl Default for TurretBuild {
    fn default() -> Self {
        Self {
            special: TurretSpecialState::Base,
            control_unit_id: crate::entities::entity_group::next_id(),
            base: ReloadTurretBuild::default(),
            recoil_offset: Vec2::ZERO,
            ammo: Default::default(),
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
            sound_loop: None,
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
    pub fn write_state(
        &self,
        config: &TurretDefinition,
        output: &mut impl Write,
    ) -> std::io::Result<()> {
        if let TurretDefinition::Item(config) = config {
            return config.write_state(self, output);
        }
        self.write_base(output)?;
        match &self.special {
            TurretSpecialState::Continuous(state) => state.write_state(output)?,
            TurretSpecialState::ContinuousLiquid(state) => state.continuous.write_state(output)?,
            TurretSpecialState::PayloadAmmo(state) => state.write_state(output)?,
            _ => {}
        }
        Ok(())
    }
    pub fn read_state_mapped(
        &mut self,
        config: &TurretDefinition,
        input: &mut impl Read,
        revision: i8,
        resolve_item: impl FnMut(ContentId) -> Option<ContentId>,
        resolve_payload: impl FnMut(
            crate::ctype::ContentType,
            ContentId,
        ) -> Option<crate::world::blocks::payloads::PayloadContent>,
    ) -> std::io::Result<()> {
        if let TurretDefinition::Item(config) = config {
            return config.read_state_mapped(self, input, revision, resolve_item);
        }
        self.read_base(input, revision)?;
        match (&mut self.special, config) {
            (TurretSpecialState::Continuous(state), _) => state.read_state(input, revision)?,
            (TurretSpecialState::ContinuousLiquid(state), _) => {
                state.continuous.read_state(input, revision)?
            }
            (TurretSpecialState::PayloadAmmo(state), TurretDefinition::PayloadAmmo(config)) => {
                state.read_state(config, input, resolve_payload)?
            }
            _ => {}
        }
        Ok(())
    }
    pub fn new(config: &TurretDefinition, block: &crate::world::Block) -> Self {
        Self {
            sound_loop: (config.loop_sound != "none").then(|| TurretLoop {
                name: config.loop_sound.clone(),
                base_volume: config.loop_sound_volume,
            }),
            special: match config {
                TurretDefinition::Continuous(_) => {
                    TurretSpecialState::Continuous(ContinuousState::new(block))
                }
                TurretDefinition::ContinuousLiquid(_) => {
                    TurretSpecialState::ContinuousLiquid(ContinuousLiquidState::new(block))
                }
                TurretDefinition::Laser(_) => TurretSpecialState::Laser(LaserState::default()),
                TurretDefinition::PayloadAmmo(_) => {
                    TurretSpecialState::PayloadAmmo(PayloadAmmoState::default())
                }
                _ => TurretSpecialState::Base,
            },
            ..Self::default()
        }
    }
    pub fn charging(&self, config: &Turret) -> bool {
        self.queued_bullets > 0 && config.shoot.base().first_shot_delay > 0.0
    }
    pub(super) fn fog_range_change(
        &self,
        config: &TurretDefinition,
        building: &Building,
        combat: &crate::entities::CombatWorld,
        cheating: bool,
    ) -> f32 {
        if self.has_ammo(config, building, combat, cheating) {
            combat.bullet_types[self.peek_ammo(config, building).unwrap() as usize].range_change
        } else {
            0.0
        }
    }
    /// lastRangeChange detects transitions; loading and drawing sample the current ammo.
    pub fn fog_radius(
        &self,
        config: &TurretDefinition,
        building: &Building,
        combat: &crate::entities::CombatWorld,
        cheating: bool,
    ) -> f32 {
        (config.range + self.fog_range_change(config, building, combat, cheating)) / 8.0
            * config.fog_radius_multiplier
    }
    pub fn logic_controlled(&self) -> bool {
        self.logic_control_time > 0.0
    }
    pub fn controlled(&self) -> bool {
        self.player_control.is_some()
    }
    pub fn should_consume(&self, config: &TurretDefinition, building: &Building) -> bool {
        match &self.special {
            TurretSpecialState::Continuous(_) => self.is_shooting,
            TurretSpecialState::ContinuousLiquid(state) => state.should_consume(self.is_shooting),
            TurretSpecialState::Laser(state) => state.should_consume(
                (self.target.is_some() || self.was_shooting)
                    && building.enabled
                    && self.activation_timer <= 0.0,
                self.is_shooting,
            ),
            _ => self.is_shooting || self.reload_counter < config.reload,
        }
    }
    pub fn can_consume(
        &self,
        config: &TurretDefinition,
        building: &Building,
        combat: &crate::entities::CombatWorld,
    ) -> bool {
        if let (
            TurretDefinition::ContinuousLiquid(config),
            TurretSpecialState::ContinuousLiquid(state),
        ) = (config, &self.special)
        {
            if !state.has_correct_ammo(config, building, combat) {
                return false;
            }
        }
        !(config.heat_requirement > 0.0 && self.heat_req <= 0.0)
            && building.potential_efficiency > 0.0
    }
    pub fn current_item(&self) -> Option<ContentId> {
        self.ammo.borrow().last().map(|entry| entry.item)
    }
    pub fn peek_ammo(&self, config: &TurretDefinition, building: &Building) -> Option<ContentId> {
        match config {
            TurretDefinition::Item(c) => self.current_item().and_then(|item| c.bullet(item)),
            TurretDefinition::Power(c) => Some(c.shoot_type),
            TurretDefinition::Liquid(c) => c.bullet(building.liquids.as_ref().unwrap().current()),
            TurretDefinition::Continuous(c) => Some(c.shoot_type),
            TurretDefinition::ContinuousLiquid(c) => {
                c.bullet(building.liquids.as_ref().unwrap().current())
            }
            TurretDefinition::Laser(c) => Some(c.shoot_type),
            TurretDefinition::PayloadAmmo(c) => {
                let TurretSpecialState::PayloadAmmo(state) = &self.special else {
                    unreachable!()
                };
                state.peek_ammo(c)
            }
            TurretDefinition::Base(_) => None,
        }
    }
    pub fn has_ammo(
        &self,
        config: &TurretDefinition,
        building: &Building,
        combat: &crate::entities::CombatWorld,
        cheating: bool,
    ) -> bool {
        match config {
            TurretDefinition::Power(_) | TurretDefinition::Laser(_) => true,
            TurretDefinition::Continuous(_) => self.can_consume(config, building, combat),
            TurretDefinition::ContinuousLiquid(c) => {
                let TurretSpecialState::ContinuousLiquid(state) = &self.special else {
                    unreachable!()
                };
                state.has_ammo(c, building, combat)
            }
            TurretDefinition::PayloadAmmo(_) => {
                let TurretSpecialState::PayloadAmmo(state) = &self.special else {
                    unreachable!()
                };
                state.has_ammo()
            }
            TurretDefinition::Liquid(_) => self.peek_ammo(config, building).is_some_and(|id| {
                building.liquids.as_ref().unwrap().current_amount()
                    >= 1.0 / combat.bullet_types[id as usize].ammo_multiplier
            }),
            _ => {
                let mut ammo = self.ammo.borrow_mut();
                if ammo.len() >= 2 && ammo.last().unwrap().amount < config.ammo_per_shot {
                    if let Some(index) = ammo
                        .iter()
                        .position(|entry| entry.amount >= config.ammo_per_shot)
                    {
                        let last = ammo.len() - 1;
                        ammo.swap(index, last);
                    }
                }
                self.can_consume(config, building, combat)
                    && ammo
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
        if let TurretDefinition::PayloadAmmo(config) = config {
            let TurretSpecialState::PayloadAmmo(state) = &mut self.special else {
                unreachable!()
            };
            return state.use_ammo(config).unwrap();
        }
        if cheating {
            return bullet;
        }
        match config {
            TurretDefinition::Power(_)
            | TurretDefinition::Laser(_)
            | TurretDefinition::Continuous(_)
            | TurretDefinition::ContinuousLiquid(_) => {}
            TurretDefinition::Liquid(_) => {
                let liquid = building.liquids.as_ref().unwrap().current();
                building
                    .liquids
                    .as_mut()
                    .unwrap()
                    .remove(liquid, 1.0 / bullets[bullet as usize].ammo_multiplier);
            }
            _ => {
                let ammo = self.ammo.get_mut();
                let entry = ammo.last_mut().unwrap();
                entry.amount -= config.ammo_per_shot;
                if entry.amount <= 0 {
                    ammo.pop();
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
    pub fn progress(&self, config: &TurretDefinition) -> f32 {
        if let TurretDefinition::Laser(config) = config {
            config.progress(self.reload_counter)
        } else {
            Mathf::clamp(self.reload_counter / config.reload)
        }
    }
    /// Between turret updates a player can acquire or release the proxy.
    /// Both control overloads test its current controller at the call site.
    pub(super) fn begin_logic_shoot(
        &mut self,
        units: &crate::entities::UnitWorld,
        shooting: f64,
    ) -> bool {
        if units
            .block_units
            .get(&self.control_unit_id)
            .is_some_and(|proxy| proxy.unit.is_player())
        {
            return false;
        }
        self.logic_control_time = Turret::LOGIC_CONTROL_COOLDOWN;
        self.logic_shooting = !(shooting.abs() <= f64::from(Mathf::FLOAT_ROUNDING_ERROR));
        true
    }
    pub fn control_shoot(
        &mut self,
        units: &crate::entities::UnitWorld,
        x: f32,
        y: f32,
        shooting: f64,
    ) {
        if self.begin_logic_shoot(units, shooting) {
            self.target_pos = Vec2::new(x * 8.0, y * 8.0);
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

impl crate::world::blocks::control_block::ControlBlock for TurretBuild {
    fn unit_id(&self) -> Option<crate::EntityId> {
        Some(self.control_unit_id)
    }
}

impl crate::world::blocks::rot_block::RotBlock for TurretBuild {
    fn build_rotation(&self, _building: &Building) -> f32 {
        self.base.build_rotation()
    }
}
