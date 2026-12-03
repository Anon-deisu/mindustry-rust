// Source: core/src/mindustry/content/UnitTypes.java
use super::effects::{Explosion, register_explosion};
use super::*;
use crate::{
    arc::math::{Angles, Mathf},
    entities::{
        abilities::{EnergyFieldAbility, SuppressionFieldAbility},
        bullet::{BulletDefinition, ContinuousLaserBulletType, EmpBulletType},
        effect::{Effect, EffectContainer, EffectSystem},
    },
    graphics::{
        DrawList, Drawf,
        light_renderer::{LightRenderer, Lighting},
    },
    type_::weapons::PointDefenseWeapon,
};
pub(super) fn cyerce(combat: &mut CombatWorld) -> UnitType {
    let mut unit = UnitType::new(UnitTypes::CYERCE, "cyerce");
    unit.constructor = UnitEntityKind::WaterMove;
    unit.health = 870.0;
    unit.speed = 0.86;
    unit.accel = 0.22;
    unit.rotate_speed = 2.6;
    unit.drag = 0.16;
    unit.hit_size = 20.0;
    unit.armor = 6.0;
    unit.face_target = false;
    unit.move_sound_volume = 0.7;
    unit.move_sound_pitch_max = 0.77;
    unit.move_sound_pitch_min = 0.77;
    unit.move_sound = "shipMove".into();
    unit.trail_length = 23;
    unit.wave_trail_x = 9.0;
    unit.wave_trail_y = -9.0;
    unit.trail_scl = 2.0;
    unit.build_speed = 2.0;
    unit.rotate_to_building = false;
    let repair = RepairBeamWeapon {
        beam_width: 0.8,
        repair_speed: 0.7,
        ..RepairBeamWeapon::default()
    };
    let mut weapon = Weapon::repair_beam("repair-beam-weapon-center", repair);
    weapon.x = 11.0;
    weapon.y = -10.0;
    weapon.shoot_y = 6.0;
    let mut bullet = BulletType::default();
    bullet.max_range = 130.0;
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    let mut weapon = Weapon::new("plasma-missile-mount");
    weapon.reload = 60.0;
    weapon.x = 9.0;
    weapon.y = 3.0;
    weapon.shadow = 5.0;
    weapon.rotate_speed = 4.0;
    weapon.rotate = true;
    weapon.inaccuracy = 1.0;
    weapon.velocity_rnd = 0.1;
    weapon.shoot_sound = "shootMissilePlasma".into();
    weapon.eject_effect = "none".into();
    let mut bullet = FlakBulletType::new(2.5, 25.0);
    bullet.sprite = "missile-large".into();
    bullet.collides_air = true;
    bullet.collides_ground = true;
    bullet.explode_range = 40.0;
    bullet.height = 12.0;
    bullet.width = 12.0;
    bullet.shrink_y = 0.0;
    bullet.drag = -0.003;
    bullet.homing_range = 60.0;
    bullet.keep_velocity = false;
    bullet.light_radius = 60.0;
    bullet.light_opacity = 0.7;
    bullet.light_color = Pal::HEAL;
    bullet.despawn_sound = "explosion".into();
    bullet.splash_damage_radius = 30.0;
    bullet.splash_damage = 25.0;
    bullet.lifetime = 80.0;
    bullet.back_color = Pal::HEAL;
    bullet.front_color = Color::WHITE;
    bullet.hit_effect = "unit-cyerce-hit".into();
    bullet.weave_scale = 8.0;
    bullet.weave_mag = 1.0;
    bullet.trail_color = Pal::HEAL;
    bullet.trail_width = 4.5;
    bullet.trail_length = 29;
    bullet.frag_bullets = 7;
    bullet.frag_velocity_min = 0.3;
    let mut fragment = MissileBulletType::new(3.9, 11.0);
    fragment.homing_power = 0.2;
    fragment.weave_mag = 4.0;
    fragment.weave_scale = 4.0;
    fragment.lifetime = 60.0;
    fragment.keep_velocity = false;
    fragment.shoot_effect = "shootHeal".into();
    fragment.smoke_effect = "hitLaser".into();
    fragment.splash_damage = 13.0;
    fragment.splash_damage_radius = 20.0;
    fragment.front_color = Color::WHITE;
    fragment.hit_sound = "none".into();
    fragment.light_color = Pal::HEAL;
    fragment.light_radius = 40.0;
    fragment.light_opacity = 0.7;
    fragment.trail_color = Pal::HEAL;
    fragment.trail_width = 2.5;
    fragment.trail_length = 20;
    fragment.trail_chance = -1.0;
    fragment.heal_percent = 2.8;
    fragment.collides_team = true;
    fragment.back_color = Pal::HEAL;
    fragment.despawn_effect = "none".into();
    fragment.hit_effect = "unit-cyerce-frag-hit".into();
    let id = combat.bullet_types.len() as ContentId;
    bullet.frag_bullet = Some(id + 1);
    weapon.bullet = combat.allocate_definitions(vec![
        BulletDefinition::Flak(bullet),
        BulletDefinition::Missile(fragment),
    ])[0];
    unit.weapons.push(weapon);
    unit
}
pub(super) fn aegires(combat: &mut CombatWorld) -> UnitType {
    let mut unit = UnitType::new(UnitTypes::AEGIRES, "aegires");
    unit.constructor = UnitEntityKind::WaterMove;
    unit.health = 12000.0;
    unit.armor = 12.0;
    unit.speed = 0.7;
    unit.drag = 0.17;
    unit.hit_size = 44.0;
    unit.accel = 0.2;
    unit.rotate_speed = 1.4;
    unit.face_target = false;
    unit.move_sound_volume = 1.0;
    unit.move_sound = "shipMoveBig".into();
    unit.move_sound_pitch_max = 0.95;
    unit.move_sound_pitch_min = 0.95;
    unit.clip_size = 250.0;
    unit.trail_length = 50;
    unit.wave_trail_x = 18.0;
    unit.wave_trail_y = -17.0;
    unit.trail_scl = 3.2;
    unit.build_speed = 3.0;
    unit.rotate_to_building = false;
    unit.max_range = 180.0;
    unit.range = 180.0;
    let mut ability = EnergyFieldAbility::new(40.0, 65.0, 180.0);
    ability.status_duration = 60.0 * 6.0;
    ability.max_targets = 25;
    ability.heal_percent = 1.5;
    ability.same_type_heal_mult = 0.5;
    unit.abilities.push(Ability::EnergyField(ability));
    for mount_y in [-18.0, 14.0] {
        let mut weapon =
            Weapon::point_defense("point-defense-mount", PointDefenseWeapon::default());
        weapon.x = 12.5;
        weapon.reload = 4.0;
        weapon.target_interval = 8.0;
        weapon.target_switch_interval = 8.0;
        weapon.y = mount_y;
        let mut bullet = BulletType::default();
        bullet.shoot_effect = "sparkShoot".into();
        bullet.hit_effect = "pointHit".into();
        bullet.max_range = 180.0;
        bullet.damage = 30.0;
        weapon.bullet = combat.allocate_definition(bullet.into());
        unit.weapons.push(weapon);
    }
    unit
}
pub(super) fn load_effects(effects: &mut EffectSystem) {
    register_explosion(effects, "unit-cyerce-hit", 28.0, cyerce_hit);
    register_explosion(effects, "unit-cyerce-frag-hit", 20.0, cyerce_frag_hit);
    effects.register(Effect::new("unit-navanax-trail", 16.0, 50.0, navanax_trail));
    effects.register(Effect::new("unit-navanax-hit", 50.0, 100.0, navanax_hit));
}
fn cyerce_hit(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    Explosion {
        wave_stroke: 6.0,
        wave_life: 10.0,
        wave_rad_base: 7.0,
        wave_color: Pal::HEAL,
        wave_rad: 30.0,
        smokes: 6,
        smoke_color: Color::WHITE,
        spark_color: Pal::HEAL,
        sparks: 6,
        spark_rad: 35.0,
        spark_stroke: 1.5,
        spark_len: 4.0,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}
fn cyerce_frag_hit(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    Explosion {
        wave_stroke: 2.0,
        wave_color: Pal::HEAL,
        wave_rad: 12.0,
        smoke_size: 0.0,
        smoke_size_base: 0.0,
        spark_color: Pal::HEAL,
        sparks: 9,
        spark_rad: 35.0,
        spark_len: 4.0,
        spark_stroke: 1.5,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}
pub(super) fn navanax(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
    let mut unit = UnitType::new(UnitTypes::NAVANAX, "navanax");
    unit.constructor = UnitEntityKind::WaterMove;
    unit.health = 20000.0;
    unit.speed = 0.65;
    unit.drag = 0.17;
    unit.hit_size = 58.0;
    unit.armor = 20.0;
    unit.accel = 0.2;
    unit.rotate_speed = 1.1;
    unit.face_target = false;
    unit.move_sound_volume = 1.1;
    unit.move_sound = "shipMoveBig".into();
    unit.move_sound_pitch_max = 0.9;
    unit.move_sound_pitch_min = 0.9;
    unit.trail_length = 70;
    unit.wave_trail_x = 23.0;
    unit.wave_trail_y = -32.0;
    unit.trail_scl = 3.5;
    unit.build_speed = 3.5;
    unit.rotate_to_building = false;
    let mut weapon = Weapon::new("emp-cannon-mount");
    weapon.rotate = true;
    weapon.x = 70.0 / 4.0;
    weapon.y = -26.0 / 4.0;
    weapon.reload = 65.0;
    weapon.shake = 3.0;
    weapon.rotate_speed = 2.0;
    weapon.shadow = 30.0;
    weapon.shoot_y = 7.0;
    weapon.recoil = 4.0;
    weapon.shoot_sound = "shootNavanax".into();
    weapon.cooldown_time = weapon.reload - 10.0;
    let mut bullet = EmpBulletType::default();
    bullet.scale_life = true;
    bullet.light_opacity = 0.7;
    bullet.unit_damage_scl = 0.8;
    bullet.heal_percent = 20.0;
    bullet.time_increase = 3.0;
    bullet.time_duration = 60.0 * 20.0;
    bullet.power_damage_scl = 3.0;
    bullet.damage = 110.0;
    bullet.light_color = Pal::HEAL;
    bullet.hit_color = Pal::HEAL;
    bullet.light_radius = 70.0;
    bullet.shoot_effect = "hitEmpSpark".into();
    bullet.smoke_effect = "shootBigSmoke2".into();
    bullet.lifetime = 60.0;
    bullet.sprite = "circle-bullet".into();
    bullet.back_color = Pal::HEAL;
    bullet.front_color = Color::WHITE;
    bullet.height = 12.0;
    bullet.width = 12.0;
    bullet.shrink_y = 0.0;
    bullet.speed = 5.0;
    bullet.trail_length = 20;
    bullet.trail_width = 6.0;
    bullet.trail_color = Pal::HEAL;
    bullet.trail_interval = 3.0;
    bullet.splash_damage = 110.0;
    bullet.splash_damage_radius = 100.0;
    bullet.hit_shake = 4.0;
    bullet.trail_rotation = true;
    bullet.status = registry.id(ContentType::Status, "electrified").unwrap();
    bullet.hit_sound = "explosionNavanax".into();
    unit.clip_size = 250.0;
    bullet.trail_effect = "unit-navanax-trail".into();
    bullet.hit_effect = "unit-navanax-hit".into();
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    for mount_y in [-117.0 / 4.0, 50.0 / 4.0] {
        for sign in [-1.0, 1.0] {
            let mut weapon = Weapon::new("plasma-laser-mount");
            weapon.shadow = 20.0;
            weapon.controllable = false;
            weapon.auto_target = true;
            weapon.mirror = false;
            weapon.shake = 3.0;
            weapon.shoot_y = 7.0;
            weapon.rotate = true;
            weapon.target_interval = 20.0;
            weapon.target_switch_interval = 35.0;
            weapon.rotate_speed = 3.5;
            weapon.reload = 170.0;
            weapon.recoil = 1.0;
            weapon.shoot_sound = "beamPlasmaSmall".into();
            weapon.initial_shoot_sound = "shootBeamPlasmaSmall".into();
            weapon.continuous = true;
            weapon.cooldown_time = weapon.reload;
            weapon.x = 84.0 / 4.0 * sign;
            weapon.y = mount_y;
            unit.immunities
                .insert(registry.id(ContentType::Status, "burning").unwrap());
            let mut bullet = ContinuousLaserBulletType::default();
            bullet.max_range = 90.0;
            bullet.damage = 27.0;
            bullet.length = 95.0;
            bullet.hit_effect = "hitMeltHeal".into();
            bullet.draw_size = 200.0;
            bullet.lifetime = 155.0;
            bullet.shake = 1.0;
            bullet.shoot_effect = "shootHeal".into();
            bullet.smoke_effect = "none".into();
            bullet.width = 4.0;
            bullet.large_hit = false;
            bullet.incend_chance = 0.03;
            bullet.incend_spread = 5.0;
            bullet.incend_amount = 1;
            bullet.heal_percent = 0.4;
            bullet.collides_team = true;
            let mut bright = Pal::HEAL;
            bright.mul(1.2);
            bullet.colors = vec![
                Color {
                    a: 0.2,
                    ..Pal::HEAL
                },
                Color {
                    a: 0.5,
                    ..Pal::HEAL
                },
                bright,
                Color::WHITE,
            ];
            weapon.bullet = combat.allocate_definition(bullet.into());
            unit.weapons.push(weapon);
        }
    }
    let mut ability = SuppressionFieldAbility::default();
    ability.orb_radius = 5.0;
    ability.particle_size = 3.0;
    ability.y = -10.0;
    ability.particles = 10;
    ability.effect_color = Pal::HEAL;
    ability.particle_color = Pal::HEAL;
    ability.color = Pal::HEAL;
    unit.abilities.push(Ability::SuppressionField(ability));
    unit
}
fn navanax_trail(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    draw.color = Pal::HEAL;
    for sign in [-1.0, 1.0] {
        Drawf::tri(
            draw,
            e.x,
            e.y,
            4.0,
            30.0 * e.fslope(),
            e.rotation + 90.0 * sign,
        );
    }
}
fn navanax_hit(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    use crate::world::draw::{fill_circle, line_circle};
    e.scaled(7.0, |b| {
        draw.color = Pal::HEAL;
        draw.color.a = b.fout();
        fill_circle(draw, e.x, e.y, 100.0);
    });
    draw.color = Pal::HEAL;
    draw.stroke = e.fout() * 3.0;
    line_circle(draw, e.x, e.y, 100.0);
    let offset = Mathf::random_seed_max(e.id as i64, 360.0);
    for i in 0..10 {
        let angle = i as f32 * 360.0 / 10.0 + offset;
        Drawf::tri(
            draw,
            e.x + Angles::trnsx(angle, 100.0),
            e.y + Angles::trnsy(angle, 100.0),
            6.0,
            50.0 * e.fout(),
            angle,
        );
    }
    fill_circle(draw, e.x, e.y, 12.0 * e.fout());
    draw.color = Color::WHITE;
    fill_circle(draw, e.x, e.y, 6.0 * e.fout());
    lights.add(lighting, e.x, e.y, 160.0, Pal::HEAL, e.fout());
}
