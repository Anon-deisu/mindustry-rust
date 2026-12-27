// Source: core/src/mindustry/content/UnitTypes.java
use super::*;
use crate::{
    arc::math::{Angles, Rand, Vec2, geom::Rect},
    entities::{
        bullet::RailBulletType,
        effect::{Effect, EffectContainer, EffectSystem},
    },
    graphics::{
        DrawList, Drawf,
        light_renderer::{LightRenderer, Lighting},
    },
};
pub(super) fn locus(combat: &mut CombatWorld) -> UnitType {
    let mut unit = TankUnitType::new(UnitTypes::LOCUS, "locus");
    unit.constructor = UnitEntityKind::Tank;
    unit.hit_size = 18.0;
    unit.tread_pull_offset = 5;
    unit.speed = 0.7;
    unit.rotate_speed = 2.6;
    unit.health = 2100.0;
    unit.armor = 8.0;
    unit.item_capacity = 0;
    unit.floor_multiplier = 0.8;
    unit.crush_fragile = true;
    unit.research_cost_multiplier = 0.0;
    unit.tank_move_volume *= 0.55;
    unit.tank_move_sound = "tankMove".into();
    unit.tread_rects = vec![Rect::new(17.0 - 96.0 / 2.0, 10.0 - 96.0 / 2.0, 19.0, 76.0)];
    let mut weapon = Weapon::new("locus-weapon");
    weapon.shoot_sound = "shootLocus".into();
    weapon.layer_offset = 0.0001;
    weapon.reload = 18.0;
    weapon.shoot_y = 10.0;
    weapon.recoil = 1.0;
    weapon.rotate = true;
    weapon.rotate_speed = 1.4;
    weapon.mirror = false;
    weapon.shoot_cone = 2.0;
    weapon.x = 0.0;
    weapon.y = 0.0;
    weapon.heat_color = Color::rgba8888(0xf9350fff);
    weapon.cooldown_time = 30.0;
    weapon.shoot = Pattern::Alternate(ShootAlternate::new(3.5));
    let mut bullet = RailBulletType::default();
    bullet.length = 160.0;
    bullet.damage = 48.0;
    bullet.hit_color = Color::rgba8888(0xfeb380ff);
    bullet.end_effect = "hitBulletColor".into();
    bullet.hit_effect = "hitBulletColor".into();
    bullet.pierce_damage_factor = 0.8;
    bullet.smoke_effect = "colorSpark".into();
    bullet.end_effect = "unit-locus-end".into();
    bullet.shoot_effect = "unit-locus-shoot".into();
    bullet.line_effect = "unit-locus-line".into();
    weapon.bullet = combat.allocate_definition(bullet.into());
    unit.weapons.push(weapon);
    unit
}
pub(super) fn load_effects(effects: &mut EffectSystem) {
    effects.register(Effect::new("unit-locus-end", 14.0, 50.0, locus_end));
    effects.register(Effect::new("unit-locus-shoot", 10.0, 50.0, locus_shoot));
    effects.register(Effect::new("unit-locus-line", 20.0, 50.0, locus_line));
}
fn locus_end(e: &mut EffectContainer, draw: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    draw.color = e.color;
    Drawf::tri(draw, e.x, e.y, e.fout() * 1.5, 5.0, e.rotation);
}
fn locus_shoot(e: &mut EffectContainer, draw: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    draw.color = e.color;
    let w = 1.2 + 7.0 * e.fout();
    Drawf::tri(draw, e.x, e.y, w, 30.0 * e.fout(), e.rotation);
    draw.color = e.color;
    for i in [-1.0, 1.0] {
        Drawf::tri(
            draw,
            e.x,
            e.y,
            w * 0.9,
            18.0 * e.fout(),
            e.rotation + i * 90.0,
        );
    }
    Drawf::tri(draw, e.x, e.y, w, 4.0 * e.fout(), e.rotation + 180.0);
}
fn locus_line(e: &mut EffectContainer, draw: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(v) = e.data::<Vec2>() else {
        return;
    };
    draw.color = e.color;
    draw.stroke = e.fout() * 0.9 + 0.6;
    let mut rand = Rand::new(e.id as i64);
    for _ in 0..7 {
        let distance = rand.random(8.0, v.dst_xy(e.x, e.y) - 8.0);
        let x = e.x + Angles::trnsx(e.rotation, distance);
        let y = e.y + Angles::trnsy(e.rotation, distance);
        let angle = e.rotation + e.finpow();
        let length = e.foutpowdown() * 20.0 * rand.random(0.5, 1.0) + 0.3;
        let dx = Angles::trnsx(angle, length / 2.0);
        let dy = Angles::trnsy(angle, length / 2.0);
        draw.line([x - dx, y - dy], [x + dx, y + dy]);
    }
    e.scaled(14.0, |b| {
        draw.stroke = b.fout() * 1.5;
        draw.color = e.color;
        draw.line([e.x, e.y], [v.x, v.y]);
    });
}
