// Source: core/src/mindustry/content/UnitTypes.java
use super::UnitTypes;
use crate::{
    arc::{graphics::Color, math::Angles},
    content::ContentRegistry,
    ctype::ContentType,
    entities::{
        CombatWorld,
        abilities::{Ability, StatusFieldAbility},
        bullet::{BasicBulletType, BulletType, LaserBoltBulletType},
        effect::{Effect, EffectContainer, EffectSystem},
    },
    graphics::{
        DrawList, Pal,
        light_renderer::{LightRenderer, Lighting},
    },
    type_::{
        UnitEntityKind, UnitType, Weapon,
        weapons::{PointDefenseWeapon, RepairBeamWeapon},
    },
};

pub(super) fn retusa(combat: &mut CombatWorld) -> UnitType {
    let mut unit = UnitType::new(UnitTypes::RETUSA, "retusa");
    unit.constructor = UnitEntityKind::WaterMove;
    unit.speed = 0.9;
    unit.drag = 0.14;
    unit.hit_size = 11.0;
    unit.health = 270.0;
    unit.accel = 0.4;
    unit.rotate_speed = 5.0;
    unit.trail_length = 20;
    unit.wave_trail_x = 5.0;
    unit.trail_scl = 1.3;
    unit.face_target = false;
    unit.range = 100.0;
    unit.armor = 3.0;
    unit.move_sound_volume = 0.4;
    unit.move_sound = "shipMove".into();
    unit.build_speed = 1.5;
    unit.rotate_to_building = false;
    let repair = RepairBeamWeapon {
        beam_width: 0.8,
        repair_speed: 0.75,
        ..RepairBeamWeapon::default()
    };
    let mut weapon = Weapon::repair_beam("repair-beam-weapon-center", repair);
    weapon.x = 0.0;
    weapon.y = -5.5;
    weapon.shoot_y = 6.0;
    weapon.mirror = false;
    let mut bullet = BulletType::default();
    bullet.max_range = 120.0;
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    let mut weapon = Weapon::new("retusa-weapon");
    weapon.shoot_sound = "shootLaser".into();
    weapon.reload = 22.0;
    weapon.x = 4.5;
    weapon.y = -3.5;
    weapon.rotate_speed = 5.0;
    weapon.mirror = true;
    weapon.rotate = true;
    let mut bullet = LaserBoltBulletType::new(5.2, 12.0);
    bullet.basic.base.lifetime = 30.0;
    bullet.basic.base.heal_percent = 5.5;
    bullet.basic.base.collides_team = true;
    bullet.basic.back_color = Pal::HEAL;
    bullet.basic.front_color = Color::WHITE;
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    let mut weapon = Weapon::new("");
    weapon.mirror = false;
    weapon.rotate = true;
    weapon.reload = 90.0;
    weapon.x = 0.0;
    weapon.y = 0.0;
    weapon.shoot_x = 0.0;
    weapon.shoot_y = 0.0;
    weapon.shoot_sound = "shootRetusa".into();
    weapon.rotate_speed = 180.0;
    weapon.shoot_sound_volume = 0.9;
    weapon.shoot =
        crate::entities::pattern::Pattern::Single(crate::entities::pattern::ShootPattern {
            shots: 3,
            shot_delay: 7.0,
            ..crate::entities::pattern::ShootPattern::default()
        }).into();
    // These assignments in BasicBulletType's Java initializer bind the enclosing Weapon.
    weapon.ignore_rotation = true;
    weapon.eject_effect = "none".into();
    let mut bullet = BasicBulletType::default();
    bullet.sprite = "mine-bullet".into();
    bullet.width = 8.0;
    bullet.height = 8.0;
    bullet.base.layer = crate::graphics::layer::Layer::SCORCH;
    bullet.base.shoot_effect = "none".into();
    bullet.base.smoke_effect = "none".into();
    bullet.base.max_range = 50.0;
    bullet.base.heal_percent = 4.0;
    bullet.back_color = Pal::HEAL;
    bullet.front_color = Color::WHITE;
    bullet.mix_color_to = Color::WHITE;
    bullet.base.hit_sound = "explosionPlasmaSmall".into();
    bullet.base.underwater = true;
    bullet.base.hit_size = 22.0;
    bullet.base.collides_air = false;
    bullet.base.lifetime = 87.0;
    bullet.base.hit_effect = "unit-retusa-hit".into();
    bullet.base.keep_velocity = false;
    bullet.shrink_x = 0.0;
    bullet.shrink_y = 0.0;
    bullet.base.inaccuracy = 2.0;
    bullet.base.weave_mag = 5.0;
    bullet.base.weave_scale = 4.0;
    bullet.base.speed = 0.7;
    bullet.base.drag = -0.017;
    bullet.base.homing_power = 0.05;
    bullet.base.collide_floor = true;
    bullet.base.trail_color = Pal::HEAL;
    bullet.base.trail_width = 3.0;
    bullet.base.trail_length = 8;
    bullet.base.splash_damage = 40.0;
    bullet.base.splash_damage_radius = 32.0;
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    unit
}

pub(super) fn oxynoe(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
    let mut unit = UnitType::new(UnitTypes::OXYNOE, "oxynoe");
    unit.constructor = UnitEntityKind::WaterMove;
    unit.health = 560.0;
    unit.speed = 0.83;
    unit.drag = 0.14;
    unit.hit_size = 14.0;
    unit.armor = 4.0;
    unit.accel = 0.4;
    unit.rotate_speed = 4.0;
    unit.face_target = false;
    unit.move_sound_volume = 0.55;
    unit.move_sound_pitch_min = 0.9;
    unit.move_sound_pitch_max = 0.9;
    unit.move_sound = "shipMove".into();
    unit.trail_length = 22;
    unit.wave_trail_x = 5.5;
    unit.wave_trail_y = -4.0;
    unit.trail_scl = 1.9;
    unit.abilities
        .push(Ability::StatusField(StatusFieldAbility::new(
            registry.id(ContentType::Status, "overclock").unwrap(),
            60.0 * 6.0,
            60.0 * 6.0,
            60.0,
        )));
    unit.build_speed = 2.0;
    unit.rotate_to_building = false;
    let mut weapon = Weapon::new("plasma-mount-weapon");
    weapon.reload = 5.0;
    weapon.x = 4.5;
    weapon.y = 6.5;
    weapon.rotate = true;
    weapon.rotate_speed = 5.0;
    weapon.inaccuracy = 10.0;
    weapon.eject_effect = "casing1".into();
    weapon.shoot_sound = "shootFlamePlasma".into();
    weapon.shoot_sound_volume = 0.9;
    weapon.shoot_cone = 30.0;
    let mut bullet = BulletType::new(3.4, 23.0);
    bullet.heal_percent = 1.5;
    bullet.collides_team = true;
    bullet.ammo_multiplier = 3.0;
    bullet.hit_size = 7.0;
    bullet.lifetime = 18.0;
    bullet.pierce = true;
    bullet.collides_air = false;
    bullet.status_duration = 60.0 * 4.0;
    bullet.hit_effect = "hitFlamePlasma".into();
    weapon.eject_effect = "none".into();
    bullet.despawn_effect = "none".into();
    bullet.status = registry.id(ContentType::Status, "burning").unwrap();
    bullet.keep_velocity = false;
    bullet.hittable = false;
    bullet.shoot_effect = "unit-oxynoe-shoot".into();
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    let mut weapon = Weapon::point_defense("point-defense-mount", PointDefenseWeapon::default());
    weapon.mirror = false;
    weapon.x = 0.0;
    weapon.y = 1.0;
    weapon.reload = 9.0;
    weapon.target_interval = 10.0;
    weapon.target_switch_interval = 15.0;
    let mut bullet = BulletType::default();
    bullet.shoot_effect = "sparkShoot".into();
    bullet.hit_effect = "pointHit".into();
    bullet.max_range = 100.0;
    bullet.damage = 17.0;
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    unit
}

pub(super) fn load_effects(effects: &mut EffectSystem) {
    let blast = effects
        .find("blastExplosion")
        .expect("Fx before UnitTypes")
        .id;
    let cloud = effects.find("greenCloud").expect("Fx before UnitTypes").id;
    effects.register_multi("unit-retusa-hit", vec![blast, cloud]);
    effects.register(Effect::new("unit-oxynoe-shoot", 32.0, 80.0, oxynoe_shoot));
}
fn oxynoe_shoot(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    draw.color = if e.fin() < 0.5 {
        let mut color = Color::WHITE;
        color.lerp(Pal::HEAL, e.fin() * 2.0);
        color
    } else {
        let mut color = Pal::HEAL;
        color.lerp(Color::GRAY, e.fin() * 2.0 - 1.0);
        color
    };
    Angles::rand_len_vectors_angle(
        e.id as i64,
        8,
        e.finpow() * 60.0,
        e.rotation,
        10.0,
        |x, y| {
            let radius = 0.65 + e.fout() * 1.5;
            draw.sprite("circle", e.x + x, e.y + y, radius * 2.0, radius * 2.0, 0.0);
            lights.add(lighting, e.x + x, e.y + y, 16.0 * e.fout(), Pal::HEAL, 0.6);
        },
    );
}
