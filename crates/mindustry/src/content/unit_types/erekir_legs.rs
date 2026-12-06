// Source: core/src/mindustry/content/UnitTypes.java
use super::effects::{Explosion, register_explosion, wave};
use super::*;
use crate::{
    arc::math::{Mathf, interp::Interp},
    entities::{
        abilities::ShieldArcAbility,
        bullet::{BulletDefinition, ExplosionBulletType},
        effect::{Effect, EffectContainer, EffectSystem},
        part::{DrawPart, FlarePart, PartMove, PartProgress, RegionPart},
    },
    graphics::{
        DrawList,
        layer::Layer,
        light_renderer::{LightRenderer, Lighting},
    },
    type_::{unit::MissileUnitType, weapons::PointDefenseWeapon},
};

pub(super) fn load_effects(effects: &mut EffectSystem) {
    let hit = effects.find("hitBulletColor").unwrap().id;
    let shoot = effects.find("shootBigColor").unwrap().id;
    let wave_id = effects.register(Effect::new("unit-cleroi-hit-wave", 9.0, 36.0, cleroi_wave));
    effects.register_multi("unit-cleroi-hit", vec![hit, wave_id]);
    let square = effects.register(Effect::new(
        "unit-cleroi-shoot-square",
        9.0,
        50.0,
        super::merui_shoot_square,
    ));
    effects.register_multi("unit-cleroi-shoot", vec![shoot, square]);
    let square = effects.register(Effect::new(
        "unit-anthicus-shoot-square",
        9.0,
        50.0,
        super::merui_shoot_square,
    ));
    let wave_id = effects.register(Effect::new(
        "unit-anthicus-shoot-wave",
        12.0,
        18.0,
        anthicus_wave,
    ));
    effects.register_multi("unit-anthicus-shoot", vec![shoot, square, wave_id]);
    let spikes = effects.find("dynamicSpikes").unwrap().id;
    let wrapped =
        effects.register_wrap("unit-anthicus-missile-spikes", spikes, Pal::TECH_BLUE, 24.0);
    let wave_id = effects.register(Effect::new(
        "unit-anthicus-missile-wave",
        12.0,
        44.0,
        anthicus_missile_wave,
    ));
    effects.register_multi("unit-anthicus-missile-shoot", vec![wrapped, wave_id]);
    register_explosion(effects, "unit-tecta-hit", 20.0, tecta_hit);
    let trail = effects.find("artilleryTrail").unwrap().id;
    let smoke = effects.find("artilleryTrailSmoke").unwrap().id;
    effects.register_multi("unit-collaris-trail", vec![trail, smoke]);
    register_explosion(effects, "unit-collaris-hit", 50.0, collaris_hit);
    let frag = register_explosion(
        effects,
        "unit-collaris-frag-explosion",
        30.0,
        collaris_frag_hit,
    );
    let blast = effects.find("blastExplosion").unwrap().id;
    effects.register_multi("unit-collaris-frag-hit", vec![frag, blast]);
}
fn cleroi_wave(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    wave(
        e,
        draw,
        lights,
        lighting,
        Pal::TECH_BLUE,
        Pal::TECH_BLUE,
        33.0,
        3.0,
    );
}
fn anthicus_wave(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    wave(
        e,
        draw,
        lights,
        lighting,
        Pal::TECH_BLUE,
        Pal::TECH_BLUE,
        15.0,
        3.0,
    );
}
fn anthicus_missile_wave(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    wave(
        e,
        draw,
        lights,
        lighting,
        Pal::TECH_BLUE,
        Pal::TECH_BLUE,
        40.0,
        4.0,
    );
}
fn tecta_hit(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    Explosion {
        wave_stroke: 2.0,
        wave_color: Pal::TECH_BLUE,
        spark_color: Pal::TECH_BLUE,
        wave_rad: 12.0,
        smoke_size: 0.0,
        smoke_size_base: 0.0,
        sparks: 10,
        spark_rad: 35.0,
        spark_len: 4.0,
        spark_stroke: 1.5,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}
fn collaris_hit(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    Explosion {
        wave_stroke: 5.0,
        wave_color: Pal::TECH_BLUE,
        spark_color: Pal::TECH_BLUE,
        wave_rad: 45.0,
        smoke_size: 0.0,
        smoke_size_base: 0.0,
        sparks: 10,
        spark_rad: 25.0,
        spark_len: 8.0,
        spark_stroke: 3.0,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}
fn collaris_frag_hit(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    Explosion {
        wave_stroke: 2.0,
        wave_color: Pal::TECH_BLUE,
        spark_color: Pal::TECH_BLUE,
        wave_rad: 5.0,
        smoke_size: 0.0,
        smoke_size_base: 0.0,
        sparks: 5,
        spark_rad: 20.0,
        spark_len: 6.0,
        spark_stroke: 2.0,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}
pub(super) fn cleroi(combat: &mut CombatWorld) -> UnitType {
    let mut unit = ErekirUnitType::new(UnitTypes::CLEROI, "cleroi");
    unit.constructor = UnitEntityKind::Legs;
    unit.speed = 0.6;
    unit.drag = 0.1;
    unit.hit_size = 14.0;
    unit.rotate_speed = 3.0;
    unit.health = 1100.0;
    unit.armor = 5.0;
    unit.step_shake = 0.0;
    unit.step_sound = "walkerStepSmall".into();
    unit.leg_count = 4;
    unit.leg_length = 14.0;
    unit.lock_leg_base = true;
    unit.leg_continuous_move = true;
    unit.leg_extension = -3.0;
    unit.leg_base_offset = 5.0;
    unit.leg_max_length = 1.1;
    unit.leg_min_length = 0.2;
    unit.leg_length_scl = 0.95;
    unit.leg_forward_scl = 0.7;
    unit.leg_move_space = 1.0;
    unit.hovering = true;
    unit.shadow_elevation = 0.2;
    unit.ground_layer = Layer::LEG_UNIT - 1.0;
    for i in 0..5 {
        let fi = i as f32;
        let mut part = RegionPart::new("-spine");
        part.y = 21.0 / 4.0 - 45.0 / 4.0 * fi / 4.0;
        part.move_x = 21.0 / 4.0 + Mathf::slope(fi / 4.0) * 1.25;
        part.move_rot = 10.0 - fi * 14.0;
        let fin = fi / 4.0;
        part.progress =
            PartProgress::Reload
                .inv()
                .mul(1.3)
                .add(0.1)
                .sustain(fin * 0.34, 0.14, 0.14);
        part.layer_offset = -0.001;
        part.mirror = true;
        unit.parts.push(part.into());
    }
    let mut weapon = Weapon::new("cleroi-weapon");
    weapon.shoot_sound = "shootCleroi".into();
    weapon.x = 14.0 / 4.0;
    weapon.y = 33.0 / 4.0;
    weapon.reload = 33.0;
    weapon.layer_offset = -0.002;
    weapon.alternate = false;
    weapon.heat_color = Color::RED.into();
    weapon.cooldown_time = 25.0;
    weapon.smooth_reload_speed = 0.15;
    weapon.recoil = 2.0;
    let mut bullet = BasicBulletType::new(3.5, 30.0);
    bullet.hit_color = Pal::TECH_BLUE;
    bullet.trail_color = Pal::TECH_BLUE;
    bullet.back_color = Pal::TECH_BLUE;
    bullet.front_color = Color::WHITE;
    bullet.width = 7.5;
    bullet.height = 10.0;
    bullet.lifetime = 40.0;
    bullet.trail_width = 2.0;
    bullet.trail_length = 4;
    bullet.trail_effect = "missileTrail".into();
    bullet.trail_param = 1.8;
    bullet.trail_interval = 6.0;
    bullet.splash_damage_radius = 30.0;
    bullet.splash_damage = 43.0;
    bullet.despawn_sound = "explosionCleroi".into();
    weapon.shake = 1.0;
    bullet.hit_effect = "unit-cleroi-hit".into();
    bullet.despawn_effect = "unit-cleroi-hit".into();
    bullet.shoot_effect = "unit-cleroi-shoot".into();
    bullet.smoke_effect = "shootSmokeSquare".into();
    bullet.ammo_multiplier = 2.0;
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    let mut weapon = Weapon::point_defense("cleroi-point-defense", PointDefenseWeapon::default());
    weapon.x = 16.0 / 4.0;
    weapon.y = -20.0 / 4.0;
    weapon.reload = 9.0;
    weapon.target_interval = 9.0;
    weapon.target_switch_interval = 12.0;
    weapon.recoil = 0.5;
    let mut bullet = BulletType::default();
    bullet.shoot_effect = "sparkShoot".into();
    bullet.hit_effect = "pointHit".into();
    bullet.max_range = 100.0;
    bullet.damage = 38.0;
    weapon.shoot_sound = "shootLaser".into();
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    unit
}
pub(super) fn tecta(combat: &mut CombatWorld) -> UnitType {
    let mut unit = ErekirUnitType::new(UnitTypes::TECTA, "tecta");
    unit.constructor = UnitEntityKind::Legs;
    unit.drag = 0.1;
    unit.speed = 0.6;
    unit.hit_size = 30.0;
    unit.health = 6500.0;
    unit.armor = 5.0;
    unit.lock_leg_base = true;
    unit.leg_continuous_move = true;
    unit.leg_group_size = 3;
    unit.leg_straightness = 0.4;
    unit.base_leg_straightness = 0.5;
    unit.leg_max_length = 1.3;
    unit.research_cost_multiplier = 0.0;
    unit.step_sound = "walkerStep".into();
    unit.step_sound_volume = 1.0;
    unit.step_sound_pitch = 1.0;
    let mut ability = ShieldArcAbility::default();
    ability.radius = 45.0;
    ability.angle = 82.0;
    ability.regen = 45.0 / 60.0;
    ability.cooldown = 60.0 * 8.0;
    ability.max = 2500.0;
    ability.y = -20.0;
    ability.width = 8.0;
    ability.when_shooting = false;
    ability.chance_deflect = 1.0;
    ability.region = Some("tecta-shield".into());
    unit.abilities.push(Ability::ShieldArc(ability));
    unit.rotate_speed = 2.1;
    unit.leg_count = 6;
    unit.leg_length = 15.0;
    unit.leg_forward_scl = 0.45;
    unit.leg_move_space = 1.4;
    unit.ripple_scale = 2.0;
    unit.step_shake = 0.5;
    unit.leg_extension = -5.0;
    unit.leg_base_offset = 5.0;
    unit.leg_splash_damage = 32.0;
    unit.leg_splash_range = 30.0;
    unit.drown_time_multiplier = 0.5;
    unit.hovering = true;
    unit.shadow_elevation = 0.4;
    unit.ground_layer = Layer::LEG_UNIT;
    let mut weapon = Weapon::new("tecta-weapon");
    weapon.shoot_sound = "shootMalign".into();
    weapon.mirror = true;
    weapon.top = false;
    weapon.x = 62.0 / 4.0;
    weapon.y = 1.0;
    weapon.shoot_y = 47.0 / 4.0;
    weapon.recoil = 3.0;
    weapon.reload = 40.0;
    weapon.shake = 3.0;
    weapon.cooldown_time = 40.0;
    weapon.inaccuracy = 3.0;
    weapon.velocity_rnd = 0.33;
    weapon.heat_color = Color::RED.into();
    weapon.shoot = Pattern::Single(ShootPattern {
        shots: 3,
        ..ShootPattern::default()
    }).into();
    let mut bullet = MissileBulletType::new(4.2, 51.0);
    bullet.homing_power = 0.2;
    bullet.weave_mag = 4.0;
    bullet.weave_scale = 4.0;
    bullet.lifetime = 55.0;
    bullet.shoot_effect = "shootBig2".into();
    bullet.smoke_effect = "shootSmokeTitan".into();
    bullet.splash_damage = 60.0;
    bullet.splash_damage_radius = 30.0;
    bullet.front_color = Color::WHITE;
    bullet.hit_sound = "none".into();
    bullet.height = 10.0;
    bullet.width = 10.0;
    bullet.back_color = Pal::TECH_BLUE;
    bullet.trail_color = Pal::TECH_BLUE;
    bullet.light_color = Pal::TECH_BLUE;
    bullet.light_radius = 40.0;
    bullet.light_opacity = 0.7;
    bullet.trail_width = 2.8;
    bullet.trail_length = 20;
    bullet.trail_chance = -1.0;
    bullet.despawn_sound = "explosionDull".into();
    bullet.despawn_effect = "none".into();
    bullet.hit_effect = "unit-tecta-hit".into();
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    unit
}
pub(super) fn collaris(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
    let mut unit = ErekirUnitType::new(UnitTypes::COLLARIS, "collaris");
    unit.constructor = UnitEntityKind::Legs;
    unit.drag = 0.1;
    unit.speed = 1.1;
    unit.hit_size = 44.0;
    unit.health = 18000.0;
    unit.armor = 9.0;
    unit.rotate_speed = 1.6;
    unit.lock_leg_base = true;
    unit.leg_continuous_move = true;
    unit.leg_straightness = 0.6;
    unit.base_leg_straightness = 0.5;
    unit.step_sound = "walkerStep".into();
    unit.step_sound_volume = 1.1;
    unit.step_sound_pitch = 0.9;
    unit.leg_count = 8;
    unit.leg_length = 30.0;
    unit.leg_forward_scl = 2.1;
    unit.leg_move_space = 1.05;
    unit.ripple_scale = 1.2;
    unit.step_shake = 0.5;
    unit.leg_group_size = 2;
    unit.leg_extension = -6.0;
    unit.leg_base_offset = 19.0;
    unit.leg_straight_length = 0.9;
    unit.leg_max_length = 1.2;
    unit.leg_splash_damage = 32.0;
    unit.leg_splash_range = 32.0;
    unit.drown_time_multiplier = 0.5;
    unit.hovering = true;
    unit.shadow_elevation = 0.4;
    unit.ground_layer = Layer::LEG_UNIT;
    unit.target_air = false;
    unit.always_shoot_when_moving = true;
    let mut weapon = Weapon::new("collaris-weapon");
    weapon.shoot_sound = "shootCollaris".into();
    weapon.mirror = true;
    weapon.rotation_limit = 30.0;
    weapon.rotate_speed = 0.4;
    weapon.rotate = true;
    weapon.x = 48.0 / 4.0;
    weapon.y = -28.0 / 4.0;
    weapon.shoot_y = 64.0 / 4.0;
    weapon.recoil = 4.0;
    weapon.reload = 130.0;
    weapon.shake = 7.0;
    weapon.layer_offset = 0.02;
    weapon.shadow = 10.0;
    weapon.shoot_status = registry.id(ContentType::Status, "slow").unwrap();
    weapon.heat_color = Color::RED.into();
    weapon.cooldown_time = weapon.reload * 1.2;
    weapon.shoot_status_duration = weapon.reload + 170.0;
    weapon.shoot = Pattern::Single(ShootPattern {
        shots: 1,
        ..ShootPattern::default()
    }).into();
    for i in 0..5 {
        let fi = i as f32;
        let mut part = RegionPart::new("-blade");
        part.layer_offset = -0.001;
        part.heat_color = Pal::TECH_BLUE;
        part.heat_progress = PartProgress::Heat.add(0.2).min(PartProgress::Warmup);
        part.progress = PartProgress::Warmup.blend(PartProgress::Reload, 0.1);
        part.x = 13.5 / 4.0;
        part.y = 10.0 / 4.0 - fi * 2.0;
        part.move_y = 1.0 - fi;
        part.move_x = fi * 0.3;
        part.move_rot = -45.0 - fi * 17.0;
        part.moves.push(PartMove::new(
            PartProgress::Reload
                .inv()
                .mul(1.8)
                .inv()
                .curve(fi / 5.0, 0.2),
            0.0,
            0.0,
            36.0,
        ));
        let mut part: DrawPart = part.into();
        part.under = true;
        weapon.parts.push(part);
    }
    let mut bullet = ArtilleryBulletType::new(5.5, 260.0);
    bullet.collides = true;
    bullet.collides_tiles = true;
    bullet.lifetime = 60.0;
    bullet.shoot_effect = "shootBigColor".into();
    bullet.smoke_effect = "shootSmokeSquareBig".into();
    bullet.front_color = Color::WHITE;
    bullet.hit_sound = "none".into();
    bullet.width = 18.0;
    bullet.height = 24.0;
    bullet.range_override = 385.0;
    bullet.back_color = Pal::TECH_BLUE;
    bullet.hit_color = Pal::TECH_BLUE;
    bullet.trail_color = Pal::TECH_BLUE;
    bullet.light_color = Pal::TECH_BLUE;
    bullet.light_radius = 40.0;
    bullet.light_opacity = 0.7;
    bullet.trail_width = 4.5;
    bullet.trail_length = 19;
    bullet.trail_chance = -1.0;
    bullet.despawn_effect = "none".into();
    bullet.despawn_sound = "explosionDull".into();
    bullet.trail_effect = "unit-collaris-trail".into();
    bullet.hit_effect = "unit-collaris-hit".into();
    bullet.despawn_effect = "unit-collaris-hit".into();
    bullet.splash_damage = 120.0;
    bullet.splash_damage_radius = 36.0;
    bullet.frag_bullets = 15;
    bullet.frag_velocity_min = 0.5;
    bullet.frag_random_spread = 130.0;
    bullet.frag_life_min = 0.3;
    bullet.despawn_shake = 5.0;
    let mut fragment = BasicBulletType::new(5.5, 37.0);
    fragment.pierce_cap = 2;
    fragment.pierce_building = true;
    fragment.homing_power = 0.09;
    fragment.homing_range = 150.0;
    fragment.lifetime = 40.0;
    fragment.shoot_effect = "shootBigColor".into();
    fragment.smoke_effect = "shootSmokeSquareBig".into();
    fragment.front_color = Color::WHITE;
    fragment.hit_sound = "none".into();
    fragment.width = 12.0;
    fragment.height = 20.0;
    fragment.back_color = Pal::TECH_BLUE;
    fragment.hit_color = Pal::TECH_BLUE;
    fragment.trail_color = Pal::TECH_BLUE;
    fragment.light_color = Pal::TECH_BLUE;
    fragment.light_radius = 40.0;
    fragment.light_opacity = 0.7;
    fragment.trail_width = 2.2;
    fragment.trail_length = 7;
    fragment.trail_chance = -1.0;
    fragment.collides_air = false;
    fragment.despawn_effect = "none".into();
    fragment.splash_damage = 35.0;
    fragment.splash_damage_radius = 30.0;
    fragment.hit_effect = "unit-collaris-frag-hit".into();
    fragment.despawn_effect = "unit-collaris-frag-hit".into();
    let id = combat.bullet_types.len() as ContentId;
    bullet.frag_bullet = Some(id + 1);
    weapon.bullet = combat.allocate_definitions(vec![
        BulletDefinition::Artillery(bullet),
        BulletDefinition::Basic(fragment),
    ])[0];
    unit.weapons.push(weapon);
    unit
}
pub(super) fn anthicus(
    registry: &ContentRegistry,
    combat: &mut CombatWorld,
) -> (UnitType, UnitType) {
    let mut unit = ErekirUnitType::new(UnitTypes::ANTHICUS, "anthicus");
    unit.constructor = UnitEntityKind::Legs;
    unit.speed = 0.65;
    unit.drag = 0.1;
    unit.hit_size = 21.0;
    unit.rotate_speed = 3.0;
    unit.health = 2700.0;
    unit.armor = 7.0;
    unit.fog_radius = 40.0;
    unit.step_shake = 0.0;
    unit.step_sound = "walkerStepSmall".into();
    unit.step_sound_pitch = 0.78;
    unit.leg_count = 6;
    unit.leg_length = 18.0;
    unit.leg_group_size = 3;
    unit.lock_leg_base = true;
    unit.leg_continuous_move = true;
    unit.leg_extension = -3.0;
    unit.leg_base_offset = 7.0;
    unit.leg_max_length = 1.1;
    unit.leg_min_length = 0.2;
    unit.leg_length_scl = 0.95;
    unit.leg_forward_scl = 0.9;
    unit.leg_move_space = 1.0;
    unit.hovering = true;
    unit.shadow_elevation = 0.2;
    unit.ground_layer = Layer::LEG_UNIT - 1.0;
    for j in 0..3 {
        let i = j as f32;
        let mut part = RegionPart::new("-blade");
        part.layer_offset = -0.01;
        part.heat_layer_offset = 0.005;
        part.x = 2.0;
        part.move_x = 6.0 + i * 1.9;
        part.move_y = 8.0 - 4.0 * i;
        part.move_rot = 40.0 - i * 25.0;
        part.mirror = true;
        part.progress = PartProgress::Warmup.delay(i * 0.2);
        part.heat_progress = PartProgress::Time
            .add(i * 14.0)
            .apply(PartProgress::Constant(7.0), |time, scale| {
                Mathf::absin(time, scale, 1.0)
            });
        part.heat_color = Pal::TECH_BLUE;
        unit.parts.push(part.into());
    }
    let mut weapon = Weapon::new("anthicus-weapon");
    weapon.shoot_sound = "shootMissileLarge".into();
    weapon.shoot_sound_volume = 0.5;
    weapon.x = 29.0 / 4.0;
    weapon.y = -11.0 / 4.0;
    weapon.shoot_y = 1.5;
    weapon.show_stat_sprite = false;
    weapon.reload = 130.0;
    weapon.layer_offset = 0.01;
    weapon.heat_color = Color::RED.into();
    weapon.cooldown_time = 60.0;
    weapon.smooth_reload_speed = 0.15;
    weapon.shoot_warmup_speed = 0.05;
    weapon.min_warmup = 0.9;
    weapon.rotation_limit = 70.0;
    weapon.rotate_speed = 2.0;
    weapon.inaccuracy = 20.0;
    weapon.shoot_status = registry.id(ContentType::Status, "slow").unwrap();
    weapon.rotate = true;
    unit.always_shoot_when_moving = true;
    weapon.shoot = Pattern::Single(ShootPattern {
        shots: 2,
        shot_delay: 6.0,
        ..ShootPattern::default()
    }).into();
    let mut part = RegionPart::new("-blade");
    part.mirror = true;
    part.move_rot = -25.0;
    part.moves
        .push(PartMove::new(PartProgress::Reload, 1.0, 0.0, 0.0));
    part.heat_color = Color::RED;
    weapon.cooldown_time = 60.0;
    let mut part: DrawPart = part.into();
    part.under = true;
    weapon.parts.push(part);
    let mut part = RegionPart::new("-blade");
    part.mirror = true;
    part.move_rot = -50.0;
    part.move_y = -2.0;
    part.moves.push(PartMove::new(
        PartProgress::Reload.shorten(0.5),
        1.0,
        0.0,
        -15.0,
    ));
    part.heat_color = Color::RED;
    weapon.cooldown_time = 60.0;
    let mut part: DrawPart = part.into();
    part.under = true;
    weapon.parts.push(part);
    let mut bullet = BulletType::default();
    bullet.shoot_effect = "unit-anthicus-shoot".into();
    bullet.smoke_effect = "shootBigSmoke2".into();
    weapon.shake = 2.0;
    bullet.speed = 0.0;
    bullet.keep_velocity = false;
    bullet.inaccuracy = 2.0;
    let mut missile = MissileUnitType::new(UnitTypes::ANTHICUS_MISSILE, "anthicus-missile");
    bullet.spawn_unit = Some(missile.unlockable.content.reference());
    missile.engine_size = 1.75;
    missile.engine_layer = Layer::EFFECT;
    missile.speed = 3.35;
    missile.max_range = 6.0;
    missile.lifetime = 60.0 * 1.66;
    missile.outline_color = Pal::DARK_OUTLINE;
    missile.health = 55.0;
    missile.low_altitude = true;
    missile.trail_color = Some(Pal::TECH_BLUE);
    missile.engine_color = Some(Pal::TECH_BLUE);
    let mut part = FlarePart::default();
    part.progress = PartProgress::Life.slope().curve_interp(Interp::POW2_IN);
    part.radius = 0.0;
    part.radius_to = 35.0;
    part.stroke = 3.0;
    part.rotation = 45.0;
    part.y = -5.0;
    part.follow_rotation = true;
    missile.parts.push(part.into());
    let mut death = Weapon::new("");
    death.shoot_sound = "none".into();
    death.shoot_cone = 360.0;
    death.mirror = false;
    death.reload = 1.0;
    death.shoot_on_death = true;
    death.shoot_on_death_effect = Some("massiveExplosion".into());
    let mut explosion = ExplosionBulletType::new(140.0, 25.0);
    explosion.shoot_effect = "unit-anthicus-missile-shoot".into();
    let id = combat.bullet_types.len() as ContentId;
    weapon.bullet = id;
    death.bullet = id + 1;
    combat.allocate_definitions(vec![
        BulletDefinition::Base(bullet),
        BulletDefinition::Explosion(explosion),
    ]);
    unit.weapons.push(weapon);
    missile.weapons.push(death);
    (unit, missile)
}
