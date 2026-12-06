// Source: core/src/mindustry/type/UnitType.java
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::{ContentType, UnlockableContent},
    graphics::{layer::Layer, pal::Pal},
    type_::{ItemStack, weapon_array::WeaponArray},
    world::meta::{BlockFlag, env},
};
use std::collections::HashSet;

/// Source configuration-class identity, separate from the generated entity constructor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnitTypeClass {
    Unit,
    Erekir,
    Tank,
    Missile,
    Neoplasm,
}
impl UnitTypeClass {
    pub const fn is_erekir(self) -> bool {
        matches!(self, Self::Erekir | Self::Tank)
    }
}

/// UnitTypes.java's concrete drawBody override, independent of the entity class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnitBodyDraw {
    Default,
    SpinSprite,
}

/// Exact generated entity families selected by UnitTypes.java @EntityDef declarations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnitEntityKind {
    Unit,
    Mech,
    Legs,
    WaterMove,
    WaterCrawl,
    Payload,
    TimedKill,
    Tank,
    ElevationMove,
    BuildingTetherPayload,
    Crawl,
    Block,
    TargetDummy,
    Segment,
}

/// Typed factory selection consumed by the canonical AI owner, not a controller implementation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControllerFactory {
    Ground,
    Flying,
    Boost,
    Command,
    Missile,
    Suicide,
    Defender,
    FlyingFollow,
    Hug,
    Cargo,
    Assembler,
    Repair,
    Miner,
    None,
    Builder {
        always_flee: bool,
        flee_range: f32,
        only_assist: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ControllerSelection {
    Default,
    Always(ControllerFactory),
    AiTeamOrCommand(ControllerFactory),
}

#[derive(Clone, Copy, Debug)]
pub struct UnitEngine {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub rotation: f32,
    pub color: Option<Color>,
}
impl UnitEngine {
    pub const fn new(x: f32, y: f32, radius: f32, rotation: f32) -> Self {
        Self {
            x,
            y,
            radius,
            rotation,
            color: None,
        }
    }
}

#[derive(Clone)]
pub struct UnitType {
    pub unlockable: UnlockableContent,
    pub(super) type_class: UnitTypeClass,
    pub body_draw: UnitBodyDraw,
    pub env_required: i32,
    pub env_enabled: i32,
    pub env_disabled: i32,
    pub speed: f32,
    pub boost_multiplier: f32,
    pub floor_multiplier: f32,
    pub rotate_speed: f32,
    pub base_rotate_speed: f32,
    pub drag: f32,
    pub accel: f32,
    pub hit_size: f32,
    pub death_shake: f32,
    pub step_shake: f32,
    pub ripple_scale: f32,
    pub rise_speed: f32,
    pub descent_speed: f32,
    pub fall_speed: f32,
    pub missile_accel_time: f32,
    pub health: f32,
    pub armor: f32,
    pub range: f32,
    pub max_range: f32,
    pub mine_range: f32,
    pub build_range: f32,
    pub circle_target_radius: f32,
    pub crash_damage_multiplier: f32,
    pub wreck_health_multiplier: f32,
    pub dps_estimate: std::cell::Cell<f32>,
    pub clip_size: f32,
    pub drown_time_multiplier: f32,
    pub strafe_penalty: f32,
    pub research_cost_multiplier: f32,
    pub knockback_multiplier: f32,
    pub ground_layer: f32,
    pub flying_layer: f32,
    pub payload_capacity: f32,
    pub build_speed: f32,
    pub aim_dst: f32,
    pub build_beam_offset: f32,
    pub mine_beam_offset: f32,
    pub target_priority: f32,
    pub shadow_elevation: f32,
    pub shadow_elevation_scl: f32,
    pub engine_offset: f32,
    pub engine_size: f32,
    pub engine_layer: f32,
    pub item_offset_y: f32,
    pub light_radius: f32,
    pub light_opacity: f32,
    pub soft_shadow_scl: f32,
    pub fog_radius: f32,
    pub wave_trail_x: f32,
    pub wave_trail_y: f32,
    pub trail_scl: f32,
    pub is_enemy: bool,
    pub flying: bool,
    pub wobble: bool,
    pub target_air: bool,
    pub target_ground: bool,
    pub face_target: bool,
    pub circle_target: bool,
    pub auto_drop_bombs: bool,
    pub target_buildings_mobile: bool,
    pub can_boost: bool,
    pub boost_when_building: bool,
    pub boost_when_mining: bool,
    pub logic_controllable: bool,
    pub player_controllable: bool,
    pub control_select_global: bool,
    pub allowed_in_payloads: bool,
    pub hittable: bool,
    pub killable: bool,
    pub targetable: bool,
    pub vulnerable_with_payloads: bool,
    pub pickup_units: bool,
    pub physics: bool,
    pub can_drown: bool,
    pub use_unit_cap: bool,
    pub core_unit_dock: bool,
    pub create_wreck: bool,
    pub create_scorch: bool,
    pub low_altitude: bool,
    pub rotate_to_building: bool,
    pub allow_leg_step: bool,
    pub leg_physics_layer: bool,
    pub hovering: bool,
    pub omni_movement: bool,
    pub rotate_move_first: bool,
    pub heal_flash: bool,
    pub can_heal: bool,
    pub single_target: bool,
    pub force_multi_target: bool,
    pub can_attack: bool,
    pub hidden: bool,
    pub internal: bool,
    pub internal_generate_sprites: bool,
    pub bounded: bool,
    pub naval: bool,
    pub auto_find_target: bool,
    pub target_under_blocks: bool,
    pub always_shoot_when_moving: bool,
    pub hoverable: bool,
    pub always_create_outline: bool,
    pub generate_full_icon: bool,
    pub square_shape: bool,
    pub draw_build_beam: bool,
    pub draw_mine_beam: bool,
    pub draw_cell: bool,
    pub draw_items: bool,
    pub draw_shields: bool,
    pub draw_body: bool,
    pub draw_soft_shadow: bool,
    pub draw_minimap: bool,
    pub death_sound_volume: f32,
    pub wreck_sound_volume: f32,
    pub loop_sound_volume: f32,
    pub step_sound_volume: f32,
    pub step_sound_pitch: f32,
    pub step_sound_pitch_range: f32,
    pub move_sound_volume: f32,
    pub move_sound_pitch_min: f32,
    pub move_sound_pitch_max: f32,
    pub tank_move_volume: f32,
    pub use_engine_elevation: bool,
    pub trail_length: i32,
    pub flowfield_path_type: i32,
    pub path_cost_id: i32,
    pub allow_change_commands: bool,
    pub outline_radius: i32,
    pub outlines: bool,
    pub item_capacity: i32,
    pub ammo_capacity: i32,
    pub mine_tier: i32,
    pub mine_speed: f32,
    pub mine_walls: bool,
    pub mine_floor: bool,
    pub mine_hardness_scaling: bool,
    pub mine_sound_volume: f32,
    pub leg_count: i32,
    pub leg_group_size: i32,
    pub leg_length: f32,
    pub leg_speed: f32,
    pub leg_forward_scl: f32,
    pub leg_base_offset: f32,
    pub leg_move_space: f32,
    pub leg_extension: f32,
    pub leg_pair_offset: f32,
    pub leg_length_scl: f32,
    pub leg_straight_length: f32,
    pub leg_max_length: f32,
    pub leg_min_length: f32,
    pub leg_splash_damage: f32,
    pub leg_splash_range: f32,
    pub base_leg_straightness: f32,
    pub leg_straightness: f32,
    pub leg_base_under: bool,
    pub lock_leg_base: bool,
    pub leg_continuous_move: bool,
    pub flip_back_legs: bool,
    pub flip_leg_side: bool,
    pub emit_walk_sound: bool,
    pub emit_walk_effect: bool,
    pub mech_land_shake: f32,
    pub mech_side_sway: f32,
    pub mech_front_sway: f32,
    pub mech_stride: f32,
    pub mech_step_particles: bool,
    pub tread_frames: i32,
    pub tread_pull_offset: i32,
    pub crush_fragile: bool,
    pub segments: i32,
    pub segment_units: i32,
    pub segment_layer_order: bool,
    pub segment_mag: f32,
    pub segment_scl: f32,
    pub segment_phase: f32,
    pub segment_rot_speed: f32,
    pub segment_max_rot: f32,
    pub segment_spacing: f32,
    pub segment_rotation_range: f32,
    pub crawl_slowdown: f32,
    pub crush_damage: f32,
    pub crawl_slowdown_frac: f32,
    pub lifetime: f32,
    pub homing_delay: f32,
    pub constructor: UnitEntityKind,
    /// None selects GroundAI/FlyingAI from the current flying flag, as the source lambda does.
    pub ai_controller: Option<ControllerFactory>,
    pub controller: ControllerSelection,
    pub path_cost: Option<crate::ai::control_pathfinder::ControlPathCost>,
    pub weapons: WeaponArray,
    pub abilities: Vec<crate::entities::abilities::Ability>,
    pub parts: Vec<crate::entities::part::DrawPart>,
    pub immunities: HashSet<crate::type_::StatusEffectRef>,
    pub heal_color: Color,
    pub light_color: Color,
    pub shield_color: Option<Color>,
    pub death_sound: String,
    pub wreck_sound: String,
    pub loop_sound: String,
    pub step_sound: String,
    pub tank_move_sound: String,
    pub move_sound: String,
    pub mine_sound: String,
    pub fall_effect: String,
    pub fall_engine_effect: String,
    pub death_explosion_effect: String,
    pub tread_effect: Option<String>,
    pub engines: Vec<UnitEngine>,
    pub engine_color: Option<Color>,
    pub engine_color_inner: Color,
    pub trail_color: Option<Color>,
    pub target_flags: Vec<Option<BlockFlag>>,
    pub commands: Vec<ContentId>,
    pub default_command: Option<ContentId>,
    pub stances: Vec<ContentId>,
    pub outline_color: Color,
    pub mine_items: Vec<crate::type_::ItemRef>,
    pub mech_leg_color: Color,
    pub tread_rects: Vec<crate::arc::math::geom::Rect>,
    pub segment_unit: Option<crate::ctype::ContentRef>,
    pub segment_end_unit: Option<crate::ctype::ContentRef>,
    pub build_time: std::cell::Cell<f32>,
    pub total_requirements: std::cell::RefCell<crate::type_::ItemStackArrayRef>,
    pub cached_requirements: std::cell::RefCell<crate::type_::ItemStackArrayRef>,
    pub first_requirements: std::cell::RefCell<crate::type_::ItemStackArrayRef>,
    pub base_region: Option<crate::graphics::draw::TextureRegion>,
    pub leg_region: Option<crate::graphics::draw::TextureRegion>,
    pub region: Option<crate::graphics::draw::TextureRegion>,
    pub preview_region: Option<crate::graphics::draw::TextureRegion>,
    pub shadow_region: Option<crate::graphics::draw::TextureRegion>,
    pub cell_region: Option<crate::graphics::draw::TextureRegion>,
    pub item_circle_region: Option<crate::graphics::draw::TextureRegion>,
    pub soft_shadow_region: Option<crate::graphics::draw::TextureRegion>,
    pub joint_region: Option<crate::graphics::draw::TextureRegion>,
    pub foot_region: Option<crate::graphics::draw::TextureRegion>,
    pub leg_base_region: Option<crate::graphics::draw::TextureRegion>,
    pub base_joint_region: Option<crate::graphics::draw::TextureRegion>,
    pub outline_region: Option<crate::graphics::draw::TextureRegion>,
    pub tread_region: Option<crate::graphics::draw::TextureRegion>,
    pub mine_laser_region: Option<crate::graphics::draw::TextureRegion>,
    pub mine_laser_end_region: Option<crate::graphics::draw::TextureRegion>,
    pub wreck_regions: Vec<crate::graphics::draw::TextureRegion>,
    pub segment_regions: Vec<crate::graphics::draw::TextureRegion>,
    pub segment_cell_regions: Vec<crate::graphics::draw::TextureRegion>,
    pub segment_outline_regions: Vec<crate::graphics::draw::TextureRegion>,
    pub tread_regions: Vec<Vec<crate::graphics::draw::TextureRegion>>,
}
impl std::fmt::Debug for UnitType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnitType")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("constructor", &self.constructor)
            .finish_non_exhaustive()
    }
}
impl UnitType {
    pub fn type_class(&self) -> UnitTypeClass {
        self.type_class
    }
    pub fn estimate_dps(
        &self,
        bullets: &[crate::entities::bullet::BulletDefinition],
        unit_dps: &dyn Fn(&crate::ctype::ContentRef) -> f32,
    ) -> f32 {
        if self.dps_estimate.get() < 0.0 {
            self.dps_estimate.set(
                self.weapons
                    .iter()
                    .map(|weapon| weapon.dps(bullets, unit_dps))
                    .sum(),
            );
            if self
                .weapons
                .iter()
                .any(|weapon| bullets[weapon.borrow().bullet as usize].kill_shooter)
            {
                self.dps_estimate.set(self.dps_estimate.get() / 15.0);
            }
        }
        self.dps_estimate.get()
    }
    pub const SHADOW_TX: f32 = -12.0;
    pub const SHADOW_TY: f32 = -13.0;
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut unlockable = UnlockableContent::new(id, ContentType::Unit, name);
        unlockable.selection_size = 30.0;
        Self {
            unlockable,
            type_class: UnitTypeClass::Unit,
            body_draw: UnitBodyDraw::Default,
            env_required: 0,
            env_enabled: env::TERRESTRIAL,
            env_disabled: env::SCORCHING,
            speed: 1.1,
            boost_multiplier: 1.0,
            floor_multiplier: 1.0,
            rotate_speed: 5.0,
            base_rotate_speed: 5.0,
            drag: 0.3,
            accel: 0.5,
            hit_size: 6.0,
            death_shake: -1.0,
            step_shake: -1.0,
            ripple_scale: 1.0,
            rise_speed: 0.08,
            descent_speed: 0.08,
            fall_speed: 0.018,
            missile_accel_time: 0.0,
            health: 200.0,
            armor: 0.0,
            range: -1.0,
            max_range: -1.0,
            mine_range: 70.0,
            build_range: 220.0,
            circle_target_radius: 80.0,
            crash_damage_multiplier: 1.0,
            wreck_health_multiplier: 0.25,
            dps_estimate: std::cell::Cell::new(-1.0),
            clip_size: -1.0,
            drown_time_multiplier: 1.0,
            strafe_penalty: 0.5,
            research_cost_multiplier: 50.0,
            knockback_multiplier: 1.0,
            ground_layer: Layer::GROUND_UNIT,
            flying_layer: -1.0,
            payload_capacity: 8.0,
            build_speed: -1.0,
            aim_dst: -1.0,
            build_beam_offset: 3.8,
            mine_beam_offset: f32::NEG_INFINITY,
            target_priority: 0.0,
            shadow_elevation: -1.0,
            shadow_elevation_scl: 1.0,
            engine_offset: 5.0,
            engine_size: 2.5,
            engine_layer: -1.0,
            item_offset_y: 3.0,
            light_radius: -1.0,
            light_opacity: 0.6,
            soft_shadow_scl: 1.0,
            fog_radius: -1.0,
            wave_trail_x: 4.0,
            wave_trail_y: -3.0,
            trail_scl: 1.0,
            is_enemy: true,
            flying: false,
            wobble: true,
            target_air: true,
            target_ground: true,
            face_target: true,
            circle_target: false,
            auto_drop_bombs: false,
            target_buildings_mobile: true,
            can_boost: false,
            boost_when_building: true,
            boost_when_mining: true,
            logic_controllable: true,
            player_controllable: true,
            control_select_global: true,
            allowed_in_payloads: true,
            hittable: true,
            killable: true,
            targetable: true,
            vulnerable_with_payloads: false,
            pickup_units: true,
            physics: true,
            can_drown: true,
            use_unit_cap: true,
            core_unit_dock: false,
            create_wreck: true,
            create_scorch: true,
            low_altitude: false,
            rotate_to_building: true,
            allow_leg_step: false,
            leg_physics_layer: true,
            hovering: false,
            omni_movement: true,
            rotate_move_first: false,
            heal_flash: true,
            can_heal: false,
            single_target: false,
            force_multi_target: false,
            can_attack: true,
            hidden: false,
            internal: false,
            internal_generate_sprites: false,
            bounded: true,
            naval: false,
            auto_find_target: true,
            target_under_blocks: true,
            always_shoot_when_moving: false,
            hoverable: true,
            always_create_outline: false,
            generate_full_icon: true,
            square_shape: false,
            draw_build_beam: true,
            draw_mine_beam: true,
            draw_cell: true,
            draw_items: true,
            draw_shields: true,
            draw_body: true,
            draw_soft_shadow: true,
            draw_minimap: true,
            death_sound_volume: 1.0,
            wreck_sound_volume: 1.0,
            loop_sound_volume: 0.5,
            step_sound_volume: 0.5,
            step_sound_pitch: 1.0,
            step_sound_pitch_range: 0.1,
            move_sound_volume: 1.0,
            move_sound_pitch_min: 1.0,
            move_sound_pitch_max: 1.0,
            tank_move_volume: 0.5,
            use_engine_elevation: true,
            trail_length: 0,
            flowfield_path_type: -1,
            path_cost_id: 0,
            allow_change_commands: true,
            outline_radius: 3,
            outlines: true,
            item_capacity: -1,
            ammo_capacity: 1,
            mine_tier: -1,
            mine_speed: 1.0,
            mine_walls: false,
            mine_floor: true,
            mine_hardness_scaling: true,
            mine_sound_volume: 0.6,
            leg_count: 4,
            leg_group_size: 2,
            leg_length: 10.0,
            leg_speed: 0.1,
            leg_forward_scl: 1.0,
            leg_base_offset: 0.0,
            leg_move_space: 1.0,
            leg_extension: 0.0,
            leg_pair_offset: 0.0,
            leg_length_scl: 1.0,
            leg_straight_length: 1.0,
            leg_max_length: 1.75,
            leg_min_length: 0.0,
            leg_splash_damage: 0.0,
            leg_splash_range: 5.0,
            base_leg_straightness: 0.0,
            leg_straightness: 0.0,
            leg_base_under: false,
            lock_leg_base: false,
            leg_continuous_move: false,
            flip_back_legs: true,
            flip_leg_side: false,
            emit_walk_sound: true,
            emit_walk_effect: true,
            mech_land_shake: 0.0,
            mech_side_sway: 0.54,
            mech_front_sway: 0.1,
            mech_stride: -1.0,
            mech_step_particles: false,
            tread_frames: 18,
            tread_pull_offset: 0,
            crush_fragile: false,
            segments: 0,
            segment_units: 1,
            segment_layer_order: true,
            segment_mag: 2.0,
            segment_scl: 4.0,
            segment_phase: 5.0,
            segment_rot_speed: 1.0,
            segment_max_rot: 30.0,
            segment_spacing: -1.0,
            segment_rotation_range: 80.0,
            crawl_slowdown: 0.5,
            crush_damage: 0.0,
            crawl_slowdown_frac: 0.55,
            lifetime: 60.0 * 5.0,
            homing_delay: 10.0,
            constructor: UnitEntityKind::Unit,
            ai_controller: None,
            controller: ControllerSelection::Default,
            path_cost: None,
            weapons: WeaponArray::default(),
            abilities: Vec::new(),
            parts: Vec::new(),
            immunities: HashSet::new(),
            heal_color: Pal::HEAL,
            light_color: Pal::POWER_LIGHT,
            shield_color: None,
            death_sound: "unset".into(),
            wreck_sound: "unset".into(),
            loop_sound: "none".into(),
            step_sound: "mechStepSmall".into(),
            tank_move_sound: "tankMove".into(),
            move_sound: "none".into(),
            mine_sound: "loopMineBeam".into(),
            fall_effect: "fallSmoke".into(),
            fall_engine_effect: "fallSmoke".into(),
            death_explosion_effect: "dynamicExplosion".into(),
            tread_effect: None,
            engines: Vec::new(),
            engine_color: None,
            engine_color_inner: Color::WHITE,
            trail_color: None,
            target_flags: vec![None],
            commands: Vec::new(),
            default_command: None,
            stances: Vec::new(),
            outline_color: Pal::DARKER_METAL,
            mine_items: vec![
                crate::content::Items::copper_reference(),
                crate::content::Items::lead_reference(),
                crate::content::Items::titanium_reference(),
                crate::content::Items::thorium_reference(),
            ],
            mech_leg_color: Pal::DARK_METAL,
            tread_rects: Vec::new(),
            segment_unit: None,
            segment_end_unit: None,
            build_time: std::cell::Cell::new(-1.0),
            total_requirements: std::cell::RefCell::new(crate::type_::ItemStackArrayRef::null()),
            cached_requirements: std::cell::RefCell::new(crate::type_::ItemStackArrayRef::null()),
            first_requirements: std::cell::RefCell::new(crate::type_::ItemStackArrayRef::null()),
            base_region: None,
            leg_region: None,
            region: None,
            preview_region: None,
            shadow_region: None,
            cell_region: None,
            item_circle_region: None,
            soft_shadow_region: None,
            joint_region: None,
            foot_region: None,
            leg_base_region: None,
            base_joint_region: None,
            outline_region: None,
            tread_region: None,
            mine_laser_region: None,
            mine_laser_end_region: None,
            wreck_regions: Vec::new(),
            segment_regions: Vec::new(),
            segment_cell_regions: Vec::new(),
            segment_outline_regions: Vec::new(),
            tread_regions: Vec::new(),
        }
    }
    pub fn supports_env(&self, environment: i32) -> bool {
        self.env_enabled & environment != 0
            && self.env_disabled & environment == 0
            && (self.env_required == 0 || self.env_required & environment == self.env_required)
    }
    pub fn controller_factory(&self, team_is_ai: bool, team_rts_ai: bool) -> ControllerFactory {
        match self.controller {
            ControllerSelection::Always(factory) => factory,
            ControllerSelection::AiTeamOrCommand(factory) => {
                if team_is_ai {
                    factory
                } else {
                    ControllerFactory::Command
                }
            }
            ControllerSelection::Default => {
                if !self.player_controllable || (team_is_ai && !team_rts_ai) {
                    self.ai_controller.unwrap_or(if self.flying {
                        ControllerFactory::Flying
                    } else {
                        ControllerFactory::Ground
                    })
                } else {
                    ControllerFactory::Command
                }
            }
        }
    }
    pub fn is_hidden(&self) -> bool {
        self.hidden
    }
    pub fn has_weapons(&self) -> bool {
        !self.weapons.is_empty()
    }
    pub fn targetable(&self, has_payload: bool) -> bool {
        self.targetable || (self.vulnerable_with_payloads && has_payload)
    }
    pub fn hittable(&self, has_payload: bool) -> bool {
        self.hittable || (self.vulnerable_with_payloads && has_payload)
    }
    pub fn allow_command(&self, command: ContentId) -> bool {
        self.commands.contains(&command)
    }
    /// `current_command` is present only for the unit's actual CommandAI controller.
    pub fn get_unit_stances(
        &self,
        unit: &crate::entities::Unit,
        current_command: Option<&crate::ai::UnitCommand>,
        world: &crate::core::World,
        out: &mut Vec<ContentId>,
    ) {
        use crate::ai::{UnitCommand, UnitStance};
        let Some(current) = current_command else {
            return;
        };
        if current.id == UnitCommand::MINE {
            out.push(UnitStance::MINE_AUTO);
            for item in world.block_indexer.all_present_ores() {
                if unit.can_mine(Some(world.items.resolve(item)), self)
                    && ((self.mine_floor && world.block_indexer.has_ore(item))
                        || (self.mine_walls && world.block_indexer.has_wall_ore(item)))
                {
                    if let Some(stance) = world.unit_stances.get_by_item(Some(item)) {
                        out.push(stance.id);
                    }
                }
            }
        } else {
            for &stance in &self.stances {
                if world.unit_stances.all[stance as usize].is_compatible(Some(current)) {
                    out.push(stance);
                }
            }
        }
        // Source permits duplicates when a command adds one of the unit's regular stances.
        out.extend_from_slice(&current.extra_stances);
    }
    pub fn allow_stance(
        &self,
        unit: &crate::entities::Unit,
        current_command: Option<&crate::ai::UnitCommand>,
        world: &crate::core::World,
        stance: ContentId,
    ) -> bool {
        if stance == crate::ai::UnitStance::STOP {
            return true;
        }
        let mut available = Vec::new();
        self.get_unit_stances(unit, current_command, world, &mut available);
        available.contains(&stance)
    }
    pub fn post_init(&mut self) {
        if self.database_tag.as_deref().is_none_or(str::is_empty) {
            self.database_tag = Some(
                if self.flying {
                    "unit-air"
                } else if self.naval {
                    "unit-naval"
                } else {
                    "unit-ground"
                }
                .into(),
            );
        }
        self.unlockable.post_init();
    }
    pub fn before_parse(&mut self) {
        *self.total_requirements.get_mut() = crate::type_::ItemStackArrayRef::null();
        *self.cached_requirements.get_mut() = crate::type_::ItemStackArrayRef::null();
        *self.first_requirements.get_mut() = crate::type_::ItemStackArrayRef::null();
    }
    pub fn after_patch(&mut self) {
        self.unlockable.after_patch();
        self.before_parse();
        self.flowfield_path_type = -1;
        self.path_cost = None;
        self.path_cost_id = -1;
        self.init_path_type();
    }
    pub fn set_engines_mirror(&mut self, engines: &[UnitEngine]) {
        for &engine in engines {
            self.engines.push(engine);
            let mut mirror = engine;
            mirror.x *= -1.0;
            mirror.rotation = 180.0 - mirror.rotation;
            if mirror.rotation < 0.0 {
                mirror.rotation += 360.0;
            }
            self.engines.push(mirror);
        }
    }
    pub fn get_regions_to_outline(
        &self,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> Vec<crate::graphics::draw::TextureRegion> {
        let mut result = Vec::new();
        for weapon in &self.weapons {
            let parts = weapon.borrow().parts.clone();
            for part in &parts {
                result.extend(part.borrow().get_outlines(regions));
            }
        }
        for part in &self.parts {
            result.extend(part.get_outlines(regions));
        }
        result
    }
    pub fn needs_body_outline(&self) -> bool {
        self.always_create_outline
    }
    /// Resolves actual atlas regions after load_icon and content initialization.
    pub fn load_regions(
        &mut self,
        atlas: &impl crate::graphics::draw::RegionSource,
        linear_filter: bool,
    ) {
        let name = self.name.clone();
        for part in &mut self.parts {
            part.load(&name);
        }
        for weapon in &self.weapons {
            weapon.borrow_mut().load_parts();
        }
        self.region = Some(atlas.region(&name));
        let preview = format!("{name}-preview");
        self.preview_region = Some(atlas.region(if atlas.has_region(&preview) {
            &preview
        } else {
            &self.name
        }));
        self.leg_region = Some(atlas.region(&format!("{}-leg", self.name)));
        self.joint_region = Some(atlas.region(&format!("{}-joint", self.name)));
        self.base_joint_region = Some(atlas.region(&format!("{}-joint-base", self.name)));
        self.foot_region = Some(atlas.region(&format!("{}-foot", self.name)));
        let tread = format!("{}-treads", self.name);
        self.tread_region = Some(atlas.region(&tread));
        self.item_circle_region = Some(atlas.region("ring-item"));
        if atlas.has_region(&tread) {
            self.tread_regions = (0..self.tread_rects.len())
                .map(|row| {
                    (0..self.tread_frames)
                        .map(|frame| atlas.region(&format!("{}-treads{row}-{frame}", self.name)))
                        .collect()
                })
                .collect();
        }
        let leg_base = format!("{}-leg-base", self.name);
        self.leg_base_region = Some(atlas.region(&if atlas.has_region(&leg_base) {
            leg_base
        } else {
            format!("{}-leg", self.name)
        }));
        self.base_region = Some(atlas.region(&format!("{}-base", self.name)));
        let cell = format!("{}-cell", self.name);
        self.cell_region = Some(atlas.region(if atlas.has_region(&cell) {
            &cell
        } else {
            "power-cell"
        }));
        self.mine_laser_region = Some(atlas.region("minelaser"));
        self.mine_laser_end_region = Some(atlas.region("minelaser-end"));
        self.soft_shadow_region = Some(atlas.region(if self.square_shape {
            "square-shadow"
        } else if self.hit_size <= 10.0 || linear_filter {
            "particle"
        } else {
            "circle-shadow"
        }));
        self.outline_region = Some(atlas.region(&format!("{}-outline", self.name)));
        self.shadow_region = self.full_icon.clone();
        self.wreck_regions = (0..3)
            .map(|i| atlas.region(&format!("{}-wreck{i}", self.name)))
            .collect();
        self.segment_regions = (0..self.segments)
            .map(|i| atlas.region(&format!("{}-segment{i}", self.name)))
            .collect();
        self.segment_outline_regions = (0..self.segments)
            .map(|i| atlas.region(&format!("{}-segment-outline{i}", self.name)))
            .collect();
        self.segment_cell_regions = (0..self.segments)
            .map(|i| atlas.region(&format!("{}-segment-cell{i}", self.name)))
            .collect();
        self.clip_size = (self.region.as_ref().unwrap().width * 2.0).max(self.clip_size);
    }
    pub fn init_path_type(&mut self) {
        use crate::ai::{control_pathfinder::ControlPathCost, pathfinder::PathCost};
        if self.flowfield_path_type == -1 {
            self.flowfield_path_type = (if self.naval {
                PathCost::Naval
            } else if self.allow_leg_step {
                PathCost::Legs
            } else if self.flying {
                PathCost::None
            } else if self.hovering {
                PathCost::Hover
            } else {
                PathCost::Ground
            }) as i32;
        }
        if self.path_cost.is_none() {
            self.path_cost = Some(if self.naval {
                ControlPathCost::Naval
            } else if self.allow_leg_step {
                ControlPathCost::Legs
            } else if self.hovering {
                ControlPathCost::Hover
            } else {
                ControlPathCost::Ground
            });
        }
        self.path_cost_id = self.path_cost.unwrap() as i32;
    }
    /// The simulation-dependent portion of UnitType.init. Call once after weapon and bullet registration.
    pub fn init_gameplay(
        &mut self,
        combat: &mut crate::entities::CombatWorld,
        effects: &mut crate::entities::effect::EffectSystem,
        registry: &crate::content::ContentRegistry,
    ) {
        use crate::arc::math::Mathf;
        self.allow_leg_step = matches!(
            self.constructor,
            UnitEntityKind::Legs | UnitEntityKind::Crawl | UnitEntityKind::WaterCrawl
        );
        if matches!(
            self.constructor,
            UnitEntityKind::WaterMove | UnitEntityKind::WaterCrawl
        ) {
            self.naval = true;
            self.can_drown = false;
            self.emit_walk_sound = false;
            self.omni_movement = false;
            self.immunities.insert(registry.status_builtin_reference(crate::content::StatusEffects::WET));
            if self.shadow_elevation < 0.0 {
                self.shadow_elevation = 0.11;
            }
        }
        self.init_path_type();
        if self.flying {
            self.env_enabled |= env::SPACE;
        }
        if self.death_sound == "unset" {
            self.death_sound = (if self.hit_size < 12.0 {
                "unitExplode1"
            } else if self.hit_size < 22.0 {
                "unitExplode2"
            } else {
                "unitExplode3"
            })
            .into();
        }
        if self.wreck_sound == "unset" {
            self.wreck_sound = (if self.hit_size >= 22.0 {
                "wreckFallBig"
            } else {
                "wreckFall"
            })
            .into();
        }
        if self.light_radius == -1.0 {
            self.light_radius = 60.0f32.max(self.hit_size * 2.3);
        }
        if self.flying_layer < 0.0 {
            self.flying_layer = if self.low_altitude {
                Layer::FLYING_UNIT_LOW
            } else {
                Layer::FLYING_UNIT
            };
        }
        self.clip_size = self.clip_size.max(self.light_radius * 1.1);
        self.single_target |= self.weapons.len() <= 1 && !self.force_multi_target;
        if self.item_capacity < 0 {
            self.item_capacity = (((self.hit_size * 4.0) as i32 / 10) * 10).max(10);
        }
        let margin = 4.0;
        if self.range < 0.0 {
            self.range = f32::MAX;
            for weapon in &self.weapons {
                if !weapon.borrow().use_attack_range {
                    continue;
                }
                self.range = self.range.min(weapon.borrow().range(&combat.bullet_types) - margin);
                self.max_range = self
                    .max_range
                    .max(weapon.borrow().range(&combat.bullet_types) - margin);
            }
        }
        if self.max_range < 0.0 {
            self.max_range = 0.0f32.max(self.range);
            for weapon in &self.weapons {
                if weapon.borrow().use_attack_range {
                    self.max_range = self
                        .max_range
                        .max(weapon.borrow().range(&combat.bullet_types) - margin);
                }
            }
        }
        if self.fog_radius < 0.0 {
            self.fog_radius = (58.0f32 * 3.0).max(self.hit_size * 2.0) / 8.0;
        }
        if !self.weapons.iter().any(|w| w.borrow().use_attack_range) {
            if self.range < 0.0 || self.range == f32::MAX {
                self.range = self.mine_range;
            }
            if self.max_range < 0.0 || self.max_range == f32::MAX {
                self.max_range = self.mine_range;
            }
        }
        if self.mech_stride < 0.0 {
            self.mech_stride = 4.0 + (self.hit_size - 8.0) / 2.1;
        }
        if self.segment_spacing < 0.0 {
            self.segment_spacing = self.hit_size;
        }
        if self.aim_dst < 0.0 {
            self.aim_dst = if self.weapons.iter().any(|w| !w.borrow().rotate) {
                self.hit_size * 2.0
            } else {
                self.hit_size / 2.0
            };
        }
        if self.step_shake < 0.0 {
            self.step_shake = Mathf::round((self.hit_size - 11.0) / 9.0) as f32;
            self.mech_step_particles = self.hit_size > 15.0;
        }
        if self.engine_size > 0.0 {
            self.engines.push(UnitEngine::new(
                0.0,
                -self.engine_offset,
                self.engine_size,
                -90.0,
            ));
        }
        if self.tread_effect.is_none() {
            self.tread_effect = Some(crate::entities::effect::tread_dust::register(
                effects,
                self.unlockable.content.reference(),
            ));
        }
        if self.mine_beam_offset == f32::NEG_INFINITY {
            self.mine_beam_offset = self.hit_size / 2.0;
        }
        for ability in &mut self.abilities {
            ability.init();
        }
        let mut mapped = Vec::new();
        for weapon in self.weapons.iter() {
            {
                let mut fields = weapon.borrow_mut();
                if fields.recoil_time < 0.0 {
                    fields.recoil_time = fields.reload;
                }
            }
            let mirror = weapon.borrow().mirror;
            if mirror {
                let copy = weapon.source_copy();
                copy.borrow_mut().flip();
                weapon.borrow_mut().recoil_time *= 2.0;
                copy.borrow_mut().recoil_time *= 2.0;
                weapon.borrow_mut().reload *= 2.0;
                copy.borrow_mut().reload *= 2.0;
                weapon.borrow_mut().other_side = mapped.len() as i32 + 1;
                copy.borrow_mut().other_side = mapped.len() as i32;
                mapped.push(weapon);
                mapped.push(copy);
            } else {
                mapped.push(weapon);
            }
        }
        self.weapons = WeaponArray::from_refs(mapped);
        for weapon in &self.weapons {
            let mut fields = weapon.borrow_mut();
            fields.init();
            fields.init_behavior(combat);
        }
        self.can_heal = self
            .weapons
            .iter()
            .any(|w| combat.bullet_types[w.borrow().bullet as usize].heals());
        self.can_attack = self.weapons.iter().any(|w| !w.borrow().no_attack);
        if self.commands.is_empty() {
            self.commands.push(crate::ai::UnitCommand::MOVE);
            if self.allowed_in_payloads {
                self.commands.push(crate::ai::UnitCommand::ENTER_PAYLOAD);
            }
            if self.can_boost {
                if self.build_speed > 0.0 {
                    self.commands.extend([
                        crate::ai::UnitCommand::REBUILD,
                        crate::ai::UnitCommand::ASSIST,
                    ]);
                }
                if self.mine_tier > 0 {
                    self.commands.push(crate::ai::UnitCommand::MINE);
                }
            }
            if self.flying {
                if self.can_heal {
                    self.commands.push(crate::ai::UnitCommand::REPAIR);
                }
                if self.build_speed > 0.0 {
                    self.commands.extend([
                        crate::ai::UnitCommand::REBUILD,
                        crate::ai::UnitCommand::ASSIST,
                    ]);
                }
                if self.mine_tier > 0 {
                    self.commands.push(crate::ai::UnitCommand::MINE);
                }
                if matches!(
                    self.constructor,
                    UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
                ) {
                    self.commands.extend([
                        crate::ai::UnitCommand::LOAD_UNITS,
                        crate::ai::UnitCommand::LOAD_BLOCKS,
                        crate::ai::UnitCommand::UNLOAD_PAYLOAD,
                        crate::ai::UnitCommand::LOOP_PAYLOAD,
                    ]);
                }
            }
        }
        if self.default_command.is_none() {
            self.default_command = self.commands.first().copied();
        }
        if self.stances.is_empty() {
            if self.can_attack {
                self.stances.extend([
                    crate::ai::UnitStance::STOP,
                    crate::ai::UnitStance::HOLD_FIRE,
                    crate::ai::UnitStance::PURSUE_TARGET,
                    crate::ai::UnitStance::PATROL,
                ]);
                if !self.flying {
                    self.stances.push(crate::ai::UnitStance::RAM);
                }
                if self.can_boost {
                    self.stances.push(crate::ai::UnitStance::BOOST);
                }
            } else {
                self.stances
                    .extend([crate::ai::UnitStance::STOP, crate::ai::UnitStance::PATROL]);
            }
        }
    }
}
impl std::ops::Deref for UnitType {
    type Target = UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.unlockable
    }
}
impl std::ops::DerefMut for UnitType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.unlockable
    }
}
impl crate::logic::Senseable for UnitType {
    fn sense(&self, sensor: crate::logic::LAccess, globals: &crate::logic::GlobalVars) -> f64 {
        use crate::logic::LAccess;
        match sensor {
            LAccess::Health | LAccess::MaxHealth => self.health as f64,
            LAccess::Armor => self.armor as f64,
            LAccess::Range => (self.max_range / 8.0) as f64,
            LAccess::Size => (self.hit_size / 8.0) as f64,
            LAccess::Flying => {
                if self.flying {
                    1.0
                } else {
                    0.0
                }
            }
            LAccess::ItemCapacity => self.item_capacity as f64,
            LAccess::Speed => (self.speed * 60.0 / 8.0) as f64,
            LAccess::PayloadCapacity => {
                if matches!(
                    self.constructor,
                    UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
                ) {
                    (self.payload_capacity / 64.0) as f64
                } else {
                    0.0
                }
            }
            LAccess::Id => globals.lookup_logic_id(ContentType::Unit as u8, self.id) as f64,
            _ => f64::NAN,
        }
    }
    fn sense_object(&self, sensor: crate::logic::LAccess) -> crate::logic::senseable::SensedObject {
        if sensor == crate::logic::LAccess::Name {
            crate::logic::senseable::SensedObject::Object(Some(crate::logic::LogicObject::string(
                &self.name,
            )))
        } else {
            crate::logic::senseable::SensedObject::NoSensed
        }
    }
}
