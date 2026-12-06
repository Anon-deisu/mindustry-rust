// Source: core/src/mindustry/content/Blocks.java
use super::{ContentRegistry, DuplicateContentName};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::ContentType,
    entities::{
        CombatWorld,
        abilities::{Ability, ForceFieldAbility, MoveEffectAbility},
        bullet::{ArtilleryBulletType, BulletDefinition, BulletType, ExplosionBulletType},
        effect::{EffectSystem, WaveEffect},
        part::{PartProgress, ShapePart},
    },
    graphics::{Layer, Pal},
    type_::{UnitType, Weapon, unit::MissileUnitType},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlockMissileIds {
    pub scathe_missile: ContentId,
    pub scathe_missile_phase: ContentId,
    pub scathe_missile_surge: ContentId,
    pub scathe_missile_surge_split: ContentId,
}

pub fn register_names(
    registry: &mut ContentRegistry,
) -> Result<BlockMissileIds, DuplicateContentName> {
    Ok(BlockMissileIds {
        scathe_missile: registry.register(ContentType::Unit, "scathe-missile")?,
        scathe_missile_phase: registry.register(ContentType::Unit, "scathe-missile-phase")?,
        scathe_missile_surge: registry.register(ContentType::Unit, "scathe-missile-surge")?,
        scathe_missile_surge_split: registry
            .register(ContentType::Unit, "scathe-missile-surge-split")?,
    })
}

/// Construction only: the canonical content initialization phase initializes these units once.
pub fn load(
    ids: &BlockMissileIds,
    combat: &mut CombatWorld,
    registry: &ContentRegistry,
) -> Vec<UnitType> {
    let mut units = vec![
        load_scathe_missile(ids, combat, registry),
        load_scathe_missile_phase(ids, combat, registry),
    ];
    units.extend(load_scathe_missile_surge(ids, combat, registry));
    units
}

/// The three WaveEffect objects and four MultiEffect objects are separate source instances.
pub fn load_effects(effects: &mut EffectSystem) {
    let massive = effects.find("massiveExplosion").unwrap().id;
    let scathe = effects.find("scatheExplosion").unwrap().id;
    let light = effects.find("scatheLight").unwrap().id;
    let small = effects.find("scatheExplosionSmall").unwrap().id;
    let light_small = effects.find("scatheLightSmall").unwrap().id;
    let wave = scathe_wave(130.0).register(effects, "block-scathe-missile-wave");
    effects.register_multi(
        "block-scathe-missile-shoot",
        vec![massive, scathe, light, wave],
    );
    let wave = scathe_wave(130.0).register(effects, "block-scathe-missile-phase-wave");
    effects.register_multi(
        "block-scathe-missile-phase-shoot",
        vec![massive, scathe, light, wave],
    );
    effects.register_multi("block-scathe-missile-surge-shoot", vec![massive, small]);
    let wave = scathe_wave(100.0).register(effects, "block-scathe-missile-surge-split-wave");
    effects.register_multi(
        "block-scathe-missile-surge-split-shoot",
        vec![massive, small, light_small, wave],
    );
}

fn scathe_wave(size_to: f32) -> WaveEffect {
    let mut wave = WaveEffect::new();
    wave.lifetime = 10.0;
    wave.stroke_from = 4.0;
    wave.size_to = size_to;
    wave
}

pub fn load_scathe_missile(
    ids: &BlockMissileIds,
    combat: &mut CombatWorld,
    _registry: &ContentRegistry,
) -> UnitType {
    let mut unit = MissileUnitType::new(ids.scathe_missile, "scathe-missile");
    let color = Pal::RED_LIGHT;
    unit.speed = 4.6;
    unit.max_range = 6.0;
    unit.lifetime = 60.0 * 5.5;
    unit.hit_size = 10.0;
    unit.outline_color = Pal::DARK_OUTLINE;
    unit.trail_color = Some(color);
    unit.engine_color = Some(color);
    unit.engine_layer = Layer::EFFECT;
    unit.engine_size = 3.1;
    unit.engine_offset = 10.0;
    unit.rotate_speed = 0.25;
    unit.trail_length = 18;
    unit.missile_accel_time = 50.0;
    unit.low_altitude = true;
    unit.loop_sound = "loopMissileTrail".into();
    unit.loop_sound_volume = 0.6;
    unit.death_sound = "explosionMissile".into();
    unit.target_air = false;
    unit.target_under_blocks = false;
    unit.fog_radius = 6.0;
    unit.health = 240.0;
    let mut weapon = Weapon::new("");
    weapon.shoot_cone = 360.0;
    weapon.mirror = false;
    weapon.reload = 1.0;
    unit.death_explosion_effect = "massiveExplosion".into();
    weapon.shoot_on_death = true;
    weapon.shake = 10.0;
    let bullet_id = combat.allocate_definition(ExplosionBulletType::new(1000.0, 65.0).into());
    {
        let bullet = &mut combat.bullet_types[bullet_id as usize];
        bullet.hit_color = color;
        bullet.shoot_effect = "block-scathe-missile-shoot".into();
        bullet.collides_air = false;
        bullet.building_damage_multiplier = 0.1;
        bullet.ammo_multiplier = 1.0;
        bullet.frag_life_min = 0.1;
        bullet.frag_bullets = 7;
    }
    let fragment_id = combat.allocate_definition(ArtilleryBulletType::new(3.4, 32.0).into());
    {
        let BulletDefinition::Artillery(fragment) = &mut combat.bullet_types[fragment_id as usize]
        else {
            unreachable!()
        };
        fragment.building_damage_multiplier = 0.1;
        fragment.drag = 0.02;
        fragment.hit_effect = "massiveExplosion".into();
        fragment.despawn_effect = "scatheSlash".into();
        fragment.knockback = 0.8;
        fragment.lifetime = 23.0;
        fragment.height = 18.0;
        fragment.width = 18.0;
        fragment.collides_tiles = false;
        fragment.splash_damage_radius = 40.0;
        fragment.splash_damage = 100.0;
        fragment.hit_color = color;
        fragment.trail_color = color;
        fragment.back_color = color;
        fragment.front_color = Color::WHITE;
        fragment.smoke_effect = "shootBigSmoke2".into();
        fragment.despawn_shake = 7.0;
        fragment.light_radius = 30.0;
        fragment.light_color = color;
        fragment.light_opacity = 0.5;
        fragment.trail_length = 20;
        fragment.trail_width = 3.5;
        fragment.trail_effect = "none".into();
    }
    combat.bullet_types[bullet_id as usize].frag_bullet = Some(fragment_id);
    weapon.bullet = bullet_id;
    unit.weapons.push(weapon);
    let mut ability = MoveEffectAbility::default();
    ability.effect = "missileTrailSmoke".into();
    ability.rotation = 180.0;
    ability.y = -9.0;
    let mut smoke_color = Color::grays(0.6);
    smoke_color.lerp(Pal::RED_LIGHT, 0.5);
    smoke_color.a = 0.4;
    ability.color = smoke_color;
    ability.interval = 7.0;
    unit.abilities.push(Ability::MoveEffect(ability));
    unit
}
pub fn load_scathe_missile_phase(
    ids: &BlockMissileIds,
    combat: &mut CombatWorld,
    _registry: &ContentRegistry,
) -> UnitType {
    let mut unit = MissileUnitType::new(ids.scathe_missile_phase, "scathe-missile-phase");
    let color = Color::rgba8888(0xffd37fff);
    unit.speed = 2.5;
    unit.max_range = 6.0;
    unit.lifetime = 60.0 * 9.77;
    unit.hit_size = 10.0;
    unit.outline_color = Pal::DARK_OUTLINE;
    unit.trail_color = Some(color);
    unit.engine_color = Some(color);
    unit.engine_layer = Layer::EFFECT;
    unit.engine_size = 3.1;
    unit.engine_offset = 10.0;
    unit.rotate_speed = 0.2;
    unit.trail_length = 18;
    unit.missile_accel_time = 50.0;
    unit.low_altitude = true;
    unit.loop_sound = "loopMissileTrail".into();
    unit.loop_sound_volume = 0.6;
    unit.death_sound = "explosionMissile".into();
    unit.target_air = false;
    unit.target_under_blocks = false;
    let mut part = ShapePart::default();
    part.progress = PartProgress::constant(1.0);
    part.color = Some(Pal::ACCENT);
    part.sides = 6;
    part.radius = 3.0;
    part.rotate_speed = 3.0;
    part.hollow = true;
    part.layer = Layer::EFFECT;
    part.y = 1.8;
    unit.parts.push(part.into());
    unit.fog_radius = 6.0;
    unit.health = 500.0;
    let mut weapon = Weapon::new("");
    weapon.shoot_cone = 360.0;
    weapon.mirror = false;
    weapon.reload = 1.0;
    unit.death_explosion_effect = "massiveExplosion".into();
    weapon.shoot_on_death = true;
    weapon.shake = 10.0;
    let bullet_id = combat.allocate_definition(ExplosionBulletType::new(320.0, 120.0).into());
    {
        let bullet = &mut combat.bullet_types[bullet_id as usize];
        bullet.reload_multiplier = 0.8;
        bullet.ammo_multiplier = 5.0;
        bullet.hit_color = color;
        bullet.shoot_effect = "block-scathe-missile-phase-shoot".into();
        bullet.collides_air = false;
        bullet.building_damage_multiplier = 0.1;
        bullet.frag_life_min = 0.1;
        bullet.frag_bullets = 7;
    }
    let fragment_id = combat.allocate_definition(ArtilleryBulletType::new(3.4, 32.0).into());
    {
        let BulletDefinition::Artillery(fragment) = &mut combat.bullet_types[fragment_id as usize]
        else {
            unreachable!()
        };
        fragment.building_damage_multiplier = 0.2;
        fragment.drag = 0.02;
        fragment.hit_effect = "massiveExplosion".into();
        fragment.despawn_effect = "scatheSlash".into();
        fragment.knockback = 0.8;
        fragment.lifetime = 23.0;
        fragment.height = 18.0;
        fragment.width = 18.0;
        fragment.collides_tiles = false;
        fragment.splash_damage_radius = 56.0;
        fragment.splash_damage = 120.0;
        fragment.hit_color = color;
        fragment.trail_color = color;
        fragment.back_color = color;
        fragment.front_color = Color::WHITE;
        fragment.smoke_effect = "shootBigSmoke2".into();
        fragment.despawn_shake = 7.0;
        fragment.light_radius = 30.0;
        fragment.light_color = color;
        fragment.light_opacity = 0.5;
        fragment.trail_length = 20;
        fragment.trail_width = 3.5;
        fragment.trail_effect = "none".into();
    }
    combat.bullet_types[bullet_id as usize].frag_bullet = Some(fragment_id);
    weapon.bullet = bullet_id;
    unit.weapons.push(weapon);
    let mut ability = MoveEffectAbility::default();
    ability.effect = "missileTrailSmoke".into();
    ability.rotation = 180.0;
    ability.y = -9.0;
    let mut smoke_color = Color::grays(0.6);
    smoke_color.lerp(Pal::RED_LIGHT, 0.5);
    smoke_color.a = 0.4;
    ability.color = smoke_color;
    ability.interval = 15.0;
    unit.abilities.push(Ability::MoveEffect(ability));
    unit.abilities
        .push(Ability::ForceField(ForceFieldAbility::new(
            120.0,
            0.0,
            3000.0,
            999999999.0,
        )));
    unit
}
pub fn load_scathe_missile_surge(
    ids: &BlockMissileIds,
    combat: &mut CombatWorld,
    _registry: &ContentRegistry,
) -> Vec<UnitType> {
    let color = Color::rgba8888(0xf7e97eff);
    let mut unit = MissileUnitType::new(ids.scathe_missile_surge, "scathe-missile-surge");
    unit.speed = 4.4;
    unit.max_range = 6.0;
    unit.lifetime = 60.0 * 1.4;
    unit.hit_size = 10.0;
    unit.outline_color = Pal::DARK_OUTLINE;
    unit.trail_color = Some(color);
    unit.engine_color = Some(color);
    unit.engine_layer = Layer::EFFECT;
    unit.engine_size = 3.1;
    unit.engine_offset = 10.0;
    unit.rotate_speed = 0.25;
    unit.trail_length = 18;
    unit.missile_accel_time = 30.0;
    unit.low_altitude = true;
    unit.loop_sound = "loopMissileTrail".into();
    unit.loop_sound_volume = 0.6;
    unit.death_sound = "explosionMissile".into();
    unit.target_air = false;
    unit.target_under_blocks = false;
    unit.fog_radius = 6.0;
    unit.health = 300.0;
    let mut weapon = Weapon::new("");
    weapon.shoot_cone = 360.0;
    weapon.rotate = true;
    weapon.rotate_speed = 0.0;
    weapon.rotation_limit = 0.0;
    weapon.reload = 1.0;
    unit.death_explosion_effect = "massiveExplosion".into();
    weapon.shoot_on_death = true;
    weapon.shake = 10.0;
    let bullet_id = combat.allocate_definition(ExplosionBulletType::new(1800.0, 40.0).into());
    {
        let bullet = &mut combat.bullet_types[bullet_id as usize];
        bullet.ammo_multiplier = 1.0;
        bullet.reload_multiplier = 0.9;
        bullet.lightning = 10;
        bullet.lightning_damage = 45.0;
        bullet.lightning_length = 12;
        bullet.hit_color = color;
        bullet.shoot_effect = "block-scathe-missile-surge-shoot".into();
        bullet.collides_air = false;
        bullet.building_damage_multiplier = 0.1;
        bullet.frag_life_min = 0.1;
        bullet.frag_bullets = 5;
        bullet.frag_random_spread = 0.0;
        bullet.frag_spread = 20.0;
    }
    let fragment_id = combat.allocate_definition(BulletType::default().into());
    {
        let fragment = &mut combat.bullet_types[fragment_id as usize];
        fragment.shoot_effect = "shootBig".into();
        fragment.smoke_effect = "shootSmokeMissileColor".into();
        fragment.hit_color = color;
        fragment.ammo_multiplier = 1.0;
    }
    let mut split =
        MissileUnitType::new(ids.scathe_missile_surge_split, "scathe-missile-surge-split");
    split.speed = 4.8;
    split.max_range = 6.0;
    split.lifetime = 60.0 * 3.7;
    split.outline_color = Pal::DARK_OUTLINE;
    split.trail_color = Some(color);
    split.engine_color = Some(color);
    split.engine_layer = Layer::EFFECT;
    split.engine_size = 2.2;
    split.engine_offset = 8.0;
    split.rotate_speed = 1.4;
    split.trail_length = 12;
    split.low_altitude = true;
    split.loop_sound = "loopMissileTrail".into();
    split.loop_sound_volume = 0.6;
    split.death_sound = "explosionMissile".into();
    split.target_air = false;
    split.target_under_blocks = false;
    split.fog_radius = 6.0;
    split.health = 50.0;
    let mut death = Weapon::new("");
    death.shoot_cone = 360.0;
    death.mirror = false;
    death.reload = 1.0;
    split.death_explosion_effect = "massiveExplosion".into();
    death.shoot_on_death = true;
    death.shake = 10.0;
    let explosion_id = combat.allocate_definition(ExplosionBulletType::new(180.0, 35.0).into());
    {
        let explosion = &mut combat.bullet_types[explosion_id as usize];
        explosion.lightning = 4;
        explosion.lightning_damage = 25.0;
        explosion.lightning_length = 6;
        explosion.hit_color = color;
        explosion.shoot_effect = "block-scathe-missile-surge-split-shoot".into();
        explosion.collides_air = false;
        explosion.building_damage_multiplier = 0.1;
    }
    death.bullet = explosion_id;
    split.weapons.push(death);
    let mut smoke_color = Color::grays(0.6);
    smoke_color.lerp(color, 0.5);
    smoke_color.a = 0.4;
    let mut split_ability = MoveEffectAbility::default();
    split_ability.effect = "missileTrailSmokeSmall".into();
    split_ability.rotation = 180.0;
    split_ability.y = -9.0;
    split_ability.color = smoke_color;
    split_ability.interval = 5.0;
    split.abilities.push(Ability::MoveEffect(split_ability));
    combat.bullet_types[fragment_id as usize].spawn_unit = Some(split.unlockable.content.reference());
    combat.bullet_types[bullet_id as usize].frag_bullet = Some(fragment_id);
    weapon.bullet = bullet_id;
    unit.weapons.push(weapon);
    let mut ability = MoveEffectAbility::default();
    ability.effect = "missileTrailSmoke".into();
    ability.rotation = 180.0;
    ability.y = -9.0;
    ability.color = smoke_color;
    ability.interval = 7.0;
    unit.abilities.push(Ability::MoveEffect(ability));
    vec![unit, split]
}
