// Source: core/src/mindustry/content/UnitTypes.java
use super::effects::{Explosion, register_explosion};
use super::*;
use crate::{
    arc::math::{Mathf, geom::Rect},
    entities::{
        bullet::BulletDefinition,
        effect::{EffectContainer, EffectSystem},
        part::{DrawPart, PartProgress, RegionPart},
    },
    graphics::{
        BlendMode, DrawList,
        light_renderer::{LightRenderer, Lighting},
    },
};

const BULLET_COLOR: Color = Color {
    r: 254.0 / 255.0,
    g: 179.0 / 255.0,
    b: 128.0 / 255.0,
    a: 1.0,
};
const SHOOT_EFFECT: &str = "unit-conquer-shoot";

pub(super) fn conquer(registry: &ContentRegistry, combat: &mut CombatWorld) -> UnitType {
    let mut unit = TankUnitType::new(UnitTypes::CONQUER, "conquer");
    unit.constructor = UnitEntityKind::Tank;
    unit.hit_size = 46.0;
    unit.tread_pull_offset = 1;
    unit.speed = 0.48;
    unit.health = 22000.0;
    unit.armor = 26.0;
    unit.crush_damage = 25.0 / 5.0;
    unit.rotate_speed = 0.8;
    unit.floor_multiplier = 0.3;
    unit.immunities
        .insert(registry.id(ContentType::Status, "burning").unwrap());
    unit.immunities
        .insert(registry.id(ContentType::Status, "melting").unwrap());
    unit.tank_move_volume *= 1.5;
    unit.tank_move_sound = "tankMoveHeavy".into();
    unit.crush_fragile = true;
    let xo = 231.0 / 2.0;
    let yo = 231.0 / 2.0;
    unit.tread_rects = vec![
        Rect::new(27.0 - xo, 152.0 - yo, 56.0, 73.0),
        Rect::new(24.0 - xo, 51.0 - 9.0 - yo, 29.0, 17.0),
        Rect::new(59.0 - xo, 18.0 - 9.0 - yo, 39.0, 19.0),
    ];

    let mut weapon = Weapon::new("conquer-weapon");
    weapon.shoot_sound = "shootConquer".into();
    weapon.layer_offset = 0.1;
    weapon.reload = 100.0;
    weapon.shoot_y = 32.5;
    weapon.shake = 5.0;
    weapon.recoil = 5.0;
    weapon.rotate = true;
    weapon.rotate_speed = 0.6;
    weapon.mirror = false;
    weapon.x = 0.0;
    weapon.y = -2.0;
    weapon.shadow = 50.0;
    weapon.heat_color = Color::value_of("f9350f").unwrap().into();
    weapon.shoot_warmup_speed = 0.06;
    weapon.cooldown_time = 110.0;
    weapon.min_warmup = 0.9;

    let mut glow = RegionPart::new("-glow");
    glow.color = Some(Color::RED);
    glow.blending = BlendMode::Additive;
    glow.outline = false;
    glow.mirror = false;
    weapon.parts.push(glow.into());

    let mut sides = RegionPart::new("-sides");
    sides.progress = PartProgress::Warmup;
    sides.mirror = true;
    sides.move_x = 0.75;
    sides.move_y = 0.75;
    sides.move_rot = 82.0;
    sides.x = 37.0 / 4.0;
    sides.y = 8.0 / 4.0;
    let mut sides: DrawPart = sides.into();
    sides.under = true;
    weapon.parts.push(sides);

    let mut sinks = RegionPart::new("-sinks");
    sinks.progress = PartProgress::Warmup;
    sinks.mirror = true;
    sinks.heat_color = Color::new(1.0, 0.1, 0.1, 1.0);
    sinks.move_x = 17.0 / 4.0;
    sinks.move_y = -15.0 / 4.0;
    sinks.x = 32.0 / 4.0;
    sinks.y = -34.0 / 4.0;
    let mut sinks: DrawPart = sinks.into();
    sinks.under = true;
    weapon.parts.push(sinks);

    let mut sinks_heat = RegionPart::new("-sinks-heat");
    sinks_heat.blending = BlendMode::Additive;
    sinks_heat.progress = PartProgress::Warmup;
    sinks_heat.mirror = true;
    sinks_heat.outline = false;
    sinks_heat.color_to = Some(Color::new(1.0, 0.0, 0.0, 0.5));
    sinks_heat.color = Some(Color::new(1.0, 0.0, 0.0, 0.0));
    sinks_heat.move_x = 17.0 / 4.0;
    sinks_heat.move_y = -15.0 / 4.0;
    sinks_heat.x = 32.0 / 4.0;
    sinks_heat.y = -34.0 / 4.0;
    weapon.parts.push(sinks_heat.into());

    for index in 1..=3 {
        let mut blade = RegionPart::new("-blade");
        blade.progress = PartProgress::Warmup
            .delay((3 - index) as f32 * 0.3)
            .blend(PartProgress::Reload, 0.3);
        blade.heat_progress = PartProgress::Heat.add(0.3).min(PartProgress::Warmup);
        blade.heat_color = Color::new(1.0, 0.1, 0.1, 1.0);
        blade.mirror = true;
        blade.move_rot = -40.0 * index as f32;
        blade.move_x = 3.0;
        blade.layer_offset = -0.002;
        blade.x = 11.0 / 4.0;
        let mut blade: DrawPart = blade.into();
        blade.under = true;
        weapon.parts.push(blade);
    }

    let mut bullet = BasicBulletType::new(8.0, 360.0);
    bullet.sprite = "missile-large".into();
    bullet.width = 12.0;
    bullet.height = 20.0;
    bullet.lifetime = 35.0;
    bullet.hit_size = 6.0;
    bullet.smoke_effect = "shootSmokeTitan".into();
    bullet.pierce_cap = 3;
    bullet.pierce = true;
    bullet.pierce_building = true;
    bullet.hit_color = BULLET_COLOR;
    bullet.back_color = BULLET_COLOR;
    bullet.trail_color = BULLET_COLOR;
    bullet.front_color = Color::WHITE;
    bullet.trail_width = 4.0;
    bullet.trail_length = 9;
    bullet.hit_effect = "massiveExplosion".into();
    bullet.despawn_effect = "massiveExplosion".into();
    bullet.shoot_effect = SHOOT_EFFECT.into();

    let id = combat.bullet_types.len() as ContentId;
    let mut spawned = Vec::new();
    let count = 6;
    for j in 0..count {
        for sign in [-1.0, 1.0] {
            let fin = 0.05 + (j + 1) as f32 / count as f32;
            let life = bullet.lifetime / Mathf::lerp(fin, 1.0, 0.5);
            let mut spawn = BasicBulletType::new(bullet.speed * fin, 60.0);
            spawn.drag = 0.002;
            spawn.width = 12.0;
            spawn.height = 11.0;
            spawn.lifetime = life + 5.0;
            spawn.weave_random = false;
            spawn.hit_size = 5.0;
            spawn.pierce_cap = 2;
            spawn.pierce = true;
            spawn.show_stats = j == 0 && sign > 0.0;
            spawn.pierce_building = true;
            spawn.hit_color = BULLET_COLOR;
            spawn.back_color = BULLET_COLOR;
            spawn.trail_color = BULLET_COLOR;
            spawn.front_color = Color::WHITE;
            spawn.trail_width = 2.5;
            spawn.trail_length = 7;
            spawn.weave_scale = (3.0 + j as f32 / 2.0) / 1.2;
            spawn.weave_mag = sign * (4.0 - fin * 2.0);
            spawn.splash_damage = 65.0;
            spawn.splash_damage_radius = 30.0;
            spawn.despawn_effect = format!("unit-conquer-spawn-{}-despawn", spawned.len());
            bullet
                .spawn_bullets
                .push(id + 1 + spawned.len() as ContentId);
            spawned.push(BulletDefinition::Basic(spawn));
        }
    }
    let mut definitions = vec![BulletDefinition::Basic(bullet)];
    definitions.extend(spawned);
    weapon.bullet = combat.allocate_definitions(definitions)[0];
    unit.weapons.push(weapon);

    let mut glow = RegionPart::new("-glow");
    glow.color = Some(Color::RED);
    glow.blending = BlendMode::Additive;
    glow.layer = -1.0;
    glow.outline = false;
    unit.parts.push(glow.into());
    unit
}

pub(super) fn load_effects(effects: &mut EffectSystem) {
    register_explosion(effects, SHOOT_EFFECT, 40.0, shoot_explosion);
    // Each loop iteration constructs a distinct Effect in UnitTypes.load.
    for index in 0..12 {
        register_explosion(
            effects,
            &format!("unit-conquer-spawn-{index}-despawn"),
            50.0,
            spawn_explosion,
        );
    }
}

fn shoot_explosion(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    Explosion {
        wave_stroke: 4.0,
        wave_color: BULLET_COLOR,
        spark_color: BULLET_COLOR,
        wave_rad: 15.0,
        smoke_size: 5.0,
        smokes: 8,
        smoke_size_base: 0.0,
        smoke_color: BULLET_COLOR,
        sparks: 8,
        spark_rad: 40.0,
        spark_len: 4.0,
        spark_stroke: 3.0,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}

fn spawn_explosion(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    Explosion {
        wave_stroke: 4.0,
        wave_color: BULLET_COLOR,
        spark_color: BULLET_COLOR,
        wave_rad: 30.0,
        smoke_size: 7.0,
        smokes: 6,
        smoke_size_base: 0.0,
        smoke_color: BULLET_COLOR,
        sparks: 5,
        spark_rad: 30.0,
        spark_len: 3.0,
        spark_stroke: 1.5,
        ..Explosion::default()
    }
    .render(e, draw, lights, lighting);
}
