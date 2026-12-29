// Source: core/src/mindustry/type/Weapon.java
// Source: core/src/mindustry/entities/Predict.java
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        BulletSpawn, CombatWorld, UnitCombatAccess,
        bullet::{BulletData, BulletDefinition, BulletType},
        comp::unit_comp::Unit,
        pattern::{Pattern, Shot},
        predict::Predict,
        units::weapon_mount::{
            WeaponEvent, WeaponMount, WeaponMountRef, WeaponSoundLoop, WeaponTarget, WeaponTargetRef,
        },
    },
    graphics::draw::{RegionSource, TextureRegion},
    type_::{
        UnitType,
        weapons::{
            BuildWeapon, MineWeapon, PointDefenseBulletWeapon, PointDefenseWeapon, RepairBeamWeapon,
        },
    },
};

impl Predict {
    /// BulletType overload shared by autonomous mounts and AIController.
    pub(crate) fn intercept_bullet(
        unit: &Unit,
        target: &WeaponTarget,
        bullet: &BulletType,
        delta: f32,
    ) -> Vec2 {
        if bullet.follow_aim_speed > 0.0 || bullet.speed < 0.01 {
            return target.position;
        }
        Self::intercept_moving(
            Vec2::new(unit.x, unit.y),
            Vec2::new(unit.delta_x, unit.delta_y),
            target.position,
            target.delta,
            Vec2::ZERO,
            bullet.keep_velocity,
            bullet.speed,
            delta,
        )
    }
}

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
    let previous = {
        let mut mount = task.mount.borrow_mut();
        std::mem::replace(&mut mount.barrel_counter, task.barrel)
    };
    if units.resolve_ref(world, &task.unit, None).added {
        let (mut unit, occupied) = units.take_group_unit(&task.unit);
        let (source, index) = {
            let mount = task.mount.borrow();
            (units.unit_type_ref(mount.source_type), mount.weapon_index)
        };
        let result = source.weapons[index].fire_bullet(
            &mut unit,
            &task.mount,
            world,
            combat,
            frame,
            &task.shot,
            &mut UnitCombatAccess::new(units),
        );
        units.restore_updated_unit(unit, occupied);
        result?;
    }
    task.mount.borrow_mut().barrel_counter = previous;
    Ok(())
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
    pub region: Option<TextureRegion>,
    pub heat_region: Option<TextureRegion>,
    pub cell_region: Option<TextureRegion>,
    pub outline_region: Option<TextureRegion>,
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
            region: None,
            heat_region: None,
            cell_region: None,
            outline_region: None,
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
    pub fn load(&mut self, atlas: &dyn RegionSource) {
        self.region = Some(atlas.region(&self.name));
        self.heat_region = Some(atlas.region(&format!("{}-heat", self.name)));
        self.cell_region = Some(atlas.region(&format!("{}-cell", self.name)));
        self.outline_region = Some(atlas.region(&format!("{}-outline", self.name)));
        for part in &mut self.parts {
            part.turret_shading = false;
            part.load(&self.name);
        }
        if let WeaponBehavior::RepairBeam(repair) = &mut self.behavior {
            repair.load(atlas);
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
    fn resolve_target(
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
    pub fn update(
        &self,
        unit: &mut Unit,
        handle: &WeaponMountRef,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        if let WeaponBehavior::Mine(config) = &self.behavior {
            config.before_update(
                self,
                unit,
                &mut handle.borrow_mut(),
                world,
                units.unit_type(unit.type_id),
                &frame.state.rules,
                frame.state.rules.editor,
            );
        }
        if let WeaponBehavior::Build(config) = &self.behavior {
            config.before_update(
                self,
                unit,
                &mut handle.borrow_mut(),
                world,
                units.unit_type(unit.type_id),
                &frame.state.rules,
                frame.state.rules.editor,
            );
        }
        self.update_mount(unit, handle, world, combat, frame, delta, units)?;
        if let WeaponBehavior::RepairBeam(config) = &self.behavior {
            config.after_update(self, unit, handle, world, combat, units, delta, frame)?;
        }
        Ok(())
    }

    fn update_mount(
        &self,
        unit: &mut Unit,
        handle: &WeaponMountRef,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        let mut guard = handle.borrow_mut();
        let mount = &mut *guard;
        let bullet = &combat.bullet_types[self.bullet as usize].clone();
        let can = unit.can_shoot(units.unit_type(unit.type_id));
        let last_reload = mount.reload;
        mount.reload = Mathf::max_zero(mount.reload - delta * unit.reload_multiplier);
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
            // Each mount queries the live owners at the source retarget point;
            // earlier weapons may have synchronously changed membership or bodies.
            let targeting = crate::ai::types::AiContext {
                world,
                units: &*units.world,
                state: frame.state,
                paths: frame.paths,
                combat,
                fog: frame.fog,
                spawns: frame.spawner.get_spawns(),
                avoidance: units.ai.avoidance.visible_avoidance(),
                time: world.time,
                delta,
            };
            mount.retarget -= delta;
            if mount.retarget <= 0.0 {
                mount.target = match &self.behavior {
                    WeaponBehavior::RepairBeam(config) => config
                        .find_target(unit, mount_x, mount_y, bullet.range, world, units)
                        .map(|target| target.reference.clone()),
                    WeaponBehavior::PointDefense(config) => config
                        .find_target(unit, mount_x, mount_y, bullet.range, combat)
                        .map(|target| target.reference.clone()),
                    WeaponBehavior::PointDefenseBullet(config) => {
                        config.find_target(unit, mount_x, mount_y, bullet.range, combat)
                    }
                    _ => self.find_target(
                        unit,
                        units.unit_type(unit.type_id),
                        &targeting,
                        mount_x,
                        mount_y,
                        bullet,
                    ),
                };
                mount.retarget = if mount.target.is_none() {
                    self.target_interval
                } else {
                    self.target_switch_interval
                };
            }
            let target = mount
                .target
                .as_ref()
                .and_then(|reference| self.resolve_target(reference, world, combat, units, unit));
            if target.as_ref().is_some_and(|target| match &self.behavior {
                WeaponBehavior::RepairBeam(config) => {
                    config.check_target(unit, target, bullet.range, world, units)
                }
                WeaponBehavior::PointDefense(config) => {
                    config.check_target(unit, target, bullet.range, combat)
                }
                WeaponBehavior::PointDefenseBullet(config) => {
                    config.check_target(unit, target, bullet.range, combat)
                }
                _ => self.check_target(
                    &targeting,
                    unit,
                    &target.reference,
                    mount_x,
                    mount_y,
                    bullet.range,
                ),
            }) || target.is_none()
            {
                mount.target = None;
            }
            let mut shoot = false;
            if let Some(target) = mount
                .target
                .as_ref()
                .and_then(|reference| self.resolve_target(reference, world, combat, units, unit))
            {
                shoot = Mathf::within(
                    mount_x,
                    mount_y,
                    target.position.x,
                    target.position.y,
                    bullet.range + self.shoot_y.abs() + target.hit_size / 2.0,
                ) && can;
                let aim = if self.predict_target {
                    Predict::intercept_bullet(unit, &target, bullet, delta)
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
        let mut apply_shoot_status = false;
        if self.continuous && let Some(reference) = &mount.bullet {
            let active = combat.captured_bullet_mut(reference);
            if !active.added || active.time >= active.lifetime || active.type_id != self.bullet {
                mount.bullet = None;
            } else {
                active.set_rotation(weapon_rotation + 90.0);
                active.x = bullet_x;
                active.y = bullet_y;
                mount.reload = self.reload;
                mount.recoil = 1.0;
                let mut offset = Vec2::ZERO;
                offset.trns(active.rotation() + 180.0, bullet.recoil * delta);
                unit.vel.add(offset);
                if self.shoot_sound != "none" && !frame.services.headless {
                    let sound = mount.sound.get_or_insert_with(|| {
                        std::rc::Rc::new(WeaponSoundLoop {
                            name: self.shoot_sound.clone(),
                            voice: Default::default(),
                        })
                    });
                    units.weapon_events.push(WeaponEvent::SoundLoop {
                        sound: sound.clone(),
                        x: bullet_x,
                        y: bullet_y,
                        playing: true,
                    });
                }
                let shoot_length = Mathf::min(
                    Mathf::dst(bullet_x, bullet_y, mount.aim_x, mount.aim_y),
                    bullet.range,
                );
                let current_length = Mathf::dst(bullet_x, bullet_y, active.aim_x, active.aim_y);
                mount.last_length = Mathf::approach_delta(
                    current_length,
                    shoot_length,
                    self.aim_change_speed,
                    delta,
                );
                offset
                    .trns(shoot_angle, mount.last_length)
                    .add_xy(bullet_x, bullet_y);
                active.aim_x = offset.x;
                active.aim_y = offset.y;
                if self.always_continuous && mount.shoot {
                    active.time = active.lifetime * bullet.optimal_life_fract * mount.warmup;
                    active.keep_alive = true;
                    apply_shoot_status = true;
                }
            }
        } else {
            mount.heat =
                Mathf::max_zero(mount.heat - delta * unit.reload_multiplier / self.cooldown_time);
            if let Some(sound) = &mount.sound {
                units.weapon_events.push(WeaponEvent::SoundLoop {
                    sound: sound.clone(),
                    x: bullet_x,
                    y: bullet_y,
                    playing: false,
                });
            }
        }
        // Status reactions may synchronously destroy the owner and fire its weapons.
        drop(guard);
        if apply_shoot_status {
            units.apply_status_ref(
                world,
                combat,
                frame,
                &unit.unit_ref(),
                self.shoot_status,
                self.shoot_status_duration,
                Some(unit),
            )?;
        }
        let mut guard = handle.borrow_mut();
        let mount = &mut *guard;
        let was_flipped = mount.side;
        if self.other_side >= 0
            && self.alternate
            && mount.side == self.flip_sprite
            && (self.other_side as usize) < unit.mounts.len()
            && mount.reload <= self.reload / 2.0
            && last_reload > self.reload / 2.0
        {
            let other = &unit.mounts[self.other_side as usize];
            // When both references are identical Java toggles the same flag twice.
            if !std::rc::Rc::ptr_eq(other, handle) {
                let mut other = other.borrow_mut();
                other.side = !other.side;
                mount.side = !mount.side;
            }
        }
        if !frame.services.headless
            && self.active_sound != "none"
            && mount.shoot
            && can
            && mount.warmup >= self.min_warmup
        {
            units.weapon_events.push(WeaponEvent::ActiveSound {
                name: self.active_sound.clone(),
                x: unit.x,
                y: unit.y,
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
            drop(guard);
            self.shoot_mount(
                unit,
                handle,
                world,
                combat,
                frame,
                bullet_x,
                bullet_y,
                shoot_angle,
                units,
            )?;
            handle.borrow_mut().reload = self.reload;
        }
        Ok(())
    }

    fn shoot_mount(
        &self,
        unit: &mut Unit,
        handle: &WeaponMountRef,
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
                    self, unit, handle, world, combat, frame, shoot_x, shoot_y, rotation, units,
                )?;
                return Ok(());
            }
            _ => {}
        }
        units.apply_status_ref(
            world,
            combat,
            frame,
            &unit.unit_ref(),
            self.shoot_status,
            self.shoot_status_duration,
            Some(unit),
        )?;
        let bullet = &combat.bullet_types[self.bullet as usize];
        if self.shoot.base().first_shot_delay > 0.0 {
            handle.borrow_mut().charging = true;
            // Sound.at evaluates its random pitch even when the server has no audio backend.
            let pitch = world.rng.random(self.sound_pitch_min, self.sound_pitch_max);
            if !frame.services.headless {
                units.weapon_events.push(WeaponEvent::Sound {
                    name: self.charge_sound.clone(),
                    x: shoot_x,
                    y: shoot_y,
                    pitch,
                    volume: 1.0,
                });
            }
            let parentize = bullet.keep_velocity || self.parentize_effects;
            frame.emit_effect_data_with_parent(
                &world.timers,
                &bullet.charge_effect,
                shoot_x,
                shoot_y,
                rotation,
                Color::WHITE,
                parentize.then(|| {
                    std::rc::Rc::new(unit.unit_ref()) as crate::entities::effect::EffectData
                }),
                parentize.then_some(unit.id),
                |_| {
                    Some(crate::entities::comp::ParentTransform {
                        position: Vec2::new(unit.x, unit.y),
                        rotation: Some(unit.rotation),
                    })
                },
            );
        }
        // Pattern callbacks and BulletType.create share one RNG stream, including immediate nested shots.
        let mut random = world.rng.clone();
        let barrel = handle.borrow().barrel_counter;
        let result = self.shoot.try_shoot(
            barrel,
            &mut random,
            &mut |shot, random| {
                let barrel = {
                    let mut mount = handle.borrow_mut();
                    mount.total_shots = mount.total_shots.wrapping_add(1);
                    mount.barrel_counter
                };
                if shot.delay > 0.0 {
                    world.timers.schedule(
                        shot.delay,
                        crate::entities::simulation_timers::SimulationTask::Weapon(
                            WeaponShotTask {
                                unit: unit.unit_ref(),
                                mount: handle.clone(),
                                barrel,
                                shot,
                            },
                        ),
                    );
                    Ok(())
                } else {
                    std::mem::swap(&mut world.rng, random);
                    let result =
                        self.fire_bullet(unit, handle, world, combat, frame, &shot, units);
                    std::mem::swap(&mut world.rng, random);
                    result
                }
            },
            Some(&mut || {
                let mut mount = handle.borrow_mut();
                mount.barrel_counter = mount.barrel_counter.wrapping_add(1);
            }),
        );
        world.rng = random;
        result
    }

    fn fire_bullet(
        &self,
        unit: &mut Unit,
        handle: &WeaponMountRef,
        world: &mut World,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        shot: &Shot,
        units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        if !unit.added {
            return Ok(());
        }
        let mut guard = handle.borrow_mut();
        let mount = &mut *guard;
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
                * Mathf::clamp(Mathf::dst(bullet_x, bullet_y, mount.aim_x, mount.aim_y) / bullet.range)
        } else {
            base_life
        };
        let angle = shoot_angle + world.rng.range(self.inaccuracy + bullet.inaccuracy);
        let mut spawn = BulletSpawn::new(self.bullet, unit.team, bullet_x, bullet_y, angle);
        spawn.set_weapon_owner(unit);
        spawn.velocity_scale = (1.0 - self.velocity_rnd)
            + world.rng.random_max(self.velocity_rnd)
            + self.extra_velocity;
        spawn.lifetime_scale = life_scale;
        spawn.mover = shot.mover.clone();
        spawn.aim = Vec2::new(mount.aim_x, mount.aim_y);
        if let Some(WeaponTargetRef::Building(reference)) = &mount.target {
            // BulletType.create uses the targeted building's tile, not the predicted aim point.
            spawn.aim_building = Some(reference.clone());
        }
        // BulletType.create can call UnitComp.destroy before the assignment.
        drop(guard);
        let created = combat.create_with_owner(world, spawn, units, unit, frame)?;
        let mut guard = handle.borrow_mut();
        let mount = &mut *guard;
        mount.bullet = created;
        if self.continuous {
            let active = combat.captured_bullet_mut(mount.bullet.as_ref().unwrap());
            let weapon_rotation = unit.rotation - 90.0
                + if self.rotate { mount.rotation } else { self.base_rotation };
            let mount_x = unit.x + Angles::trnsx_xy(unit.rotation - 90.0, self.x, self.y);
            let mount_y = unit.y + Angles::trnsy_xy(unit.rotation - 90.0, self.x, self.y);
            let x = mount_x + Angles::trnsx_xy(weapon_rotation, self.shoot_x, self.shoot_y);
            let y = mount_y + Angles::trnsy_xy(weapon_rotation, self.shoot_x, self.shoot_y);
            let angle = self.bullet_rotation(unit.x, unit.y, unit.rotation, mount, x, y);
            let mut aim = Vec2::ZERO;
            aim.trns(angle, self.shoot_y + mount.last_length).add_xy(x, y);
            active.aim_x = aim.x;
            active.aim_y = aim.y;
        }
        if let WeaponBehavior::PointDefenseBullet(_) = &self.behavior {
            if let Some(WeaponTargetRef::Bullet(target)) = &mount.target {
                let bullet = combat.captured_bullet_mut(mount.bullet.as_ref().unwrap());
                bullet.data = Some(BulletData::Bullet(target.clone()));
            }
        }
        let pitch = world.rng.random(self.sound_pitch_min, self.sound_pitch_max);
        if !frame.services.headless {
            units.weapon_events.push(WeaponEvent::Sound {
                name: if self.continuous {
                    self.initial_shoot_sound.clone()
                } else {
                    self.shoot_sound.clone()
                },
                x: bullet_x,
                y: bullet_y,
                pitch,
                volume: self.shoot_sound_volume,
            });
        }
        if mount.allow_shoot_effects {
            frame.emit_plain_effect(
                &world.timers,
                &self.eject_effect,
                mount_x,
                mount_y,
                angle * if self.x < 0.0 { -1.0 } else { 1.0 },
                Color::WHITE,
            );
            let bullet = &combat.bullet_types[self.bullet as usize];
            frame.emit_effect_data_with_parent(
                &world.timers,
                &bullet.shoot_effect,
                bullet_x,
                bullet_y,
                angle,
                bullet.hit_color,
                Some(std::rc::Rc::new(unit.unit_ref())),
                Some(unit.id),
                |_| {
                    Some(crate::entities::comp::ParentTransform {
                        position: Vec2::new(unit.x, unit.y),
                        rotation: Some(unit.rotation),
                    })
                },
            );
            let bullet = &combat.bullet_types[self.bullet as usize];
            frame.emit_effect_data_with_parent(
                &world.timers,
                &bullet.smoke_effect,
                bullet_x,
                bullet_y,
                angle,
                bullet.hit_color,
                Some(std::rc::Rc::new(unit.unit_ref())),
                Some(unit.id),
                |_| {
                    Some(crate::entities::comp::ParentTransform {
                        position: Vec2::new(unit.x, unit.y),
                        rotation: Some(unit.rotation),
                    })
                },
            );
        }
        let recoil = combat.bullet_types[self.bullet as usize].recoil;
        let mut impulse = Vec2::ZERO;
        impulse.trns(shoot_angle + 180.0, recoil);
        unit.vel.add(impulse);
        if !frame.services.headless {
            units.weapon_events.push(WeaponEvent::Shake {
                intensity: self.shake,
                duration: self.shake,
                x: bullet_x,
                y: bullet_y,
            });
        }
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
