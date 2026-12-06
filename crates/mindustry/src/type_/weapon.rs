// Source: core/src/mindustry/type/Weapon.java
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        BulletSpawn, CombatWorld, UnitCombatAccess,
        bullet::{BulletDefinition, BulletType},
        comp::unit_comp::Unit,
        pattern::{PatternRef, Shot},
        predict::Predict,
        units::weapon_mount::{WeaponMount, WeaponMountRef, WeaponTarget, WeaponTargetRef},
    },
    type_::{
        UnitType, WeaponRef,
        weapon_ref::WeaponColorRef,
        weapons::{BuildWeapon, MineWeapon, PointDefenseBulletWeapon, PointDefenseWeapon, RepairBeamWeapon},
    },
};

#[derive(Clone, Debug, Default)]
pub enum WeaponBehavior {
    #[default]
    Base,
    RepairBeam(RepairBeamWeapon),
    PointDefense(PointDefenseWeapon),
    PointDefenseBullet(PointDefenseBulletWeapon),
    Mine(MineWeapon),
    Build(BuildWeapon),
}
#[derive(Clone)]
pub struct WeaponShotTask {
    pub unit: crate::entities::unit_ref::UnitRef,
    pub weapon: WeaponRef,
    pub mount: WeaponMountRef,
    pub barrel: i32,
    pub shot: Shot,
}
pub fn run_weapon_shot(
    world: &mut World,
    units: &mut crate::entities::UnitWorld,
    combat: &mut CombatWorld,
    task: WeaponShotTask,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    let previous = task.mount.borrow().barrel_counter;
    task.mount.borrow_mut().barrel_counter = task.barrel;
    let result = if units.resolve_ref(world, &task.unit, None).added {
        let (mut unit, occupied) = units.take_group_unit(&task.unit);
        let result = task.weapon.fire_bullet(
            &mut unit, &task.mount, world, combat, frame, &task.shot,
            &mut UnitCombatAccess::new(units),
        );
        units.restore_updated_unit(unit, occupied);
        result
    } else {
        Ok(())
    };
    if result.is_ok() { task.mount.borrow_mut().barrel_counter = previous; }
    result
}
#[derive(Clone)]
pub struct Weapon {
    pub behavior: WeaponBehavior,
    pub parts: crate::entities::part::PartArray,
    pub name: String,
    pub bullet: ContentId,
    pub eject_effect: String,
    pub display: bool,
    pub mirror: bool,
    pub flip_sprite: bool,
    pub alternate: bool,
    pub rotate: bool,
    pub show_stat_sprite: bool,
    pub base_rotation: f32,
    pub top: bool,
    pub continuous: bool,
    pub always_continuous: bool,
    pub aim_change_speed: f32,
    pub controllable: bool,
    pub ai_controllable: bool,
    pub always_shooting: bool,
    pub auto_target: bool,
    pub predict_target: bool,
    pub use_attack_range: bool,
    pub target_interval: f32,
    pub target_switch_interval: f32,
    pub rotate_speed: f32,
    pub reload: f32,
    pub inaccuracy: f32,
    pub shake: f32,
    pub recoil: f32,
    pub recoils: i32,
    pub recoil_time: f32,
    pub recoil_pow: f32,
    pub cooldown_time: f32,
    pub shoot_x: f32,
    pub shoot_y: f32,
    pub x: f32,
    pub y: f32,
    pub x_rand: f32,
    pub y_rand: f32,
    pub shoot: PatternRef,
    pub shadow: f32,
    pub velocity_rnd: f32,
    pub extra_velocity: f32,
    pub life_rnd: f32,
    pub extra_life: f32,
    pub shoot_cone: f32,
    pub rotation_limit: f32,
    pub min_warmup: f32,
    pub shoot_warmup_speed: f32,
    pub smooth_reload_speed: f32,
    pub linear_warmup: bool,
    pub sound_pitch_min: f32,
    pub sound_pitch_max: f32,
    pub ignore_rotation: bool,
    pub no_attack: bool,
    pub min_shoot_velocity: f32,
    pub max_shoot_velocity: f32,
    pub parentize_effects: bool,
    pub other_side: i32,
    pub layer_offset: f32,
    pub active_sound: String,
    pub active_sound_volume: f32,
    pub shoot_sound: String,
    pub shoot_sound_volume: f32,
    pub initial_shoot_sound: String,
    pub charge_sound: String,
    pub heat_color: WeaponColorRef,
    pub shoot_status: Option<crate::type_::StatusEffectRef>,
    pub shoot_status_duration: f32,
    pub shoot_on_death: bool,
    pub shoot_on_death_effect: Option<String>,
}
impl Weapon {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {
        Self::new("", registry)
    }
    pub fn new(name: impl Into<String>, registry: &crate::content::ContentRegistry) -> Self {
        Self {
            behavior: WeaponBehavior::Base,
            parts: crate::entities::part::PartArray::default(),
            name: name.into(),
            bullet: 0,
            eject_effect: "none".into(),
            display: true,
            mirror: true,
            flip_sprite: false,
            alternate: true,
            rotate: false,
            show_stat_sprite: true,
            base_rotation: 0.0,
            top: true,
            continuous: false,
            always_continuous: false,
            aim_change_speed: f32::INFINITY,
            controllable: true,
            ai_controllable: true,
            always_shooting: false,
            auto_target: false,
            predict_target: true,
            use_attack_range: true,
            target_interval: 40.0,
            target_switch_interval: 70.0,
            rotate_speed: 20.0,
            reload: 1.0,
            inaccuracy: 0.0,
            shake: 0.0,
            recoil: 1.5,
            recoils: -1,
            recoil_time: -1.0,
            recoil_pow: 1.8,
            cooldown_time: 20.0,
            shoot_x: 0.0,
            shoot_y: 3.0,
            x: 5.0,
            y: 0.0,
            x_rand: 0.0,
            y_rand: 0.0,
            shoot: PatternRef::default(),
            shadow: -1.0,
            velocity_rnd: 0.0,
            extra_velocity: 0.0,
            life_rnd: 0.0,
            extra_life: 0.0,
            shoot_cone: 5.0,
            rotation_limit: 361.0,
            min_warmup: 0.0,
            shoot_warmup_speed: 0.1,
            smooth_reload_speed: 0.15,
            linear_warmup: false,
            sound_pitch_min: 0.8,
            sound_pitch_max: 1.0,
            ignore_rotation: false,
            no_attack: false,
            min_shoot_velocity: -1.0,
            max_shoot_velocity: -1.0,
            parentize_effects: false,
            other_side: -1,
            layer_offset: 0.0,
            active_sound: "none".into(),
            active_sound_volume: 1.0,
            shoot_sound: "shoot".into(),
            shoot_sound_volume: 1.0,
            initial_shoot_sound: "none".into(),
            charge_sound: "none".into(),
            heat_color: Color::rgba8888(0xab3400ff).into(),
            shoot_status: Some(registry.status_builtin_reference(crate::content::StatusEffects::NONE)),
            shoot_status_duration: 300.0,
            shoot_on_death: false,
            shoot_on_death_effect: None,
        }
    }
    pub fn has_stats(&self) -> bool {
        self.display
    }
    pub fn repair_beam(name: impl Into<String>, config: RepairBeamWeapon, registry: &crate::content::ContentRegistry) -> Self {
        let mut weapon = Self::new(name, registry);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::RepairBeam(config);
        weapon
    }
    pub fn point_defense(name: impl Into<String>, config: PointDefenseWeapon, registry: &crate::content::ContentRegistry) -> Self {
        let mut weapon = Self::new(name, registry);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::PointDefense(config);
        weapon
    }
    pub fn mine(name: impl Into<String>, config: MineWeapon, registry: &crate::content::ContentRegistry) -> Self {
        let mut weapon = Self::new(name, registry);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::Mine(config);
        weapon
    }
    pub fn point_defense_bullet(name: impl Into<String>, config: PointDefenseBulletWeapon, registry: &crate::content::ContentRegistry) -> Self {
        let mut weapon = Self::new(name, registry);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::PointDefenseBullet(config);
        weapon
    }
    pub fn build(name: impl Into<String>, config: BuildWeapon, registry: &crate::content::ContentRegistry) -> Self {
        let mut weapon = Self::new(name, registry);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::Build(config);
        weapon
    }
    pub fn init_behavior(&self, combat: &mut CombatWorld) {
        if let WeaponBehavior::RepairBeam(config) = &self.behavior {
            config.init(self, combat);
        }
    }
    pub fn shots_per_sec(&self) -> f32 {
        self.shoot.base().shots as f32 * 60.0 / self.reload
    }
    pub fn dps(&self, bullets: &[BulletDefinition], unit_dps: &dyn Fn(&crate::ctype::ContentRef) -> f32) -> f32 {
        if let WeaponBehavior::RepairBeam(config) = &self.behavior {
            return config.dps();
        }
        (BulletDefinition::estimate_dps(self.bullet, bullets, unit_dps) / self.reload)
            * self.shoot.base().shots as f32
            * 60.0
    }
    pub fn range(&self, bullets: &[BulletDefinition]) -> f32 {
        bullets[self.bullet as usize].range
    }
    pub fn copy(&self) -> Self {
        self.clone()
    }
    pub fn init(&mut self) {
        if self.always_continuous {
            self.continuous = true;
        }
    }
    pub fn load_parts(&mut self) {
        for part in self.parts.iter() {
            let mut part = part.borrow_mut();
            part.turret_shading = false;
            part.load(&self.name);
        }
    }
    pub fn flip(&mut self) {
        self.x = -self.x;
        self.shoot_x = -self.shoot_x;
        self.base_rotation = -self.base_rotation;
        self.flip_sprite = !self.flip_sprite;
        self.shoot = self.shoot.source_copy_shallow();
        self.shoot.flip();
    }
    pub fn bullet_rotation(
        &self,
        unit_x: f32,
        unit_y: f32,
        unit_rotation: f32,
        mount: &WeaponMount,
        x: f32,
        y: f32,
    ) -> f32 {
        if self.rotate {
            unit_rotation + mount.rotation
        } else {
            Angles::angle_between(x, y, mount.aim_x, mount.aim_y)
                + (unit_rotation - Angles::angle_between(unit_x, unit_y, mount.aim_x, mount.aim_y))
                + self.base_rotation
        }
    }
    pub fn find_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &crate::ai::types::AiContext<'_>,
        x: f32,
        y: f32,
        bullet: &BulletType,
    ) -> Option<WeaponTargetRef> {
        context.find_target_with_detached(
            unit.team,
            x,
            y,
            bullet.range + self.shoot_y.abs(),
            bullet.collides_air,
            bullet.collides_ground,
            definition.target_under_blocks,
            Some(unit),
        )
    }
    pub fn check_target(
        &self,
        context: &crate::ai::types::AiContext<'_>,
        unit: &Unit,
        target: &WeaponTargetRef,
        x: f32,
        y: f32,
        range: f32,
    ) -> bool {
        context.invalid_with_detached(
            Some(target),
            unit.team,
            x,
            y,
            range + self.shoot_y.abs(),
            Some(unit),
        )
    }
    pub(crate) fn resolve_target(
        &self,
        reference: &WeaponTargetRef,
        world: &World,
        combat: &CombatWorld,
        units: &UnitCombatAccess<'_>,
        detached: &Unit,
    ) -> Option<WeaponTarget> {
        match &self.behavior {
            WeaponBehavior::RepairBeam(config) => {
                config.resolve_target(reference, world, units, Some(detached))
            }
            WeaponBehavior::PointDefense(config) => config.resolve_target(reference, combat),
            WeaponBehavior::PointDefenseBullet(config) => config.resolve_target(reference, combat),
            _ => Some(reference.view(world, &*units.world, combat, Some(detached))),
        }
    }
}

impl std::fmt::Debug for Weapon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Weapon")
            .field("name", &self.name)
            .field("bullet", &self.bullet)
            .field("reload", &self.reload)
            .finish_non_exhaustive()
    }
}
impl std::fmt::Display for Weapon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.name.is_empty() {
            write!(f, "Weapon")
        } else {
            write!(f, "Weapon: {}", self.name)
        }
    }
}
