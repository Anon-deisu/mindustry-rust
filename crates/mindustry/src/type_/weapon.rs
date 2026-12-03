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
        pattern::{Pattern, Shot},
        predict::Predict,
        units::weapon_mount::{WeaponEvent, WeaponMount, WeaponTarget, WeaponTargetId},
    },
    type_::{
        UnitType,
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
    pub mount_index: usize,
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
    let Some(id) = units
        .units
        .iter()
        .find_map(|(&id, unit)| (unit.unit_ref() == task.unit).then_some(id))
    else {
        return Ok(());
    };
    let mut unit = units.units.remove(&id).unwrap();
    if !unit.added {
        units.units.insert(id, unit);
        return Ok(());
    }
    let definition = units.unit_types[&unit.type_id].clone();
    let mut mounts = std::mem::take(&mut unit.mounts);
    let mount = &mut mounts[task.mount_index];
    let previous = mount.barrel_counter;
    mount.barrel_counter = task.barrel;
    let result = definition.weapons[task.mount_index].fire_bullet(
        &mut unit,
        mount,
        &definition,
        world,
        combat,
        frame,
        &task.shot,
        &mut UnitCombatAccess::new(units),
    );
    if result.is_ok() {
        mount.barrel_counter = previous;
    }
    unit.mounts = mounts;
    units.units.insert(id, unit);
    result
}
#[derive(Clone)]
pub struct Weapon {
    pub behavior: WeaponBehavior,
    pub parts: Vec<crate::entities::part::DrawPart>,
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
    pub shoot: Pattern,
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
    pub heat_color: Color,
    pub shoot_status: ContentId,
    pub shoot_status_duration: f32,
    pub shoot_on_death: bool,
    pub shoot_on_death_effect: Option<String>,
}
impl Default for Weapon {
    fn default() -> Self {
        Self::new("")
    }
}
impl Weapon {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            behavior: WeaponBehavior::Base,
            parts: Vec::new(),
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
            shoot: Pattern::default(),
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
            heat_color: Color::rgba8888(0xab3400ff),
            shoot_status: 0,
            shoot_status_duration: 300.0,
            shoot_on_death: false,
            shoot_on_death_effect: None,
        }
    }
    pub fn has_stats(&self) -> bool {
        self.display
    }
    pub fn repair_beam(name: impl Into<String>, config: RepairBeamWeapon) -> Self {
        let mut weapon = Self::new(name);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::RepairBeam(config);
        weapon
    }
    pub fn point_defense(name: impl Into<String>, config: PointDefenseWeapon) -> Self {
        let mut weapon = Self::new(name);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::PointDefense(config);
        weapon
    }
    pub fn mine(name: impl Into<String>, config: MineWeapon) -> Self {
        let mut weapon = Self::new(name);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::Mine(config);
        weapon
    }
    pub fn point_defense_bullet(name: impl Into<String>, config: PointDefenseBulletWeapon) -> Self {
        let mut weapon = Self::new(name);
        config.configure_base(&mut weapon);
        weapon.behavior = WeaponBehavior::PointDefenseBullet(config);
        weapon
    }
    pub fn build(name: impl Into<String>, config: BuildWeapon) -> Self {
        let mut weapon = Self::new(name);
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
    pub fn dps(&self, bullets: &[BulletDefinition], unit_dps: &dyn Fn(ContentId) -> f32) -> f32 {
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
        for part in &mut self.parts {
            part.turret_shading = false;
            part.load(&self.name);
        }
    }
    pub fn flip(&mut self) {
        self.x = -self.x;
        self.shoot_x = -self.shoot_x;
        self.base_rotation = -self.base_rotation;
        self.flip_sprite = !self.flip_sprite;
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
    pub fn find_target<'a>(
        &self,
        team: crate::TeamId,
        x: f32,
        y: f32,
        bullet: &BulletType,
        target_under_blocks: bool,
        core_capture: bool,
        targets: &'a [WeaponTarget],
    ) -> Option<&'a WeaponTarget> {
        if team == 0 {
            return None;
        }
        let range = bullet.range + self.shoot_y.abs();
        let mut result: Option<&WeaponTarget> = None;
        let mut distance = 0.0;
        let mut priority = -99999.0;
        for target in targets
            .iter()
            .filter(|target| matches!(target.id, WeaponTargetId::Unit(_)))
        {
            if !target.valid
                || target.team == team
                || target.team == 0
                || !(if target.flying {
                    bullet.collides_air
                } else {
                    bullet.collides_ground
                })
            {
                continue;
            }
            if (target.position.x - x).abs() > range + target.hit_size / 2.0
                || (target.position.y - y).abs() > range + target.hit_size / 2.0
            {
                continue;
            }
            let cost = Mathf::dst2(x, y, target.position.x, target.position.y)
                - target.hit_size * target.hit_size;
            if cost < range * range
                && (result.is_none() || cost < distance || target.priority > priority)
                && target.priority >= priority
            {
                result = Some(target);
                distance = cost;
                priority = target.priority;
            }
        }
        if result.is_some() {
            return result;
        }
        for target in targets
            .iter()
            .filter(|target| matches!(target.id, WeaponTargetId::Building(_)))
        {
            if !target.valid
                || target.team == team
                || (target.team == 0 && !core_capture)
                || !bullet.collides_ground
                || (!target_under_blocks && target.under_bullets)
            {
                continue;
            }
            let cost =
                Mathf::dst(x, y, target.position.x, target.position.y) - target.hit_size / 2.0;
            if cost < range
                && (result.is_none()
                    || (cost < distance && target.priority >= priority)
                    || target.priority > priority)
            {
                result = Some(target);
                distance = cost;
                priority = target.priority;
            }
        }
        result
    }
    pub fn check_target(
        &self,
        team: crate::TeamId,
        target: &WeaponTarget,
        x: f32,
        y: f32,
        range: f32,
    ) -> bool {
        !target.valid
            || target.team == team
            || !Mathf::within(
                x,
                y,
                target.position.x,
                target.position.y,
                range + self.shoot_y.abs() + target.hit_size / 2.0,
            )
    }
    fn resolve_target(
        &self,
        id: WeaponTargetId,
        bullet_target: Option<&crate::entities::entity_pool::EntityHandle>,
        targets: &[WeaponTarget],
        world: &World,
        combat: &CombatWorld,
        units: &UnitCombatAccess<'_>,
    ) -> Option<WeaponTarget> {
        match &self.behavior {
            WeaponBehavior::RepairBeam(config) => config.resolve_target(id, world, units),
            WeaponBehavior::PointDefense(config) => config.resolve_target(id, combat),
            WeaponBehavior::PointDefenseBullet(config) => {
                bullet_target.map(|target| config.resolve_target(target, combat))
            }
            _ => match id {
                WeaponTargetId::Position {
                    team,
                    x_bits,
                    y_bits,
                } => Some(WeaponTarget {
                    id,
                    team,
                    position: Vec2::new(f32::from_bits(x_bits), f32::from_bits(y_bits)),
                    delta: Vec2::ZERO,
                    hit_size: 0.0,
                    priority: 0.0,
                    flying: false,
                    under_bullets: false,
                    valid: true,
                }),
                _ => targets.iter().find(|target| target.id == id).cloned(),
            },
        }
    }
    pub fn update(
        &self,
        unit: &mut Unit,
        index: usize,
        unit_type: &UnitType,
        world: &mut World,
        combat: &mut CombatWorld,
        targets: &[WeaponTarget],
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        let mut mounts = std::mem::take(&mut unit.mounts);
        let count = mounts.len();
        let (before, remaining) = mounts.split_at_mut(index);
        let (mount, after) = remaining.split_first_mut().unwrap();
        let other = if self.other_side >= 0
            && (self.other_side as usize) < count
            && self.other_side as usize != index
        {
            let other = self.other_side as usize;
            Some(if other < index {
                &mut before[other]
            } else {
                &mut after[other - index - 1]
            })
        } else {
            None
        };
        if let WeaponBehavior::Mine(config) = &self.behavior {
            config.before_update(
                self,
                unit,
                mount,
                world,
                unit_type,
                &frame.state.rules,
                frame.state.rules.editor,
            );
        }
        if let WeaponBehavior::Build(config) = &self.behavior {
            config.before_update(
                self,
                unit,
                mount,
                world,
                unit_type,
                &frame.state.rules,
                frame.state.rules.editor,
            );
        }
        let result = self.update_mount(
            unit, mount, other, count, unit_type, world, combat, targets, frame, delta, units,
        );
        if let Err(error) = result {
            unit.mounts = mounts;
            return Err(error);
        }
        let result = if let WeaponBehavior::RepairBeam(config) = &self.behavior {
            config.after_update(self, unit, mount, world, combat, units, delta, frame)
        } else {
            Ok(())
        };
        unit.mounts = mounts;
        result
    }

    fn update_mount(
        &self,
        unit: &mut Unit,
        mount: &mut WeaponMount,
        mut other: Option<&mut WeaponMount>,
        mount_count: usize,
        unit_type: &UnitType,
        world: &mut World,
        combat: &mut CombatWorld,
        targets: &[WeaponTarget],
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        let bullet = &combat.bullet_types[self.bullet as usize].clone();
        let can = unit.can_shoot();
        let last_reload = mount.reload;
        mount.reload = (mount.reload - delta * unit.reload_multiplier).max(0.0);
        mount.recoil = Mathf::approach_delta(
            mount.recoil,
            0.0,
            unit.reload_multiplier / self.recoil_time,
            delta,
        );
        if self.recoils > 0 {
            let recoils = mount
                .recoils
                .get_or_insert_with(|| vec![0.0; self.recoils as usize]);
            for recoil in recoils {
                *recoil = Mathf::approach_delta(
                    *recoil,
                    0.0,
                    unit.reload_multiplier / self.recoil_time,
                    delta,
                );
            }
        }
        mount.smooth_reload = Mathf::lerp_delta(
            mount.smooth_reload,
            mount.reload / self.reload,
            self.smooth_reload_speed,
            delta,
        );
        mount.charge = if mount.charging && self.shoot.base().first_shot_delay > 0.0 {
            Mathf::approach_delta(
                mount.charge,
                1.0,
                1.0 / self.shoot.base().first_shot_delay,
                delta,
            )
        } else {
            0.0
        };
        let warmup_target = if (can && mount.shoot)
            || (self.continuous && mount.bullet.is_some())
            || mount.charging
        {
            1.0
        } else {
            0.0
        };
        mount.warmup = if self.linear_warmup {
            Mathf::approach_delta(mount.warmup, warmup_target, self.shoot_warmup_speed, delta)
        } else {
            Mathf::lerp_delta(mount.warmup, warmup_target, self.shoot_warmup_speed, delta)
        };
        let mount_x = unit.x + Angles::trnsx_xy(unit.rotation - 90.0, self.x, self.y);
        let mount_y = unit.y + Angles::trnsy_xy(unit.rotation - 90.0, self.x, self.y);
        if !self.controllable && self.auto_target {
            mount.retarget -= delta;
            if mount.retarget <= 0.0 {
                mount.target = match &self.behavior {
                    WeaponBehavior::RepairBeam(config) => config
                        .find_target(unit, mount_x, mount_y, bullet.range, world, units)
                        .map(|target| target.id),
                    WeaponBehavior::PointDefense(config) => config
                        .find_target(unit, mount_x, mount_y, bullet.range, combat)
                        .map(|target| target.id),
                    WeaponBehavior::PointDefenseBullet(config) => {
                        mount.target_bullet = config.find_target(unit, mount_x, mount_y, bullet.range, combat);
                        mount.target_bullet.as_ref().map(|target| WeaponTargetId::Bullet(target.id()))
                    }
                    _ => self
                        .find_target(
                            unit.team,
                            mount_x,
                            mount_y,
                            bullet,
                            unit_type.target_under_blocks,
                            frame.state.rules.core_capture,
                            targets,
                        )
                        .map(|target| target.id),
                };
                mount.retarget = if mount.target.is_none() {
                    self.target_interval
                } else {
                    self.target_switch_interval
                };
            }
            let target = mount
                .target
                .and_then(|id| self.resolve_target(id, mount.target_bullet.as_ref(), targets, world, combat, units));
            if target.as_ref().is_some_and(|target| match &self.behavior {
                WeaponBehavior::RepairBeam(config) => {
                    config.check_target(unit, target, bullet.range, world, units)
                }
                WeaponBehavior::PointDefense(config) => {
                    config.check_target(unit, target, bullet.range, combat)
                }
                WeaponBehavior::PointDefenseBullet(config) => {
                    config.check_target(unit, mount.target_bullet.as_ref().unwrap(), bullet.range, combat)
                }
                _ => self.check_target(unit.team, target, mount_x, mount_y, bullet.range),
            }) || target.is_none()
            {
                mount.target = None;
                mount.target_bullet = None;
            }
            let mut shoot = false;
            if let Some(target) = mount
                .target
                .and_then(|id| self.resolve_target(id, mount.target_bullet.as_ref(), targets, world, combat, units))
            {
                shoot = Mathf::within(
                    mount_x,
                    mount_y,
                    target.position.x,
                    target.position.y,
                    bullet.range + self.shoot_y.abs() + target.hit_size / 2.0,
                ) && can;
                let aim = if self.predict_target {
                    Predict::intercept_moving(
                        Vec2::new(unit.x, unit.y),
                        Vec2::new(unit.delta_x, unit.delta_y),
                        target.position,
                        target.delta,
                        Vec2::ZERO,
                        bullet.keep_velocity,
                        bullet.speed,
                        delta,
                    )
                } else {
                    target.position
                };
                mount.aim_x = aim.x;
                mount.aim_y = aim.y;
            }
            mount.shoot = shoot;
            mount.rotate = shoot;
        }
        if self.rotate && (mount.rotate || mount.shoot) && can {
            mount.target_rotation =
                Angles::angle_between(mount_x, mount_y, mount.aim_x, mount.aim_y) - unit.rotation;
            mount.rotation = Angles::move_toward(
                mount.rotation,
                mount.target_rotation,
                self.rotate_speed * delta,
            );
            if self.rotation_limit < 360.0 {
                let distance = Angles::angle_dist(mount.rotation, self.base_rotation);
                if distance > self.rotation_limit / 2.0 {
                    mount.rotation = Angles::move_toward(
                        mount.rotation,
                        self.base_rotation,
                        distance - self.rotation_limit / 2.0,
                    );
                }
            }
        } else if !self.rotate {
            mount.rotation = self.base_rotation;
            mount.target_rotation = Angles::angle_between(unit.x, unit.y, mount.aim_x, mount.aim_y);
        }
        let weapon_rotation = unit.rotation - 90.0
            + if self.rotate {
                mount.rotation
            } else {
                self.base_rotation
            };
        let bullet_x = mount_x + Angles::trnsx_xy(weapon_rotation, self.shoot_x, self.shoot_y);
        let bullet_y = mount_y + Angles::trnsy_xy(weapon_rotation, self.shoot_x, self.shoot_y);
        let shoot_angle =
            self.bullet_rotation(unit.x, unit.y, unit.rotation, mount, bullet_x, bullet_y);
        if self.always_shooting {
            mount.shoot = true;
        }
        if self.continuous && mount.bullet.is_some() {
            let active = combat.captured_bullet_mut(mount.bullet.as_ref().unwrap());
            if active.added && active.time < active.lifetime && active.type_id == self.bullet {
                active.set_rotation(weapon_rotation + 90.0);
                active.x = bullet_x;
                active.y = bullet_y;
                mount.reload = self.reload;
                mount.recoil = 1.0;
                unit.vel.add(Vec2::new(
                    Angles::trnsx(active.rotation() + 180.0, bullet.recoil * delta),
                    Angles::trnsy(active.rotation() + 180.0, bullet.recoil * delta),
                ));
                if self.shoot_sound != "none" {
                    mount.sound_started = true;
                    mount.events.push(WeaponEvent::SoundLoop {
                        name: self.shoot_sound.clone(),
                        unit: unit.id,
                        mount: mount.weapon_index,
                        x: bullet_x,
                        y: bullet_y,
                        playing: true,
                        volume: 1.0,
                    });
                }
                let shoot_length =
                    Mathf::dst(bullet_x, bullet_y, mount.aim_x, mount.aim_y).min(bullet.range);
                let current_length = Mathf::dst(bullet_x, bullet_y, active.aim_x, active.aim_y);
                mount.last_length = Mathf::approach_delta(
                    current_length,
                    shoot_length,
                    self.aim_change_speed,
                    delta,
                );
                active.aim_x = bullet_x + Angles::trnsx(shoot_angle, mount.last_length);
                active.aim_y = bullet_y + Angles::trnsy(shoot_angle, mount.last_length);
                if self.always_continuous && mount.shoot {
                    active.time = active.lifetime * bullet.optimal_life_fract * mount.warmup;
                    active.keep_alive = true;
                    unit.apply_status(
                        self.shoot_status,
                        self.shoot_status_duration,
                        unit_type,
                        &units.world.status_effects,
                        frame.state.rules.wave_team,
                        &mut world.rng,
                    );
                }
            } else {
                mount.bullet = None;
            }
        } else {
            mount.heat =
                (mount.heat - delta * unit.reload_multiplier / self.cooldown_time).max(0.0);
            if mount.sound_started {
                mount.events.push(WeaponEvent::SoundLoop {
                    name: self.shoot_sound.clone(),
                    unit: unit.id,
                    mount: mount.weapon_index,
                    x: bullet_x,
                    y: bullet_y,
                    playing: false,
                    volume: 1.0,
                });
            }
        }
        let was_flipped = mount.side;
        if self.other_side >= 0
            && self.alternate
            && mount.side == self.flip_sprite
            && (self.other_side as usize) < mount_count
            && mount.reload <= self.reload / 2.0
            && last_reload > self.reload / 2.0
        {
            if let Some(other) = other.as_deref_mut() {
                other.side = !other.side;
            } else if self.other_side as usize == mount.weapon_index {
                mount.side = !mount.side;
            }
            mount.side = !mount.side;
        }
        if self.active_sound != "none" && mount.shoot && can && mount.warmup >= self.min_warmup {
            mount.events.push(WeaponEvent::ActiveSound {
                name: self.active_sound.clone(),
                unit: unit.id,
                volume: self.active_sound_volume,
            });
        }
        let velocity = if unit.is_remote() {
            unit.vel.len()
        } else {
            Mathf::dst(0.0, 0.0, unit.delta_x, unit.delta_y) / delta
        };
        if mount.shoot
            && can
            && !(bullet.kill_shooter && mount.total_shots > 0)
            && (!self.alternate || was_flipped == self.flip_sprite)
            && mount.warmup >= self.min_warmup
            && velocity >= self.min_shoot_velocity
            && (self.max_shoot_velocity == -1.0 || velocity <= self.max_shoot_velocity)
            && (mount.reload <= 0.0001 || (self.always_continuous && mount.bullet.is_none()))
            && (self.always_shooting
                || Angles::within(
                    if self.rotate {
                        mount.rotation
                    } else {
                        unit.rotation + self.base_rotation
                    },
                    mount.target_rotation,
                    self.shoot_cone,
                ))
        {
            self.shoot_mount(
                unit,
                mount,
                unit_type,
                world,
                combat,
                frame,
                bullet_x,
                bullet_y,
                shoot_angle,
                units,
            )?;
            mount.reload = self.reload;
        }
        Ok(())
    }

    fn shoot_mount(
        &self,
        unit: &mut Unit,
        mount: &mut WeaponMount,
        unit_type: &UnitType,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        shoot_x: f32,
        shoot_y: f32,
        rotation: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        match &self.behavior {
            WeaponBehavior::RepairBeam(_) => return Ok(()),
            WeaponBehavior::PointDefense(config) => {
                config.shoot(
                    self, unit, mount, world, combat, frame, shoot_x, shoot_y, rotation, units,
                )?;
                return Ok(());
            }
            _ => {}
        }
        unit.apply_status(
            self.shoot_status,
            self.shoot_status_duration,
            unit_type,
            &units.world.status_effects,
            frame.state.rules.wave_team,
            &mut world.rng,
        );
        let bullet = &combat.bullet_types[self.bullet as usize];
        if self.shoot.base().first_shot_delay > 0.0 {
            mount.charging = true;
            mount.events.push(WeaponEvent::Sound {
                name: self.charge_sound.clone(),
                x: shoot_x,
                y: shoot_y,
                pitch: world.rng.random(self.sound_pitch_min, self.sound_pitch_max),
                volume: 1.0,
            });
            mount.events.push(WeaponEvent::Effect {
                name: bullet.charge_effect.clone(),
                x: shoot_x,
                y: shoot_y,
                rotation,
                color: Color::WHITE,
                parent: if bullet.keep_velocity || self.parentize_effects {
                    Some(unit.id)
                } else {
                    None
                },
            });
        }
        // Pattern callbacks and BulletType.create share one RNG stream, including immediate nested shots.
        let mut random = world.rng.clone();
        let barrel = std::cell::Cell::new(mount.barrel_counter);
        let result = self.shoot.try_shoot(
            mount.barrel_counter,
            &mut random,
            &mut |shot, random| {
                mount.total_shots = mount.total_shots.wrapping_add(1);
                mount.barrel_counter = barrel.get();
                if shot.delay > 0.0 {
                    world.timers.schedule(
                        shot.delay,
                        crate::entities::simulation_timers::SimulationTask::Weapon(
                            WeaponShotTask {
                                unit: unit.unit_ref(),
                                mount_index: mount.weapon_index,
                                barrel: barrel.get(),
                                shot,
                            },
                        ),
                    );
                    Ok(())
                } else {
                    std::mem::swap(&mut world.rng, random);
                    let result = self
                        .fire_bullet(unit, mount, unit_type, world, combat, frame, &shot, units);
                    std::mem::swap(&mut world.rng, random);
                    result
                }
            },
            Some(&mut || barrel.set(barrel.get().wrapping_add(1))),
        );
        mount.barrel_counter = barrel.get();
        world.rng = random;
        result
    }

    fn fire_bullet(
        &self,
        unit: &mut Unit,
        mount: &mut WeaponMount,
        unit_type: &UnitType,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        shot: &Shot,
        units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        if !unit.added {
            return Ok(());
        }
        mount.charging = false;
        let bullet = combat.bullet_types[self.bullet as usize].clone();
        let x_spread = world.rng.range(self.x_rand);
        let y_spread = world.rng.range(self.y_rand);
        let weapon_rotation = unit.rotation - 90.0
            + if self.rotate {
                mount.rotation
            } else {
                self.base_rotation
            };
        let mount_x = unit.x + Angles::trnsx_xy(unit.rotation - 90.0, self.x, self.y);
        let mount_y = unit.y + Angles::trnsy_xy(unit.rotation - 90.0, self.x, self.y);
        let bullet_x = mount_x
            + Angles::trnsx_xy(
                weapon_rotation,
                self.shoot_x + shot.x + x_spread,
                self.shoot_y + shot.y + y_spread,
            );
        let bullet_y = mount_y
            + Angles::trnsy_xy(
                weapon_rotation,
                self.shoot_x + shot.x + x_spread,
                self.shoot_y + shot.y + y_spread,
            );
        let shoot_angle =
            self.bullet_rotation(unit.x, unit.y, unit.rotation, mount, bullet_x, bullet_y)
                + shot.rotation;
        let base_life =
            (1.0 - self.life_rnd) + world.rng.random_max(self.life_rnd) + self.extra_life;
        let life_scale = if bullet.scale_life {
            base_life
                * (Mathf::dst(bullet_x, bullet_y, mount.aim_x, mount.aim_y) / bullet.range)
                    .clamp(0.0, 1.0)
        } else {
            base_life
        };
        let angle = shoot_angle + world.rng.range(self.inaccuracy + bullet.inaccuracy);
        let mut spawn = BulletSpawn::new(self.bullet, unit.team, bullet_x, bullet_y, angle);
        spawn.owner = Some(unit.id);
        spawn.owner_unit = Some(unit.unit_ref());
        spawn.shooter = unit.controller.projectile_shooter(unit.id);
        if spawn.shooter == Some(unit.id) {
            spawn.shooter_unit = Some(unit.unit_ref());
        }
        spawn.owner_velocity = Some(unit.vel);
        spawn.damage_multiplier = unit.damage_multiplier * frame.state.rules.unit_damage(unit.team);
        spawn.velocity_scale = (1.0 - self.velocity_rnd)
            + world.rng.random_max(self.velocity_rnd)
            + self.extra_velocity;
        spawn.lifetime_scale = life_scale;
        spawn.mover = shot.mover.clone();
        spawn.aim = Vec2::new(mount.aim_x, mount.aim_y);
        mount.bullet = combat
            .create_with_owner(world, spawn, units, unit, frame)?
            .map(|id| combat.bullet_ref(id).identity.clone());
        if self.continuous {
            if let Some(handle) = &mount.bullet {
                let active = combat.captured_bullet_mut(handle);
                let x = mount_x + Angles::trnsx_xy(weapon_rotation, self.shoot_x, self.shoot_y);
                let y = mount_y + Angles::trnsy_xy(weapon_rotation, self.shoot_x, self.shoot_y);
                let angle = self.bullet_rotation(unit.x, unit.y, unit.rotation, mount, x, y);
                active.aim_x = x + Angles::trnsx(angle, self.shoot_y + mount.last_length);
                active.aim_y = y + Angles::trnsy(angle, self.shoot_y + mount.last_length);
            }
        }
        if let WeaponBehavior::PointDefenseBullet(_) = &self.behavior {
            if let Some(target) = &mount.target_bullet {
                combat.captured_bullet_mut(mount.bullet.as_ref().unwrap()).data_bullet = Some(target.clone());
            }
        }
        mount.events.push(WeaponEvent::Sound {
            name: if self.continuous {
                self.initial_shoot_sound.clone()
            } else {
                self.shoot_sound.clone()
            },
            x: bullet_x,
            y: bullet_y,
            pitch: world.rng.random(self.sound_pitch_min, self.sound_pitch_max),
            volume: self.shoot_sound_volume,
        });
        if mount.allow_shoot_effects {
            mount.events.push(WeaponEvent::Effect {
                name: self.eject_effect.clone(),
                x: mount_x,
                y: mount_y,
                rotation: angle * if self.x < 0.0 { -1.0 } else { 1.0 },
                color: Color::WHITE,
                parent: None,
            });
            for name in [&bullet.shoot_effect, &bullet.smoke_effect] {
                mount.events.push(WeaponEvent::Effect {
                    name: name.clone(),
                    x: bullet_x,
                    y: bullet_y,
                    rotation: angle,
                    color: bullet.hit_color,
                    parent: Some(unit.id),
                });
            }
        }
        unit.vel.add(Vec2::new(
            Angles::trnsx(shoot_angle + 180.0, bullet.recoil),
            Angles::trnsy(shoot_angle + 180.0, bullet.recoil),
        ));
        mount.events.push(WeaponEvent::Shake {
            intensity: self.shake,
            duration: self.shake,
            x: bullet_x,
            y: bullet_y,
        });
        mount.recoil = 1.0;
        if self.recoils > 0 {
            mount.recoils.as_mut().unwrap()[(mount.barrel_counter % self.recoils) as usize] = 1.0;
        }
        mount.heat = 1.0;
        Ok(())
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
