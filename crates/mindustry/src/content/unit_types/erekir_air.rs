// Source: core/src/mindustry/content/UnitTypes.java
use super::effects::{Explosion, register_explosion, wave};
use super::*;
use crate::{
    arc::math::interp::Interp,
    entities::{
        abilities::SuppressionFieldAbility,
        bullet::{BulletDefinition, ExplosionBulletType},
        effect::{Effect, EffectContainer, EffectSystem},
        part::{DrawPart, PartMove, PartProgress, RegionPart, ShapePart},
    },
    graphics::{
        DrawList, Layer,
        light_renderer::{LightRenderer, Lighting},
    },
    type_::unit::MissileUnitType,
};

const OBVIATE_SHOOT: &str = "obviate-shoot";
const OBVIATE_EXPLOSION: &str = "obviate-explosion";
const QUELL_PULSE: &str = "quell-missile-pulse";
const DISRUPT_EXPLOSION: &str = "disrupt-missile-explosion";

pub(super) fn obviate(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
    let mut unit = ErekirUnitType::new(UnitTypes::OBVIATE, "obviate");
    unit.constructor = UnitEntityKind::Unit;
    unit.flying = true;
    unit.drag = 0.08;
    unit.speed = 1.8;
    unit.rotate_speed = 2.5;
    unit.accel = 0.09;
    unit.health = 2300.0;
    unit.armor = 6.0;
    unit.hit_size = 25.0;
    unit.engine_size = 4.3;
    unit.engine_offset = 54.0 / 4.0;
    unit.fog_radius = 25.0;
    unit.item_capacity = 0;
    unit.low_altitude = true;
    unit.set_engines_mirror(&[UnitEngine::new(38.0 / 4.0, -46.0 / 4.0, 3.1, 315.0)]);

    let mut blade = RegionPart::new("-blade");
    blade.move_rot = -10.0;
    blade.move_x = -1.0;
    blade
        .moves
        .push(PartMove::new(PartProgress::Reload, 2.0, 1.0, -5.0));
    blade.progress = PartProgress::Warmup;
    blade.mirror = true;
    let mut side = RegionPart::new("-side");
    side.move_x = 2.0;
    side.move_y = -2.0;
    side.progress = PartProgress::Warmup;
    side.mirror = true;
    side.moves
        .push(PartMove::new(PartProgress::Reload, -2.0, 2.0, 0.0));
    let mut side: DrawPart = side.into();
    side.under = true;
    blade.children.push(side);
    unit.parts.push(blade.into());

    let mut weapon = Weapon::new("");
    weapon.shoot_sound = "explosionObviate".into();
    weapon.x = 0.0;
    weapon.y = -2.0;
    weapon.shoot_y = 0.0;
    weapon.reload = 140.0;
    weapon.mirror = false;
    weapon.min_warmup = 0.95;
    weapon.shake = 3.0;
    weapon.cooldown_time = weapon.reload - 10.0;
    // The anonymous BasicBulletType initializer's `shoot` is the enclosing Weapon field.
    weapon.shoot = Pattern::Helix(ShootHelix::new(5.0, 1.0)).into();

    let mut bullet = BasicBulletType::default();
    bullet.shoot_effect = OBVIATE_SHOOT.into();
    bullet.smoke_effect = "shootSmokeTitan".into();
    bullet.hit_color = Pal::SAP_BULLET;
    bullet.despawn_sound = "explosionArtilleryShock".into();
    bullet.sprite = "large-orb".into();
    bullet.trail_effect = "missileTrail".into();
    bullet.trail_interval = 3.0;
    bullet.trail_param = 4.0;
    bullet.speed = 3.0;
    bullet.damage = 75.0;
    bullet.lifetime = 60.0;
    bullet.width = 15.0;
    bullet.height = 15.0;
    bullet.back_color = Pal::SAP_BULLET_BACK;
    bullet.front_color = Pal::SAP_BULLET;
    bullet.shrink_x = 0.0;
    bullet.shrink_y = 0.0;
    bullet.trail_color = Pal::SAP_BULLET_BACK;
    bullet.trail_length = 12;
    bullet.trail_width = 2.2;
    bullet.despawn_effect = OBVIATE_EXPLOSION.into();
    bullet.hit_effect = OBVIATE_EXPLOSION.into();

    let mut interval = LightningBulletType::new();
    interval.damage = 16.0;
    interval.collides_air = false;
    interval.ammo_multiplier = 1.0;
    interval.lightning_color = Pal::SAP_BULLET;
    interval.lightning_length = 3;
    interval.lightning_length_rand = 6;
    interval.building_damage_multiplier = 0.25;
    let mut lightning = BulletType::new(0.0001, 0.0);
    // Fx.lightning is constructed with lifetime 10 in the source Fx table.
    lightning.lifetime = 10.0;
    lightning.hit_effect = "hitLancer".into();
    lightning.despawn_effect = "none".into();
    lightning.status = registry.id(ContentType::Status, "shocked").unwrap();
    lightning.status_duration = 10.0;
    lightning.hittable = false;
    lightning.light_color = Color::WHITE;
    lightning.building_damage_multiplier = 0.25;

    bullet.bullet_interval = 4.0;
    bullet.lightning_color = Pal::SAP_BULLET;
    bullet.lightning_damage = 17.0;
    bullet.lightning = 8;
    bullet.lightning_length = 2;
    bullet.lightning_length_rand = 8;
    let id = combat.bullet_types.len() as ContentId;
    bullet.interval_bullet = Some(id + 1);
    interval.lightning_type = Some(id + 2);
    weapon.bullet = combat.allocate_definitions(vec![
        BulletDefinition::Basic(bullet),
        BulletDefinition::Lightning(interval),
        BulletDefinition::Base(lightning),
    ])[0];
    unit.weapons.push(weapon);
    unit
}

pub(super) fn quell(_registry: &ContentRegistry, combat: &mut CombatWorld) -> (UnitType, UnitType) {
    let mut unit = ErekirUnitType::new(UnitTypes::QUELL, "quell");
    unit.constructor = UnitEntityKind::Payload;
    unit.ai_controller = Some(ControllerFactory::FlyingFollow);
    unit.env_disabled = 0;
    unit.low_altitude = false;
    unit.flying = true;
    unit.drag = 0.06;
    unit.speed = 1.1;
    unit.rotate_speed = 3.2;
    unit.accel = 0.1;
    unit.health = 6000.0;
    unit.armor = 4.0;
    unit.hit_size = 36.0;
    unit.payload_capacity = 4.0 * 4.0 * TILE_SIZE * TILE_SIZE;
    unit.research_cost_multiplier = 0.0;
    unit.target_air = false;
    unit.engine_size = 4.8;
    unit.engine_offset = 61.0 / 4.0;
    unit.range = 4.3 * 60.0 * 1.4;
    unit.loop_sound_volume = 0.85;
    unit.loop_sound = "loopHover".into();
    unit.abilities
        .push(Ability::SuppressionField(SuppressionFieldAbility {
            reload: 60.0 * 8.0,
            orb_radius: 5.3,
            y: 1.0,
            ..SuppressionFieldAbility::default()
        }));

    let mut weapon = Weapon::new("quell-weapon");
    weapon.shoot_sound = "shootMissileSmall".into();
    weapon.x = 51.0 / 4.0;
    weapon.y = 5.0 / 4.0;
    weapon.rotate = true;
    weapon.rotate_speed = 2.0;
    weapon.reload = 55.0;
    weapon.layer_offset = -0.001;
    weapon.recoil = 1.0;
    weapon.rotation_limit = 60.0;
    // `shake` inside the anonymous bullet initializer resolves to Weapon.shake.
    weapon.shake = 1.0;

    let mut bullet = BasicBulletType::with_sprite(4.3, 70.0, "missile-large");
    bullet.shoot_effect = "shootBig".into();
    bullet.smoke_effect = "shootBigSmoke2".into();
    bullet.lifetime = 60.0 * 0.496;
    bullet.range_override = 361.2;
    bullet.follow_aim_speed = 5.0;
    bullet.width = 12.0;
    bullet.height = 22.0;
    bullet.hit_size = 7.0;
    bullet.hit_color = Pal::SAP_BULLET_BACK;
    bullet.back_color = Pal::SAP_BULLET_BACK;
    bullet.trail_color = Pal::SAP_BULLET_BACK;
    bullet.trail_width = 3.0;
    bullet.trail_length = 12;
    bullet.hit_effect = "hitBulletColor".into();
    bullet.despawn_effect = "hitBulletColor".into();
    bullet.keep_velocity = false;
    bullet.collides_ground = true;
    bullet.collides_air = false;
    bullet.frag_random_spread = 0.0;
    bullet.frag_bullets = 1;
    bullet.frag_velocity_min = 1.0;
    bullet.frag_offset_max = 1.0;
    let mut fragment = BulletType::default();
    fragment.speed = 0.0;
    fragment.keep_velocity = false;
    fragment.collides_air = false;

    let mut missile = MissileUnitType::new(UnitTypes::QUELL_MISSILE, "quell-missile");
    fragment.spawn_unit = Some(missile.unlockable.content.reference());
    missile.target_air = false;
    missile.speed = 4.3;
    missile.max_range = 6.0;
    missile.lifetime = 60.0 * (1.4 - 0.496);
    missile.outline_color = Pal::DARK_OUTLINE;
    missile.engine_color = Some(Pal::SAP_BULLET_BACK);
    missile.trail_color = Some(Pal::SAP_BULLET_BACK);
    missile.engine_layer = Layer::EFFECT;
    missile.health = 45.0;
    missile.loop_sound_volume = 0.1;
    let mut death = Weapon::new("");
    death.shoot_sound = "none".into();
    death.shoot_cone = 360.0;
    death.mirror = false;
    death.reload = 1.0;
    death.shoot_on_death = true;
    death.shoot_on_death_effect = Some("massiveExplosion".into());
    let mut explosion = ExplosionBulletType::new(110.0, 25.0);
    explosion.shoot_effect = QUELL_PULSE.into();
    explosion.collides_air = false;

    let id = combat.bullet_types.len() as ContentId;
    bullet.frag_bullet = Some(id + 1);
    let ids = combat.allocate_definitions(vec![
        BulletDefinition::Basic(bullet),
        BulletDefinition::Base(fragment),
        BulletDefinition::Explosion(explosion),
    ]);
    weapon.bullet = ids[0];
    death.bullet = ids[2];
    missile.weapons.push(death);
    unit.weapons.push(weapon);
    unit.set_engines_mirror(&[
        UnitEngine::new(62.0 / 4.0, -60.0 / 4.0, 3.9, 315.0),
        UnitEngine::new(72.0 / 4.0, -29.0 / 4.0, 3.0, 315.0),
    ]);
    (unit, missile)
}

pub(super) fn disrupt(
    _registry: &ContentRegistry,
    combat: &mut CombatWorld,
) -> (UnitType, UnitType) {
    let mut unit = ErekirUnitType::new(UnitTypes::DISRUPT, "disrupt");
    unit.constructor = UnitEntityKind::Payload;
    unit.ai_controller = Some(ControllerFactory::FlyingFollow);
    unit.env_disabled = 0;
    unit.low_altitude = false;
    unit.flying = true;
    unit.drag = 0.07;
    unit.speed = 1.0;
    unit.rotate_speed = 2.0;
    unit.accel = 0.1;
    unit.health = 12000.0;
    unit.armor = 9.0;
    unit.hit_size = 46.0;
    unit.payload_capacity = 6.0 * 6.0 * TILE_SIZE * TILE_SIZE;
    unit.target_air = false;
    unit.engine_size = 6.0;
    unit.engine_offset = 25.25;
    unit.loop_sound = "loopHover".into();
    unit.abilities
        .push(Ability::SuppressionField(SuppressionFieldAbility {
            reload: 60.0 * 15.0,
            range: 320.0,
            orb_radius: 5.0,
            particle_size: 3.0,
            y: 10.0,
            particles: 10,
            ..SuppressionFieldAbility::default()
        }));
    for sign in [-1.0, 1.0] {
        unit.abilities
            .push(Ability::SuppressionField(SuppressionFieldAbility {
                orb_radius: 5.0,
                particle_size: 3.0,
                y: -32.0 / 4.0,
                x: 43.0 * sign / 4.0,
                particles: 10,
                active: false,
                ..SuppressionFieldAbility::default()
            }));
    }

    let mut weapon = Weapon::new("disrupt-weapon");
    weapon.shoot_sound = "shootMissileLarge".into();
    weapon.shoot_sound_volume = 0.6;
    weapon.x = 78.0 / 4.0;
    weapon.y = -10.0 / 4.0;
    weapon.mirror = true;
    weapon.rotate = true;
    weapon.rotate_speed = 0.4;
    weapon.reload = 70.0;
    weapon.layer_offset = -20.0;
    weapon.recoil = 1.0;
    weapon.rotation_limit = 22.0;
    weapon.min_warmup = 0.95;
    weapon.shoot_warmup_speed = 0.1;
    weapon.shoot_y = 2.0;
    weapon.shoot_cone = 40.0;
    weapon.shoot = Pattern::Single(ShootPattern {
        shots: 3,
        shot_delay: 5.0,
        ..ShootPattern::default()
    }).into();
    weapon.inaccuracy = 28.0;
    let mut blade = RegionPart::new("-blade");
    blade.heat_progress = PartProgress::Warmup;
    blade.progress = PartProgress::Warmup.blend(PartProgress::Reload, 0.15);
    blade.heat_color = Color::value_of("9c50ff").unwrap();
    blade.x = 5.0 / 4.0;
    blade.y = 0.0;
    blade.move_rot = -33.0;
    blade.move_y = -1.0;
    blade.move_x = -1.0;
    blade.mirror = true;
    let mut blade: DrawPart = blade.into();
    blade.under = true;
    weapon.parts.push(blade);
    // This assignment is lexically inside BulletType in Java but belongs to Weapon.
    weapon.shake = 1.0;

    let mut bullet = BulletType::default();
    bullet.shoot_effect = "sparkShoot".into();
    bullet.smoke_effect = "shootSmokeTitan".into();
    bullet.hit_color = Pal::SUPPRESS;
    bullet.speed = 0.0;
    bullet.keep_velocity = false;
    bullet.collides_air = false;
    let mut missile = MissileUnitType::new(UnitTypes::DISRUPT_MISSILE, "disrupt-missile");
    bullet.spawn_unit = Some(missile.unlockable.content.reference());
    missile.target_air = false;
    missile.speed = 4.6;
    missile.max_range = 5.0;
    missile.outline_color = Pal::DARK_OUTLINE;
    missile.health = 70.0;
    missile.homing_delay = 10.0;
    missile.low_altitude = true;
    missile.engine_size = 3.0;
    missile.engine_color = Some(Pal::SAP_BULLET_BACK);
    missile.trail_color = Some(Pal::SAP_BULLET_BACK);
    missile.engine_layer = Layer::EFFECT;
    missile.death_explosion_effect = "none".into();
    missile.loop_sound_volume = 0.1;
    missile.parts.push(
        ShapePart {
            layer: Layer::EFFECT,
            circle: true,
            y: -0.25,
            radius: 1.5,
            color: Some(Pal::SUPPRESS),
            color_to: Some(Color::WHITE),
            progress: PartProgress::Life.curve_interp(Interp::POW5_IN),
            ..ShapePart::default()
        }
        .into(),
    );
    let mut fin = RegionPart::new("-fin");
    fin.mirror = true;
    fin.progress = PartProgress::Life.mul(3.0).curve_interp(Interp::POW5_IN);
    fin.move_rot = 32.0;
    fin.rotation = -6.0;
    fin.move_y = 1.5;
    fin.x = 3.0 / 4.0;
    fin.y = -6.0 / 4.0;
    missile.parts.push(fin.into());

    let mut death = Weapon::new("");
    death.shoot_cone = 360.0;
    death.mirror = false;
    death.reload = 1.0;
    death.shoot_on_death = true;
    death.shoot_on_death_effect = Some("massiveExplosion".into());
    let mut explosion = ExplosionBulletType::new(140.0, 25.0);
    explosion.collides_air = false;
    explosion.suppression_range = 140.0;
    explosion.shoot_effect = DISRUPT_EXPLOSION.into();
    let ids = combat.allocate_definitions(vec![
        BulletDefinition::Base(bullet),
        BulletDefinition::Explosion(explosion),
    ]);
    weapon.bullet = ids[0];
    death.bullet = ids[1];
    missile.weapons.push(death);
    unit.weapons.push(weapon);
    unit.set_engines_mirror(&[
        UnitEngine::new(95.0 / 4.0, -56.0 / 4.0, 5.0, 330.0),
        UnitEngine::new(89.0 / 4.0, -95.0 / 4.0, 4.0, 315.0),
    ]);
    (unit, missile)
}

pub(super) fn load_effects(effects: &mut EffectSystem) {
    let wave = effects.register(Effect::new(
        "obviate-shoot-wave",
        14.0,
        30.0,
        obviate_shoot_wave,
    ));
    let titan = effects.find("shootTitan").unwrap().id;
    effects.register_multi(OBVIATE_SHOOT, vec![titan, wave]);
    register_explosion(effects, OBVIATE_EXPLOSION, 22.0, obviate_explosion);
    let pulse = effects.find("shootQuellPulse").unwrap().id;
    effects.register_wrap(QUELL_PULSE, pulse, Pal::SUPPRESS, 0.0);
    register_explosion(effects, DISRUPT_EXPLOSION, 50.0, disrupt_explosion);
}

fn obviate_shoot_wave(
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
        Color::WHITE,
        Pal::SAP_BULLET_BACK,
        26.0,
        4.0,
    );
}

fn obviate_explosion(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    Explosion {
        wave_color: Pal::SAP_BULLET,
        smoke_color: Color::GRAY,
        spark_color: Pal::SAP,
        wave_stroke: 4.0,
        wave_rad: 40.0,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}

fn disrupt_explosion(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    let mut wave_color = Pal::SAP;
    wave_color.mul(1.8);
    Explosion {
        wave_stroke: 5.0,
        wave_life: 12.0,
        wave_color,
        spark_color: Pal::SUPPRESS,
        smoke_color: Pal::SUPPRESS,
        wave_rad: 40.0,
        smoke_size: 4.0,
        smokes: 7,
        smoke_size_base: 0.0,
        sparks: 10,
        spark_rad: 40.0,
        spark_len: 6.0,
        spark_stroke: 2.0,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}
