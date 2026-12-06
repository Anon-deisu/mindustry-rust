// Source: core/src/mindustry/content/UnitTypes.java
use super::*;
use crate::{
    entities::bullet::{ContinuousLaserBulletType, RailBulletType},
    graphics::layer::Layer,
};

pub(super) fn vela(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
    let mut unit = UnitType::new(UnitTypes::VELA, "vela");
    unit.constructor = UnitEntityKind::Mech;
    unit.hit_size = 24.0;
    unit.rotate_speed = 1.8;
    unit.mech_front_sway = 1.0;
    unit.build_speed = 3.0;
    unit.mech_step_particles = true;
    unit.step_shake = 0.15;
    unit.drown_time_multiplier = 1.3;
    unit.speed = 0.44;
    unit.boost_multiplier = 2.4;
    unit.engine_offset = 12.0;
    unit.engine_size = 6.0;
    unit.low_altitude = true;
    unit.descent_speed = 0.02;
    unit.rise_speed = 0.02;
    unit.health = 8200.0;
    unit.armor = 16.0;
    unit.can_boost = true;
    unit.mech_land_shake = 4.0;
    unit.single_target = true;
    unit.step_sound = "mechStep".into();
    unit.step_sound_pitch = 0.9;
    unit.step_sound_volume = 0.25;
    unit.immunities
        .insert(registry.id(ContentType::Status, "burning").unwrap());
    let mut weapon = Weapon::new("vela-weapon");
    weapon.mirror = false;
    weapon.top = false;
    weapon.shake = 4.0;
    weapon.shoot_y = 14.0;
    weapon.y = 0.0;
    weapon.x = 0.0;
    weapon.parentize_effects = true;
    weapon.reload = 155.0;
    weapon.recoil = 0.0;
    weapon.charge_sound = "chargeVela".into();
    weapon.shoot_sound = "beamPlasma".into();
    weapon.initial_shoot_sound = "shootBeamPlasma".into();
    weapon.continuous = true;
    weapon.cooldown_time = 200.0;
    weapon.shoot = Pattern::Single(ShootPattern {
        first_shot_delay: 39.0,
        ..ShootPattern::default()
    }).into();
    let mut bullet = ContinuousLaserBulletType::default();
    bullet.damage = 35.0;
    bullet.length = 180.0;
    bullet.hit_effect = "hitMeltHeal".into();
    bullet.draw_size = 420.0;
    bullet.lifetime = 160.0;
    bullet.shake = 1.0;
    bullet.despawn_effect = "smokeCloud".into();
    bullet.smoke_effect = "none".into();
    bullet.charge_effect = "greenLaserChargeSmall".into();
    bullet.incend_chance = 0.1;
    bullet.incend_spread = 5.0;
    bullet.incend_amount = 1;
    bullet.heal_percent = 1.0;
    bullet.collides_team = true;
    let mut heal_bright = Pal::HEAL;
    heal_bright.mul(1.2);
    bullet.colors = vec![
        Color {
            a: 0.2,
            ..Pal::HEAL
        },
        Color {
            a: 0.5,
            ..Pal::HEAL
        },
        heal_bright,
        Color::WHITE,
    ];
    weapon.shoot_status_duration = bullet.lifetime + weapon.shoot.base().first_shot_delay;
    weapon.shoot_status = registry.id(ContentType::Status, "slow").unwrap();
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    let repair = RepairBeamWeapon {
        beam_width: 0.8,
        repair_speed: 1.4,
        ..RepairBeamWeapon::default()
    };
    let mut weapon = Weapon::repair_beam("repair-beam-weapon-center-large", repair);
    weapon.x = 44.0 / 4.0;
    weapon.y = -30.0 / 4.0;
    weapon.shoot_y = 6.0;
    let mut bullet = BulletType::default();
    bullet.max_range = 120.0;
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    unit
}
pub(super) fn corvus(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
    let mut unit = UnitType::new(UnitTypes::CORVUS, "corvus");
    unit.constructor = UnitEntityKind::Legs;
    unit.hit_size = 29.0;
    unit.health = 18000.0;
    unit.armor = 14.0;
    unit.step_shake = 1.5;
    unit.rotate_speed = 1.5;
    unit.drown_time_multiplier = 1.6;
    unit.step_sound = "walkerStep".into();
    unit.step_sound_volume = 1.1;
    unit.step_sound_pitch = 0.9;
    unit.leg_count = 4;
    unit.leg_length = 14.0;
    unit.leg_base_offset = 11.0;
    unit.leg_move_space = 1.5;
    unit.leg_forward_scl = 0.58;
    unit.hovering = true;
    unit.shadow_elevation = 0.2;
    unit.ground_layer = Layer::LEG_UNIT;
    unit.speed = 0.3;
    unit.draw_shields = false;
    let mut weapon = Weapon::new("corvus-weapon");
    weapon.shoot_sound = "shootCorvus".into();
    weapon.charge_sound = "chargeCorvus".into();
    weapon.sound_pitch_min = 1.0;
    weapon.top = false;
    weapon.mirror = false;
    weapon.shake = 14.0;
    weapon.shoot_y = 5.0;
    weapon.y = 0.0;
    weapon.x = 0.0;
    weapon.reload = 350.0;
    weapon.recoil = 0.0;
    weapon.cooldown_time = 350.0;
    weapon.shoot_status_duration = 60.0 * 2.0;
    weapon.shoot_status = registry.id(ContentType::Status, "unmoving").unwrap();
    weapon.parentize_effects = true;
    weapon.shoot = Pattern::Single(ShootPattern {
        first_shot_delay: 80.0,
        ..ShootPattern::default()
    }).into();
    let mut bullet = LaserBulletType::default();
    bullet.length = 460.0;
    bullet.damage = 560.0;
    bullet.width = 75.0;
    bullet.lifetime = 65.0;
    bullet.lightning_spacing = 35.0;
    bullet.lightning_length = 5;
    bullet.lightning_delay = 1.1;
    bullet.lightning_length_rand = 15;
    bullet.lightning_damage = 50.0;
    bullet.lightning_angle_rand = 40.0;
    bullet.large_hit = true;
    bullet.lightning_color = Pal::HEAL;
    bullet.light_color = Pal::HEAL;
    bullet.charge_effect = "greenLaserCharge".into();
    bullet.heal_percent = 25.0;
    bullet.collides_team = true;
    bullet.side_angle = 15.0;
    bullet.side_width = 0.0;
    bullet.side_length = 0.0;
    bullet.colors = vec![
        Color {
            a: 0.4,
            ..Pal::HEAL
        },
        Pal::HEAL,
        Color::WHITE,
    ];
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    unit
}
pub(super) fn omura(combat: &mut CombatWorld) -> UnitType {
    let mut unit = UnitType::new(UnitTypes::OMURA, "omura");
    unit.constructor = UnitEntityKind::WaterMove;
    unit.health = 22000.0;
    unit.speed = 0.62;
    unit.drag = 0.18;
    unit.hit_size = 58.0;
    unit.armor = 16.0;
    unit.accel = 0.19;
    unit.rotate_speed = 0.9;
    unit.face_target = false;
    unit.move_sound_volume = 1.1;
    unit.move_sound = "shipMoveBig".into();
    unit.move_sound_pitch_max = 0.9;
    unit.move_sound_pitch_min = 0.9;
    unit.trail_length = 70;
    unit.wave_trail_x = 23.0;
    unit.wave_trail_y = -32.0;
    unit.trail_scl = 3.5;
    let mut weapon = Weapon::new("omura-cannon");
    weapon.reload = 110.0;
    weapon.cooldown_time = 90.0;
    weapon.mirror = false;
    weapon.x = 0.0;
    weapon.y = -3.5;
    weapon.rotate_speed = 1.4;
    weapon.rotate = true;
    weapon.shoot_y = 23.0;
    weapon.shake = 6.0;
    weapon.recoil = 10.5;
    weapon.shadow = 50.0;
    weapon.shoot_sound = "shootOmura".into();
    weapon.eject_effect = "none".into();
    let mut bullet = RailBulletType::default();
    bullet.shoot_effect = "railShoot".into();
    bullet.length = 500.0;
    bullet.point_effect_space = 60.0;
    bullet.pierce_effect = "railHit".into();
    bullet.point_effect = "railTrail".into();
    bullet.hit_effect = "massiveExplosion".into();
    bullet.smoke_effect = "shootBig2".into();
    bullet.damage = 1250.0;
    bullet.pierce_damage_factor = 0.5;
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    unit
}

// Source: core/src/mindustry/content/UnitTypes.java (Dummy constructor and drawBody override).
pub(super) fn dummy() -> UnitType {
    let mut unit = UnitType::new(UnitTypes::DUMMY, "dummy");
    unit.constructor = UnitEntityKind::TargetDummy;
    unit.controller = ControllerSelection::Always(ControllerFactory::None);
    unit.env_enabled = env::ANY;
    unit.env_disabled = 0;
    unit.is_enemy = false;
    unit.allowed_in_payloads = false;
    unit.logic_controllable = false;
    unit.player_controllable = false;
    unit.hidden = true;
    unit.hoverable = false;
    unit.can_boost = true;
    unit.use_unit_cap = false;
    unit.killable = false;
    unit.physics = false;
    unit.internal = true;
    unit.internal_generate_sprites = true;
    unit.flying_layer = Layer::FLYING_UNIT - 1.0;
    unit.drag = 0.33;
    unit.hit_size = 12.0;
    unit.hide_details = false;
    unit.engine_offset = 7.0;
    unit.engine_size = 2.0;
    for (i, (x, y)) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)]
        .into_iter()
        .enumerate()
    {
        unit.engines.push(UnitEngine::new(
            x * unit.engine_offset,
            y * unit.engine_offset,
            unit.engine_size,
            i as f32 * 90.0,
        ));
    }
    unit.body_draw = crate::type_::UnitBodyDraw::SpinSprite;
    unit
}
