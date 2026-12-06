// Source: core/src/mindustry/content/Fx.java
//! All Fx definitions retain their original construction IDs and renderers.
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand, Vec2},
    },
    entities::effect::{Effect, EffectContainer, EffectRenderer, EffectSystem},
    graphics::{
        DrawList, Drawf, Pal, Trail,
        light_renderer::{LightRenderer, Lighting},
    },
};
use std::cell::RefCell;

mod ambient;
mod block;
mod combat;
mod data;
mod explosion;
mod firing;
mod heavy;
mod movement;
mod naval;
mod positional;
mod production;
mod projectile;
mod resources;
mod unit;
mod weapon;

pub struct Fx;
impl Fx {
    pub const BUILTIN_COUNT: i32 = 267;
    pub fn load(system: &mut EffectSystem) {
        let definitions: [(i32, &str, f32, EffectRenderer); 38] = [
            (0, "none", 0.0, none),
            (2, "trailFade", 400.0, trail_fade),
            (3, "unitSpawn", 30.0, unit_spawn),
            (13, "lightning", 10.0, lightning),
            (34, "spawn", 30.0, spawn),
            (70, "healWaveDynamic", 22.0, heal_wave_dynamic),
            (71, "healWave", 22.0, heal_wave),
            (72, "heal", 11.0, heal),
            (74, "shieldWave", 22.0, shield_wave),
            (75, "shieldApply", 11.0, shield_apply),
            (77, "hitBulletSmall", 14.0, hit_bullet_small),
            (78, "hitBulletColor", 14.0, hit_bullet_color),
            (79, "hitSquaresColor", 14.0, hit_squares_color),
            (80, "squareWaveEffect", 14.0, square_wave_effect),
            (82, "hitBulletBig", 13.0, hit_bullet_big),
            (83, "hitFlameSmall", 14.0, hit_flame_small),
            (88, "hitLancer", 12.0, hit_lancer),
            (100, "despawn", 12.0, despawn),
            (114, "absorb", 12.0, absorb),
            (120, "fireHit", 35.0, fire_hit),
            (125, "drillSteam", 220.0, drill_steam),
            (128, "vapor", 110.0, vapor),
            (129, "vaporSmall", 50.0, vapor_small),
            (155, "shootSmall", 8.0, shoot_small),
            (156, "shootSmallColor", 8.0, shoot_small_color),
            (157, "shootHeal", 8.0, shoot_heal),
            (159, "shootSmallSmoke", 20.0, shoot_small_smoke),
            (160, "shootBig", 9.0, shoot_big),
            (187, "shootSmallFlame", 32.0, shoot_small_flame),
            (201, "lancerLaserCharge", 38.0, lancer_laser_charge),
            (
                202,
                "lancerLaserChargeBegin",
                60.0,
                lancer_laser_charge_begin,
            ),
            (204, "sparkShoot", 12.0, spark_shoot),
            (216, "pulverize", 40.0, pulverize),
            (217, "pulverizeRed", 40.0, pulverize_red),
            (218, "pulverizeSmall", 30.0, pulverize_small),
            (224, "smeltsmoke", 15.0, smeltsmoke),
            (226, "formsmoke", 40.0, formsmoke),
            (257, "shieldBreak", 40.0, shield_break),
        ];
        for (id, name, lifetime, renderer) in definitions {
            let mut effect = Effect::new(
                name,
                lifetime,
                if id == 187 { 80.0 } else { 50.0 },
                renderer,
            );
            if id == 0 {
                effect.clip = 0.0;
                effect.is_none = true;
            }
            if id == 80 {
                effect.clip = 40.0;
            }
            if id == 13 {
                effect.clip = 500.0;
            }
            if id == 125 {
                effect.start_delay = 30.0;
            }
            if id == 187 {
                effect.follow_parent = false;
            }
            system.register_at(id, effect);
        }
        block::load(system);
        data::load(system);
        ambient::load(system);
        combat::load(system);
        explosion::load(system);
        heavy::load(system);
        firing::load(system);
        movement::load(system);
        naval::load(system);
        positional::load(system);
        projectile::load(system);
        production::load(system);
        resources::load(system);
        unit::load(system);
        weapon::load(system);
        system.reserve_ids(Self::BUILTIN_COUNT);
        *system.logic_fx.borrow_mut() = crate::logic::LogicFx::from_effects(system);
    }
}

fn none(_: &mut EffectContainer, _: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {}
fn unit_spawn(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(reference) = e.data::<crate::ctype::ContentRef>()
        .filter(|reference| reference.key().content_type == crate::ctype::ContentType::Unit) else {
        return;
    };
    let unit = e.units.resolve_unit_type(reference);
    let region = unit
        .full_icon
        .as_ref()
        .expect("UnitType icons loaded before effect drawing");
    let scale = (1.0 + e.fout() * 2.0) * region.scale;
    d.color.a = e.fout();
    d.mix = Color {
        a: e.fin(),
        ..Color::WHITE
    };
    d.sprite(
        &region.name,
        e.x,
        e.y,
        region.width * region.scale,
        region.height * region.scale,
        180.0,
    );
    d.reset();
    d.color.a = e.fin();
    d.sprite(
        &region.name,
        e.x,
        e.y,
        region.width * scale,
        region.height * scale,
        e.rotation - 90.0,
    );
}
fn spawn(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.stroke = 2.0 * e.fout();
    d.color = Pal::ACCENT;
    outline_poly(d, e.x, e.y, 4, 5.0 + e.fin() * 12.0, 0.0);
}
fn heal_wave_dynamic(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::HEAL;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 4.0 + e.finpow() * e.rotation);
}
fn heal_wave(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::HEAL;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 4.0 + e.finpow() * 60.0);
}
fn heal(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::HEAL;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 2.0 + e.finpow() * 7.0);
}
fn shield_wave(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color { a: 0.7, ..e.color };
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 4.0 + e.finpow() * 60.0);
}
fn shield_apply(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color { a: 0.7, ..e.color };
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 2.0 + e.finpow() * 7.0);
}
fn absorb(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::ACCENT;
    d.stroke = 2.0 * e.fout();
    ring(d, e.x, e.y, 5.0 * e.fout());
}
fn shield_break(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    use crate::entities::abilities::ShieldEffectData;
    use crate::entities::effect::BlockEffectData;
    use crate::world::blocks::defense::runtime::DefenseBlock;
    d.color = e.color;
    d.stroke = 3.0 * e.fout();
    let projector = e.data::<BlockEffectData>().and_then(|data| {
        let definition = e.world.defense.blocks.get(&data.block.object_id())?;
        match &*definition.borrow() {
            DefenseBlock::Force(projector) => Some((projector.sides, projector.shield_rotation)),
            _ => None,
        }
    });
    let (sides, rotation) = if let Some(projector) = projector {
        projector
    } else if let Some(ShieldEffectData::ForceField { sides, rotation }) =
        e.data::<ShieldEffectData>()
    {
        (*sides, *rotation)
    } else {
        (6, 6.0)
    };
    outline_poly(d, e.x, e.y, sides, e.rotation + e.fin(), rotation);
}
fn fire_hit(e: &mut EffectContainer, draw: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    draw.color = lerp(Pal::LIGHT_FLAME, Pal::DARK_FLAME, e.fin());
    Angles::rand_len_vectors(e.id as i64, 3, 2.0 + e.fin() * 10.0, |x, y| {
        circle(draw, e.x + x, e.y + y, 0.2 + e.fout() * 1.6)
    });
    draw.color = Color::WHITE;
}
fn lancer_laser_charge(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    draw.color = Pal::LANCER_LASER;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        14,
        1.0 + 20.0 * e.fout(),
        e.rotation,
        120.0,
        |x, y| {
            line_angle(
                draw,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                e.fslope() * 3.0 + 1.0,
            )
        },
    );
}
fn lancer_laser_charge_begin(
    e: &mut EffectContainer,
    draw: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let margin = 1.0 - ((e.fin() - 0.9) / (1.0 - 0.9)).clamp(0.0, 1.0);
    let fin = margin.min(e.fin());
    draw.color = Pal::LANCER_LASER;
    circle(draw, e.x, e.y, fin * 3.0);
    draw.color = Color::WHITE;
    circle(draw, e.x, e.y, fin * 2.0);
}
fn lightning(e: &mut EffectContainer, draw: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(lines) = e.data::<Vec<Vec2>>() else {
        return;
    };
    draw.stroke = 3.0 * e.fout();
    draw.color = lerp(e.color, Color::WHITE, e.fin());
    for pair in lines.windows(2) {
        crate::entities::effect::lines::line(
            draw, pair[0].x, pair[0].y, pair[1].x, pair[1].y, false,
        );
    }
    for point in lines {
        circle(draw, point.x, point.y, draw.stroke / 2.0);
    }
}
fn trail_fade(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(data) = e.data.clone() else {
        return;
    };
    let Some(trail) = data.downcast_ref::<RefCell<Trail>>() else {
        return;
    };
    let mut trail = trail.borrow_mut();
    e.lifetime = trail.length as f32 * 1.4;
    if !e.paused {
        trail.shorten(e.delta);
    }
    trail.draw_cap(d, e.color, e.rotation);
    trail.draw(d, e.color, e.rotation);
}
fn hit_bullet_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    hit_bullet(e, d, l, s, Pal::LIGHT_ORANGE);
}
fn hit_bullet_color(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    hit_bullet(e, d, l, s, e.color);
}
fn hit_bullet(
    e: &EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
    color: Color,
) {
    d.color = lerp(Color::WHITE, color, e.fin());
    e.scaled(7.0, |sub| {
        d.stroke = 0.5 + sub.fout();
        ring(d, e.x, e.y, sub.fin() * 5.0);
    });
    d.stroke = 0.5 + e.fout();
    Angles::rand_len_vectors(e.id as i64, 5, e.fin() * 15.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 3.0 + 1.0,
        )
    });
    l.add(s, e.x, e.y, 20.0, color, 0.6 * e.fout());
}
fn hit_squares_color(
    e: &mut EffectContainer,
    d: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    e.scaled(7.0, |scaled| {
        d.stroke = 0.5 + scaled.fout();
        ring(d, e.x, e.y, scaled.fin() * 5.0);
    });
    d.stroke = 0.5 + e.fout();
    Angles::rand_len_vectors(e.id as i64, 5, e.fin() * 17.0, |x, y| {
        let angle = Mathf::angle(x, y);
        let radius = e.fout() * 3.2;
        let cos = Mathf::cos_deg(angle);
        let sin = Mathf::sin_deg(angle);
        d.quad(
            [
                [-radius, -radius],
                [radius, -radius],
                [radius, radius],
                [-radius, radius],
            ]
            .map(|[dx, dy]| [e.x + x + dx * cos - dy * sin, e.y + y + dx * sin + dy * cos]),
        );
    });
    lights.add(lighting, e.x, e.y, 20.0, e.color, 0.6 * e.fout());
}
fn square_wave_effect(
    e: &mut EffectContainer,
    d: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    let mut rand = Rand::new(e.id as i64);
    d.color = lerp(Color::WHITE, e.color, rand.random(0.8, 1.5) * e.fin());
    d.stroke = rand.random(0.4, 0.8) + e.fout() * 2.0;
    let rot = rand.random(45.0, 180.0) * e.fin();
    let rotation = if rand.random_int(0, 1) as f32 > 0.5 {
        rot
    } else {
        -rot
    };
    let radius = e.fin() * rand.random(4.0, 11.0) + 4.0;
    let angle = e.rotation + rand.random_max(360.0) + rotation;
    let cos = Mathf::cos_deg(angle);
    let sin = Mathf::sin_deg(angle);
    let points = [
        [-radius, -radius],
        [radius, -radius],
        [radius, radius],
        [-radius, radius],
    ]
    .map(|[dx, dy]| [e.x + dx * cos - dy * sin, e.y + dx * sin + dy * cos]);
    d.push(crate::graphics::draw::Primitive::Polyline {
        points: points.to_vec(),
        stroke: d.stroke,
        closed: true,
    });
    lights.add(lighting, e.x, e.y, 23.0, e.color, e.fout() * 0.7);
}
fn hit_bullet_big(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Pal::LIGHT_ORANGE, e.fin());
    d.stroke = 0.5 + e.fout() * 1.5;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        8,
        e.finpow() * 30.0,
        e.rotation,
        50.0,
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                e.fout() * 4.0 + 1.5,
            )
        },
    );
}
fn hit_flame_small(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::LIGHT_FLAME, Pal::DARK_FLAME, e.fin());
    d.stroke = 0.5 + e.fout();
    Angles::rand_len_vectors_angle(
        e.id as i64,
        2,
        1.0 + e.fin() * 15.0,
        e.rotation,
        50.0,
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                e.fout() * 3.0 + 1.0,
            )
        },
    );
}
fn hit_lancer(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color::WHITE;
    d.stroke = e.fout() * 1.5;
    Angles::rand_len_vectors(e.id as i64, 8, e.finpow() * 17.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 4.0 + 1.0,
        )
    });
}
fn despawn(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::LIGHTER_ORANGE, Color::GRAY, e.fin());
    d.stroke = e.fout();
    Angles::rand_len_vectors_angle(e.id as i64, 7, e.fin() * 7.0, e.rotation, 40.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 2.0 + 1.0,
        )
    });
}
fn drill_steam(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let length = 3.0 + e.finpow() * 20.0;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..13 {
        v.trns(rand.random_max(360.0), rand.random_max(length));
        let size = rand.random(1.3, 3.7);
        e.scaled(e.lifetime * rand.random(0.5, 1.0), |sub| {
            d.color = Color {
                a: sub.fslope() * 0.93,
                ..Color::GRAY
            };
            circle(d, e.x + v.x, e.y + v.y, size + sub.fslope() * 1.2);
        });
    }
}
fn vapor(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: e.fout(),
        ..e.color
    };
    Angles::rand_len_vectors(e.id as i64, 3, 2.0 + e.finpow() * 11.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.6 + e.fin() * 5.0)
    });
}
fn vapor_small(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: e.fout(),
        ..e.color
    };
    Angles::rand_len_vectors(e.id as i64, 4, 2.0 + e.finpow() * 5.0, |x, y| {
        circle(d, e.x + x, e.y + y, 1.0 + e.fin() * 4.0)
    });
}
fn shoot_small(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::LIGHTER_ORANGE, Pal::LIGHT_ORANGE, e.fin());
    shoot_tri(e, d, 1.0 + 5.0 * e.fout(), 15.0, 3.0);
}
fn shoot_small_color(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(e.color, Color::GRAY, e.fin());
    shoot_tri(e, d, 1.0 + 5.0 * e.fout(), 15.0, 3.0);
}
fn shoot_heal(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::HEAL;
    shoot_tri(e, d, 1.0 + 5.0 * e.fout(), 17.0, 4.0);
}
fn shoot_big(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::LIGHTER_ORANGE, Pal::LIGHT_ORANGE, e.fin());
    shoot_tri(e, d, 1.2 + 7.0 * e.fout(), 25.0, 4.0);
}
fn shoot_tri(e: &EffectContainer, d: &mut DrawList, width: f32, front: f32, back: f32) {
    Drawf::tri(d, e.x, e.y, width, front * e.fout(), e.rotation);
    Drawf::tri(d, e.x, e.y, width, back * e.fout(), e.rotation + 180.0);
}
fn shoot_small_smoke(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = three_colors(Pal::LIGHTER_ORANGE, Color::LIGHT_GRAY, Color::GRAY, e.fin());
    Angles::rand_len_vectors_angle(
        e.id as i64,
        5,
        e.finpow() * 6.0,
        e.rotation,
        20.0,
        |x, y| circle(d, e.x + x, e.y + y, e.fout() * 1.5),
    );
}
fn shoot_small_flame(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = three_colors(Pal::LIGHT_FLAME, Pal::DARK_FLAME, Color::GRAY, e.fin());
    Angles::rand_len_vectors_angle(
        e.id as i64,
        12,
        e.finpow() * 60.0,
        e.rotation,
        10.0,
        |x, y| circle(d, e.x + x, e.y + y, 0.65 + e.fout() * 1.5),
    );
}
fn spark_shoot(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    d.stroke = e.fout() * 1.2 + 0.6;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        7,
        25.0 * e.finpow(),
        e.rotation,
        3.0,
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                e.fslope() * 5.0 + 0.5,
            )
        },
    );
}
fn pulverize(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::STONE_GRAY;
    particles_square(e, d, 5, 3.0 + e.fin() * 8.0, e.fout() * 2.0 + 0.5);
}
fn pulverize_red(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::RED_DUST, Pal::STONE_GRAY, e.fin());
    particles_square(e, d, 5, 3.0 + e.fin() * 8.0, e.fout() * 2.0 + 0.5);
}
fn pulverize_small(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::STONE_GRAY;
    particles_square(e, d, 3, e.fin() * 5.0, e.fout() + 0.5);
}
fn smeltsmoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    particles_square(e, d, 6, 4.0 + e.fin() * 5.0, 0.5 + e.fout() * 2.0);
}
fn formsmoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::PLASTIC_SMOKE, Color::LIGHT_GRAY, e.fin());
    particles_square(e, d, 6, 5.0 + e.fin() * 8.0, 0.2 + e.fout() * 2.0);
}
fn particles_square(e: &EffectContainer, d: &mut DrawList, count: i32, length: f32, radius: f32) {
    Angles::rand_len_vectors(e.id as i64, count, length, |x, y| {
        square(d, e.x + x, e.y + y, radius, 45.0)
    });
}
fn lerp(mut a: Color, b: Color, t: f32) -> Color {
    a.lerp(b, t);
    a
}
fn three_colors(a: Color, b: Color, c: Color, t: f32) -> Color {
    if t < 0.5 {
        lerp(a, b, t * 2.0)
    } else {
        lerp(b, c, t * 2.0 - 1.0)
    }
}
fn circle(d: &mut DrawList, x: f32, y: f32, radius: f32) {
    d.sprite("circle", x, y, radius * 2.0, radius * 2.0, 0.0);
}
fn square(d: &mut DrawList, x: f32, y: f32, radius: f32, rotation: f32) {
    let c = Mathf::cos_deg(rotation);
    let s = Mathf::sin_deg(rotation);
    d.quad(
        [
            [-radius, -radius],
            [radius, -radius],
            [radius, radius],
            [-radius, radius],
        ]
        .map(|[px, py]| [x + px * c - py * s, y + px * s + py * c]),
    );
}
fn line_angle(d: &mut DrawList, x: f32, y: f32, angle: f32, length: f32) {
    crate::entities::effect::lines::line_angle(d, x, y, angle, length, true);
}
fn ring(d: &mut DrawList, x: f32, y: f32, radius: f32) {
    let count = 11 + (radius * 0.4) as i32;
    outline_poly(d, x, y, count, radius, 0.0);
}
fn outline_poly(d: &mut DrawList, x: f32, y: f32, count: i32, radius: f32, rotation: f32) {
    let step = 360.0 / count as f32;
    let half = d.stroke / 2.0 / Mathf::cos_deg(step / 2.0);
    for i in 0..count {
        let a = step * i as f32 + rotation;
        let c = Mathf::cos_deg(a);
        let s = Mathf::sin_deg(a);
        let c2 = Mathf::cos_deg(a + step);
        let s2 = Mathf::sin_deg(a + step);
        d.quad([
            [x + (radius - half) * c, y + (radius - half) * s],
            [x + (radius - half) * c2, y + (radius - half) * s2],
            [x + (radius + half) * c2, y + (radius + half) * s2],
            [x + (radius + half) * c, y + (radius + half) * s],
        ]);
    }
}
