// Source: core/src/mindustry/type/Weapon.java
//! Game callbacks receive the original Weapon and WeaponMount allocations.
use super::{WeaponRef, weapon::{WeaponBehavior, WeaponShotTask}, weapons::{RepairBeamWeapon, PointDefenseWeapon}};
use crate::{
    ContentId,
    arc::{graphics::Color, math::{Angles, Mathf, Vec2}},
    core::{World, runtime_context::UnitFrameContext},
    entities::{BulletSpawn, CombatWorld, UnitCombatAccess, Unit,
        bullet::BulletDefinition, pattern::Shot, predict::Predict,
        units::weapon_mount::{WeaponEvent, WeaponMountRef, WeaponTargetRef}},
};

impl WeaponRef {
    pub fn range(&self, bullets: &[BulletDefinition]) -> f32 {
        bullets[self.read(|weapon| weapon.bullet) as usize].range
    }
    pub fn dps(&self, bullets: &[BulletDefinition], unit_dps: &dyn Fn(&crate::ctype::ContentRef) -> f32) -> f32 {
        let repair = self.read(|weapon| matches!(&weapon.behavior, WeaponBehavior::RepairBeam(_)));
        if repair { return 0.0; }
        let bullet = self.read(|weapon| weapon.bullet);
        let damage = BulletDefinition::estimate_dps(bullet, bullets, unit_dps);
        let reload = self.read(|weapon| weapon.reload);
        let shoot = self.read(|weapon| weapon.shoot.clone());
        damage / reload * shoot.base().shots as f32 * 60.0
    }
    pub fn update(
        &self, unit: &mut Unit, mount_ref: &WeaponMountRef,
        world: &mut World, combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>, delta: f32,
        units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        // Source targeting and interpolation contain no mutation-capable game
        // callbacks. The original receivers are borrowed only for that segment.
        let (can, last_reload, weapon_rotation, bullet_x, bullet_y, shoot_angle) = {
            let weapon = self.borrow();
            let mut mount = mount_ref.borrow_mut();
            let unit_type = units.world.resolve_unit_type(unit.type_ref());
            match &weapon.behavior {
                WeaponBehavior::Mine(config) => config.before_update(&weapon, unit, &mut mount, world, unit_type, &frame.state.rules.borrow(), frame.state.rules.borrow().editor),
                WeaponBehavior::Build(config) => config.before_update(&weapon, unit, &mut mount, world, unit_type, &frame.state.rules.borrow(), frame.state.rules.borrow().editor),
                _ => {},
            }
        let bullet = &combat.bullet_types[weapon.bullet as usize];
        let can = unit.can_shoot(unit_type);
        let last_reload = mount.reload;
        mount.reload = (mount.reload - delta * unit.reload_multiplier).max(0.0);
        mount.recoil = Mathf::approach_delta(
            mount.recoil,
            0.0,
            unit.reload_multiplier / weapon.recoil_time,
            delta,
        );
        if weapon.recoils > 0 {
            let recoils = mount
                .recoils
                .get_or_insert_with(|| vec![0.0; weapon.recoils as usize]);
            for recoil in recoils {
                *recoil = Mathf::approach_delta(
                    *recoil,
                    0.0,
                    unit.reload_multiplier / weapon.recoil_time,
                    delta,
                );
            }
        }
        mount.smooth_reload = Mathf::lerp_delta(
            mount.smooth_reload,
            mount.reload / weapon.reload,
            weapon.smooth_reload_speed,
            delta,
        );
        mount.charge = if mount.charging && weapon.shoot.base().first_shot_delay > 0.0 {
            Mathf::approach_delta(
                mount.charge,
                1.0,
                1.0 / weapon.shoot.base().first_shot_delay,
                delta,
            )
        } else {
            0.0
        };
        let warmup_target = if (can && mount.shoot)
            || (weapon.continuous && mount.bullet.is_some())
            || mount.charging
        {
            1.0
        } else {
            0.0
        };
        mount.warmup = if weapon.linear_warmup {
            Mathf::approach_delta(mount.warmup, warmup_target, weapon.shoot_warmup_speed, delta)
        } else {
            Mathf::lerp_delta(mount.warmup, warmup_target, weapon.shoot_warmup_speed, delta)
        };
        let mount_x = unit.x + Angles::trnsx_xy(unit.rotation - 90.0, weapon.x, weapon.y);
        let mount_y = unit.y + Angles::trnsy_xy(unit.rotation - 90.0, weapon.x, weapon.y);
        if !weapon.controllable && weapon.auto_target {
            // Each mount queries the live owners at the source retarget point;
            // earlier weapons may have synchronously changed membership or bodies.
            let targeting = crate::ai::types::AiContext {
                world,
                units: &*units.world,
                state: frame.state,
                paths: frame.paths,
                combat,
                fog: frame.fog,
                spawns: &units.ai.frame_spawns,
                avoidance: units.ai.avoidance.visible_avoidance(),
                time: world.time,
                delta,
            };
            mount.retarget -= delta;
            if mount.retarget <= 0.0 {
                mount.target = match &weapon.behavior {
                    WeaponBehavior::RepairBeam(config) => config
                        .find_target(unit, mount_x, mount_y, bullet.range, world, units)
                        .map(|target| target.reference.clone()),
                    WeaponBehavior::PointDefense(config) => config
                        .find_target(unit, mount_x, mount_y, bullet.range, combat)
                        .map(|target| target.reference.clone()),
                    WeaponBehavior::PointDefenseBullet(config) => {
                        config.find_target(unit, mount_x, mount_y, bullet.range, combat)
                    }
                    _ => weapon.find_target(unit, unit_type, &targeting, mount_x, mount_y, bullet),
                };
                mount.retarget = if mount.target.is_none() {
                    weapon.target_interval
                } else {
                    weapon.target_switch_interval
                };
            }
            let target = mount
                .target
                .as_ref()
                .and_then(|reference| weapon.resolve_target(reference, world, combat, units, unit));
            if target.as_ref().is_some_and(|target| match &weapon.behavior {
                WeaponBehavior::RepairBeam(config) => {
                    config.check_target(unit, target, bullet.range, world, units)
                }
                WeaponBehavior::PointDefense(config) => {
                    config.check_target(unit, target, bullet.range, combat)
                }
                WeaponBehavior::PointDefenseBullet(config) => {
                    config.check_target(unit, target, bullet.range, combat)
                }
                _ => weapon.check_target(&targeting, unit, &target.reference, mount_x, mount_y, bullet.range),
            }) || target.is_none()
            {
                mount.target = None;
            }
            let mut shoot = false;
            if let Some(target) = mount
                .target
                .as_ref()
                .and_then(|reference| weapon.resolve_target(reference, world, combat, units, unit))
            {
                shoot = Mathf::within(
                    mount_x,
                    mount_y,
                    target.position.x,
                    target.position.y,
                    bullet.range + weapon.shoot_y.abs() + target.hit_size / 2.0,
                ) && can;
                let aim = if weapon.predict_target {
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
        if weapon.rotate && (mount.rotate || mount.shoot) && can {
            mount.target_rotation =
                Angles::angle_between(mount_x, mount_y, mount.aim_x, mount.aim_y) - unit.rotation;
            mount.rotation = Angles::move_toward(
                mount.rotation,
                mount.target_rotation,
                weapon.rotate_speed * delta,
            );
            if weapon.rotation_limit < 360.0 {
                let distance = Angles::angle_dist(mount.rotation, weapon.base_rotation);
                if distance > weapon.rotation_limit / 2.0 {
                    mount.rotation = Angles::move_toward(
                        mount.rotation,
                        weapon.base_rotation,
                        distance - weapon.rotation_limit / 2.0,
                    );
                }
            }
        } else if !weapon.rotate {
            mount.rotation = weapon.base_rotation;
            mount.target_rotation = Angles::angle_between(unit.x, unit.y, mount.aim_x, mount.aim_y);
        }
        let weapon_rotation = unit.rotation - 90.0
            + if weapon.rotate {
                mount.rotation
            } else {
                weapon.base_rotation
            };
        let bullet_x = mount_x + Angles::trnsx_xy(weapon_rotation, weapon.shoot_x, weapon.shoot_y);
        let bullet_y = mount_y + Angles::trnsy_xy(weapon_rotation, weapon.shoot_x, weapon.shoot_y);
        let shoot_angle =
            weapon.bullet_rotation(unit.x, unit.y, unit.rotation, &mount, bullet_x, bullet_y);
        if weapon.always_shooting {
            mount.shoot = true;
        }

            (can, last_reload, weapon_rotation, bullet_x, bullet_y, shoot_angle)
        };
        let continuous = self.read(|weapon| weapon.continuous);
        let bullet_handle = mount_ref.borrow().bullet.clone();
        if continuous && bullet_handle.is_some() {
            let handle = bullet_handle.unwrap();
            let valid = {
                let bullet = combat.captured_bullet_ref(&handle);
                bullet.added && bullet.time < bullet.lifetime && bullet.type_id == self.read(|weapon| weapon.bullet)
            };
            if valid {
                {
                    let active = combat.captured_bullet_mut(&handle);
                    active.set_rotation(weapon_rotation + 90.0);
                    active.x = bullet_x;
                    active.y = bullet_y;
                    mount_ref.borrow_mut().reload = self.read(|weapon| weapon.reload);
                    mount_ref.borrow_mut().recoil = 1.0;
                }
                let recoil = combat.bullet_types[self.read(|weapon| weapon.bullet) as usize].recoil;
                let rotation = combat.captured_bullet_ref(&handle).rotation();
                unit.vel.add(Vec2::new(Angles::trnsx(rotation + 180.0, recoil * delta), Angles::trnsy(rotation + 180.0, recoil * delta)));
                let shoot_sound = self.read(|weapon| weapon.shoot_sound.clone());
                if shoot_sound != "none" && !frame.services.headless {
                    if mount_ref.borrow().sound.is_none() {
                        let sound = frame.services.new_sound_loop(&shoot_sound, 1.0);
                        mount_ref.borrow_mut().sound = sound;
                    }
                    // SoundBackend operates on mixer voices, not the simulation.
                    if let Some(sound) = &mut mount_ref.borrow_mut().sound {
                        frame.services.update_sound_loop(&mut world.rng, sound, bullet_x, bullet_y, true, 1.0, delta);
                    }
                }
                {
                    let mut mount = mount_ref.borrow_mut();
                    let range = combat.bullet_types[self.read(|weapon| weapon.bullet) as usize].range;
                    let active = combat.captured_bullet_mut(&handle);
                    let shoot_length = Mathf::dst(bullet_x, bullet_y, mount.aim_x, mount.aim_y).min(range);
                    let current_length = Mathf::dst(bullet_x, bullet_y, active.aim_x, active.aim_y);
                    mount.last_length = Mathf::approach_delta(current_length, shoot_length, self.read(|weapon| weapon.aim_change_speed), delta);
                    active.aim_x = bullet_x + Angles::trnsx(shoot_angle, mount.last_length);
                    active.aim_y = bullet_y + Angles::trnsy(shoot_angle, mount.last_length);
                }
                if self.read(|weapon| weapon.always_continuous) && mount_ref.borrow().shoot {
                    let optimal = combat.bullet_types[self.read(|weapon| weapon.bullet) as usize].optimal_life_fract;
                    {
                        let active = combat.captured_bullet_mut(&handle);
                        active.time = active.lifetime * optimal * mount_ref.borrow().warmup;
                        active.keep_alive = true;
                    }
                    self.apply_shoot_status(unit, world, combat, units, frame)?;
                }
            } else {
                mount_ref.borrow_mut().bullet = None;
            }
        } else {
            let heat = (mount_ref.borrow().heat - delta * unit.reload_multiplier / self.read(|weapon| weapon.cooldown_time)).max(0.0);
            mount_ref.borrow_mut().heat = heat;
            if let Some(sound) = &mut mount_ref.borrow_mut().sound {
                frame.services.update_sound_loop(&mut world.rng, sound, bullet_x, bullet_y, false, 1.0, delta);
            }
        }
        let was_flipped = mount_ref.borrow().side;
        let alternate = {
            let weapon = self.borrow();
            let mount = mount_ref.borrow();
            weapon.other_side >= 0 && weapon.alternate && mount.side == weapon.flip_sprite
                && (weapon.other_side as usize) < unit.mounts.len()
                && mount.reload <= weapon.reload / 2.0 && last_reload > weapon.reload / 2.0
        };
        if alternate {
            // The source reads the Unit's current array here, not the array
            // captured by the enclosing enhanced-for loop before a callback.
            let other = unit.mounts.get(self.read(|weapon| weapon.other_side) as usize).unwrap();
            let side = other.borrow().side;
            other.borrow_mut().side = !side;
            let side = mount_ref.borrow().side;
            mount_ref.borrow_mut().side = !side;
        }
        let active = {
            let weapon = self.borrow(); let mount = mount_ref.borrow();
            !frame.services.headless && weapon.active_sound != "none" && mount.shoot && can && mount.warmup >= weapon.min_warmup
        };
        if active {
            let (sound, volume) = self.read(|weapon| (weapon.active_sound.clone(), weapon.active_sound_volume));
            frame.services.sound_loop_at(&sound, unit.x, unit.y, volume, 1.0);
        }
        let velocity = if unit.is_remote() { unit.vel.len() } else { Mathf::dst(0.0, 0.0, unit.delta_x, unit.delta_y) / delta };
        let shoot = {
            let weapon = self.borrow(); let mount = mount_ref.borrow();
            let bullet = &combat.bullet_types[weapon.bullet as usize];
            mount.shoot && can && !(bullet.kill_shooter && mount.total_shots > 0)
                && (!weapon.alternate || was_flipped == weapon.flip_sprite)
                && mount.warmup >= weapon.min_warmup && velocity >= weapon.min_shoot_velocity
                && (weapon.max_shoot_velocity == -1.0 || velocity <= weapon.max_shoot_velocity)
                && (mount.reload <= 0.0001 || (weapon.always_continuous && mount.bullet.is_none()))
                && (weapon.always_shooting || Angles::within(if weapon.rotate { mount.rotation } else { unit.rotation + weapon.base_rotation }, mount.target_rotation, weapon.shoot_cone))
        };
        if shoot {
            self.shoot_mount(unit, mount_ref, world, combat, frame, bullet_x, bullet_y, shoot_angle, units)?;
            mount_ref.borrow_mut().reload = self.read(|weapon| weapon.reload);
        }
        if self.read(|weapon| matches!(&weapon.behavior, WeaponBehavior::RepairBeam(_))) {
            RepairBeamWeapon::after_update(self, unit, mount_ref, world, combat, units, delta, frame)?;
        }
        Ok(())
    }
    fn apply_shoot_status(&self, unit: &mut Unit, world: &mut World, combat: &mut CombatWorld, units: &mut UnitCombatAccess<'_>, frame: &mut UnitFrameContext<'_, '_>) -> std::io::Result<()> {
        let effect = self.read(|weapon| weapon.shoot_status.clone());
        let duration = self.read(|weapon| weapon.shoot_status_duration);
        if let Some(effect) = effect {
            let reference = unit.unit_ref();
            let wave_team = frame.state.rules.borrow().wave_team;
            units.apply_status_ref(world, combat, &reference, &effect, duration, wave_team, Some(unit), frame)?;
        }
        Ok(())
    }
    fn shoot_mount(
        &self, unit: &mut Unit, mount: &WeaponMountRef,
        world: &mut World, combat: &mut CombatWorld, frame: &mut UnitFrameContext<'_, '_>,
        shoot_x: f32, shoot_y: f32, rotation: f32, units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        if self.read(|weapon| matches!(&weapon.behavior, WeaponBehavior::RepairBeam(_))) { return Ok(()); }
        if self.read(|weapon| matches!(&weapon.behavior, WeaponBehavior::PointDefense(_))) {
            return PointDefenseWeapon::shoot(self, unit, mount, world, combat, frame, shoot_x, shoot_y, rotation, units);
        }
        self.apply_shoot_status(unit, world, combat, units, frame)?;
        let shoot = self.read(|weapon| weapon.shoot.clone());
        if shoot.base().first_shot_delay > 0.0 {
            mount.borrow_mut().charging = true;
            let sound = self.read(|weapon| weapon.charge_sound.clone());
            let min = self.read(|weapon| weapon.sound_pitch_min);
            let max = self.read(|weapon| weapon.sound_pitch_max);
            let pitch = world.rng.random(min, max);
            frame.services.sound_at(&mut world.rng, &sound, shoot_x, shoot_y, pitch, 1.0);
            let (effect, parentize) = {
                let weapon = self.borrow(); let bullet = &combat.bullet_types[weapon.bullet as usize];
                (bullet.charge_effect.clone(), bullet.keep_velocity || weapon.parentize_effects)
            };
            frame.emit_effect_data_with_parent(&world.timers, &effect, shoot_x, shoot_y, rotation, Color::WHITE,
                parentize.then(|| std::rc::Rc::new(unit.unit_ref()) as crate::entities::effect::EffectData), parentize.then_some(unit.id),
                |_| Some(crate::entities::comp::ParentTransform { position: Vec2::new(unit.x, unit.y), rotation: Some(unit.rotation) }));
        }
        // The invocation reads the current shoot field after the charge callbacks.
        let shoot = self.read(|weapon| weapon.shoot.clone());
        let counter = mount.borrow().barrel_counter;
        let mut random = world.rng.share();
        let result = shoot.try_shoot(counter, &mut random, &mut |shot, _random| {
            let total = mount.borrow().total_shots;
            mount.borrow_mut().total_shots = total.wrapping_add(1);
            let barrel = mount.borrow().barrel_counter;
            if shot.delay > 0.0 {
                world.timers.schedule(shot.delay, crate::entities::simulation_timers::SimulationTask::Weapon(WeaponShotTask {
                    unit: unit.unit_ref(), weapon: self.clone(), mount: mount.clone(), barrel, shot,
                }));
                Ok(())
            } else {
                let result = self.fire_bullet(unit, mount, world, combat, frame, &shot, units);
                result
            }
        }, Some(&mut || {
            let counter = mount.borrow().barrel_counter;
            mount.borrow_mut().barrel_counter = counter.wrapping_add(1);
        }));
        result
    }

    pub(crate) fn fire_bullet(
        &self, unit: &mut Unit, mount: &WeaponMountRef,
        world: &mut World, combat: &mut CombatWorld, frame: &mut UnitFrameContext<'_, '_>,
        shot: &Shot, units: &mut UnitCombatAccess<'_>,
    ) -> std::io::Result<()> {
        if !unit.added { return Ok(()); }
        mount.borrow_mut().charging = false;
        let x_spread = world.rng.range(self.read(|weapon| weapon.x_rand));
        let y_spread = world.rng.range(self.read(|weapon| weapon.y_rand));
        let (mount_x, mount_y, bullet_x, bullet_y, shoot_angle) = {
            let weapon = self.borrow(); let mount = mount.borrow();
            let weapon_rotation = unit.rotation - 90.0 + if weapon.rotate { mount.rotation } else { weapon.base_rotation };
            let mount_x = unit.x + Angles::trnsx_xy(unit.rotation - 90.0, weapon.x, weapon.y);
            let mount_y = unit.y + Angles::trnsy_xy(unit.rotation - 90.0, weapon.x, weapon.y);
            let bullet_x = mount_x + Angles::trnsx_xy(weapon_rotation, weapon.shoot_x + shot.x + x_spread, weapon.shoot_y + shot.y + y_spread);
            let bullet_y = mount_y + Angles::trnsy_xy(weapon_rotation, weapon.shoot_x + shot.x + x_spread, weapon.shoot_y + shot.y + y_spread);
            let shoot_angle = weapon.bullet_rotation(unit.x, unit.y, unit.rotation, &mount, bullet_x, bullet_y) + shot.rotation;
            (mount_x, mount_y, bullet_x, bullet_y, shoot_angle)
        };
        let life_rnd = self.read(|weapon| weapon.life_rnd);
        let base_life = (1.0 - life_rnd) + world.rng.random_max(self.read(|weapon| weapon.life_rnd)) + self.read(|weapon| weapon.extra_life);
        let life_scale = {
            let bullet = &combat.bullet_types[self.read(|weapon| weapon.bullet) as usize];
            if bullet.scale_life { let mount = mount.borrow(); base_life * (Mathf::dst(bullet_x, bullet_y, mount.aim_x, mount.aim_y) / bullet.range).clamp(0.0, 1.0) } else { base_life }
        };
        let inaccuracy = self.read(|weapon| weapon.inaccuracy) + combat.bullet_types[self.read(|weapon| weapon.bullet) as usize].inaccuracy;
        let angle = shoot_angle + world.rng.range(inaccuracy);
        let mut spawn = BulletSpawn::new(self.read(|weapon| weapon.bullet), unit.team, bullet_x, bullet_y, angle);
        spawn.owner = Some(unit.id);
        spawn.owner_unit = Some(unit.unit_ref());
        spawn.shooter_unit = unit.projectile_shooter();
        spawn.shooter = spawn.shooter_unit.as_ref().map(|reference| reference.current_id());
        spawn.owner_velocity = Some(unit.vel);
        spawn.damage_multiplier = unit.damage_multiplier * frame.state.rules.borrow().unit_damage(unit.team);
        let velocity_rnd = self.read(|weapon| weapon.velocity_rnd);
        spawn.velocity_scale = (1.0 - velocity_rnd) + world.rng.random_max(self.read(|weapon| weapon.velocity_rnd)) + self.read(|weapon| weapon.extra_velocity);
        spawn.lifetime_scale = life_scale;
        spawn.mover = shot.mover.clone();
        { let mount = mount.borrow(); spawn.aim = Vec2::new(mount.aim_x, mount.aim_y); }
        if !(spawn.aim.x == -1.0 && spawn.aim.y == -1.0) {
            let target = mount.borrow().target.clone();
            if let Some(WeaponTargetRef::Building(reference)) = target {
                spawn.aim_tile = Some(world.resolve_building_ref_with_detached(
                    units, &reference, &[], &[unit], &[],
                ).tile);
            }
        }
        let bullet = combat.create_ref_with_owner(world, spawn, units, unit, frame)?;
        mount.borrow_mut().bullet = bullet;
        if self.read(|weapon| weapon.continuous) {
            let bullet = mount.borrow().bullet.clone().unwrap();
            let (x, y, rotation, length) = {
                let weapon = self.borrow(); let mount = mount.borrow();
                let weapon_rotation = unit.rotation - 90.0 + if weapon.rotate { mount.rotation } else { weapon.base_rotation };
                let mount_x = unit.x + Angles::trnsx_xy(unit.rotation - 90.0, weapon.x, weapon.y);
                let mount_y = unit.y + Angles::trnsy_xy(unit.rotation - 90.0, weapon.x, weapon.y);
                let x = mount_x + Angles::trnsx_xy(weapon_rotation, weapon.shoot_x, weapon.shoot_y);
                let y = mount_y + Angles::trnsy_xy(weapon_rotation, weapon.shoot_x, weapon.shoot_y);
                (x, y, weapon.bullet_rotation(unit.x, unit.y, unit.rotation, &mount, x, y), weapon.shoot_y + mount.last_length)
            };
            let active = combat.captured_bullet_mut(&bullet);
            active.aim_x = x + Angles::trnsx(rotation, length);
            active.aim_y = y + Angles::trnsy(rotation, length);
        }
        if self.read(|weapon| matches!(&weapon.behavior, WeaponBehavior::PointDefenseBullet(_))) {
            let target = mount.borrow().target.clone();
            if let Some(WeaponTargetRef::Bullet(target)) = target {
                let bullet = mount.borrow().bullet.clone().unwrap();
                combat.captured_bullet_mut(&bullet).data_bullet = Some(target);
            }
        }
        let sound = self.read(|weapon| if weapon.continuous { weapon.initial_shoot_sound.clone() } else { weapon.shoot_sound.clone() });
        let pitch = world.rng.random(self.read(|weapon| weapon.sound_pitch_min), self.read(|weapon| weapon.sound_pitch_max));
        let volume = self.read(|weapon| weapon.shoot_sound_volume);
        frame.services.sound_at(&mut world.rng, &sound, bullet_x, bullet_y, pitch, volume);
        if mount.borrow().allow_shoot_effects {
            let eject = self.read(|weapon| weapon.eject_effect.clone());
            let direction = if self.read(|weapon| weapon.x) < 0.0 { -1.0 } else { 1.0 };
            frame.emit_plain_effect(&world.timers, &eject, mount_x, mount_y, angle * direction, Color::WHITE);
            let (effect, color) = { let bullet = &combat.bullet_types[self.read(|weapon| weapon.bullet) as usize]; (bullet.shoot_effect.clone(), bullet.hit_color) };
            frame.emit_effect_data_with_parent(&world.timers, &effect, bullet_x, bullet_y, angle, color,
                Some(std::rc::Rc::new(unit.unit_ref())), Some(unit.id),
                |_| Some(crate::entities::comp::ParentTransform { position: Vec2::new(unit.x, unit.y), rotation: Some(unit.rotation) }));
            let (effect, color) = { let bullet = &combat.bullet_types[self.read(|weapon| weapon.bullet) as usize]; (bullet.smoke_effect.clone(), bullet.hit_color) };
            frame.emit_effect_data_with_parent(&world.timers, &effect, bullet_x, bullet_y, angle, color,
                Some(std::rc::Rc::new(unit.unit_ref())), Some(unit.id),
                |_| Some(crate::entities::comp::ParentTransform { position: Vec2::new(unit.x, unit.y), rotation: Some(unit.rotation) }));
        }
        let recoil = combat.bullet_types[self.read(|weapon| weapon.bullet) as usize].recoil;
        unit.vel.add(Vec2::new(Angles::trnsx(shoot_angle + 180.0, recoil), Angles::trnsy(shoot_angle + 180.0, recoil)));
        let shake = self.read(|weapon| weapon.shake);
        mount.borrow_mut().events.push(WeaponEvent::Shake { intensity: shake, duration: shake, x: bullet_x, y: bullet_y });
        mount.borrow_mut().recoil = 1.0;
        let recoils = self.read(|weapon| weapon.recoils);
        if recoils > 0 {
            let mut mount = mount.borrow_mut(); let index = (mount.barrel_counter % recoils) as usize;
            mount.recoils.as_mut().unwrap()[index] = 1.0;
        }
        mount.borrow_mut().heat = 1.0;
        Ok(())
    }
}
