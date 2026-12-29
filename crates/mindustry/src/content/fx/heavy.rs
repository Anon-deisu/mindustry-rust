// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{arc::math::Interp, graphics::Layer};

pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, f32, EffectRenderer); 19] = [
        (46, "sparkExplosion", 30.0, 160.0, spark_explosion),
        (47, "titanExplosion", 30.0, 160.0, titan_explosion),
        (
            48,
            "titanExplosionLarge",
            45.0,
            220.0,
            titan_explosion_large,
        ),
        (
            49,
            "titanExplosionSmall",
            22.0,
            120.0,
            titan_explosion_small,
        ),
        (50, "titanExplosionFrag", 20.0, 50.0, titan_explosion_frag),
        (51, "titanSmoke", 300.0, 300.0, titan_smoke),
        (52, "titanSmokeLarge", 400.0, 400.0, titan_smoke_large),
        (53, "titanSmokeSmall", 200.0, 200.0, titan_smoke_small),
        (54, "coreExplosion", 55.0, 240.0, core_explosion),
        (55, "smokeAoeCloud", 180.0, 250.0, smoke_aoe_cloud),
        (56, "missileTrailSmoke", 180.0, 300.0, missile_trail_smoke),
        (
            57,
            "missileTrailSmokeSmall",
            120.0,
            200.0,
            missile_trail_smoke_small,
        ),
        (58, "neoplasmSplat", 400.0, 300.0, neoplasm_splat),
        (59, "scatheExplosion", 60.0, 160.0, scathe_explosion),
        (
            60,
            "scatheExplosionSmall",
            40.0,
            160.0,
            scathe_explosion_small,
        ),
        (61, "scatheLight", 60.0, 160.0, scathe_light),
        (62, "scatheLightSmall", 60.0, 160.0, scathe_light_small),
        (63, "titanLightSmall", 40.0, 100.0, titan_light_small),
        (64, "scatheSlash", 40.0, 160.0, scathe_slash),
    ];
    for (id, name, lifetime, clip, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, clip, renderer);
        match id {
            56 | 57 => effect.layer = Layer::BULLET - 1.0,
            58 => effect.layer = Layer::BULLET - 2.0,
            61 | 62 | 63 => effect.layer = Layer::BULLET + 2.0,
            _ => {}
        }
        system.register_at(id, effect);
    }
}

fn spark_explosion(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout() * 3.0;
    let radius = 6.0 + e.finpow() * e.rotation;
    ring(d, e.x, e.y, radius);
    let mut rand = Rand::new(e.id as i64);
    for _ in 0..16 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        let length = e.foutpow() * e.rotation * 0.8 * rand.random(1.0, 0.6) + 2.0;
        let offset = e.finpow() * e.rotation * 1.2 * len_rand + 6.0;
        line_angle_offset(d, e.x, e.y, angle, length, offset);
    }
}

fn titan_explosion(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout() * 3.0;
    let radius = 6.0 + e.finpow() * 60.0;
    ring(d, e.x, e.y, radius);
    let mut rand = Rand::new(e.id as i64);
    for _ in 0..16 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        let length = e.foutpow() * 50.0 * rand.random(1.0, 0.6) + 2.0;
        let offset = e.finpow() * 70.0 * len_rand + 6.0;
        line_angle_offset(d, e.x, e.y, angle, length, offset);
    }
}

fn titan_explosion_large(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    d.stroke = e.fout() * 3.0;
    let radius = 6.0 + e.finpow() * 110.0;
    ring(d, e.x, e.y, radius);
    let mut rand = Rand::new(e.id as i64);
    for _ in 0..21 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        let length = e.foutpow() * 50.0 * rand.random(1.0, 0.6) + 2.0;
        let offset = e.finpow() * 100.0 * len_rand + 6.0;
        line_angle_offset(d, e.x, e.y, angle, length, offset);
    }
}

fn titan_explosion_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    d.stroke = e.fout() * 3.0;
    let radius = 6.0 + e.finpow() * 45.0;
    ring(d, e.x, e.y, radius);
    let mut rand = Rand::new(e.id as i64);
    for _ in 0..12 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        let length = e.foutpow() * 50.0 * rand.random(1.0, 0.6) + 2.0;
        let offset = e.finpow() * 50.0 * len_rand + 6.0;
        line_angle_offset(d, e.x, e.y, angle, length, offset);
    }
}

fn titan_explosion_frag(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    d.stroke = e.fout() * 2.0;
    let radius = 6.0 + e.finpow() * 20.0;
    ring(d, e.x, e.y, radius);
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..8 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        v.trns(angle, radius);
        for sign in [-1.0, 1.0] {
            Drawf::tri(
                d,
                e.x + v.x,
                e.y + v.y,
                e.foutpow() * 15.0,
                e.fout() * 20.0 * len_rand + 6.0,
                angle + 90.0 + sign * 90.0,
            );
        }
    }
}

fn scathe_explosion(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    d.stroke = e.fout() * 5.0;
    let radius = 6.0 + e.finpow() * 60.0;
    ring(d, e.x, e.y, radius);
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..16 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        v.trns(angle, radius);
        for sign in [-1.0, 1.0] {
            Drawf::tri(
                d,
                e.x + v.x,
                e.y + v.y,
                e.foutpow() * 40.0,
                e.fout() * 30.0 * len_rand + 6.0,
                angle + 90.0 + sign * 90.0,
            );
        }
    }
}

fn scathe_explosion_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    d.stroke = e.fout() * 4.0;
    let radius = 6.0 + e.finpow() * 40.0;
    ring(d, e.x, e.y, radius);
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..16 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        v.trns(angle, radius);
        for sign in [-1.0, 1.0] {
            Drawf::tri(
                d,
                e.x + v.x,
                e.y + v.y,
                e.foutpow() * 30.0,
                e.fout() * 25.0 * len_rand + 6.0,
                angle + 90.0 + sign * 90.0,
            );
        }
    }
}

fn titan_smoke(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    let intensity = 3.0;
    d.color = Color { a: 0.7, ..e.color };
    for i in 0..4 {
        let mut rand = Rand::new(e.id.wrapping_mul(2).wrapping_add(i) as i64);
        let len_scale = rand.random(0.5, 1.0);
        e.scaled(e.lifetime * len_scale, |b| {
            Angles::rand_len_particles(
                b.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(b.fin()),
                (2.9 * intensity) as i32,
                22.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(b.fout()) * rand.random(0.5, 1.0);
                    let radius = fout * ((2.0 + intensity) * 2.35);
                    circle(d, b.x + x, b.y + y, radius);
                    l.add(s, b.x + x, b.y + y, radius * 2.5, e.color, 0.5);
                },
            );
        });
    }
}

fn titan_smoke_large(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    let intensity = 4.0;
    d.color = Color { a: 0.65, ..e.color };
    for i in 0..4 {
        let mut rand = Rand::new(e.id.wrapping_mul(2).wrapping_add(i) as i64);
        let len_scale = rand.random(0.5, 1.0);
        e.scaled(e.lifetime * len_scale, |b| {
            Angles::rand_len_particles(
                b.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(b.fin()),
                (2.9 * intensity) as i32,
                26.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(b.fout()) * rand.random(0.5, 1.0);
                    let radius = fout * ((2.0 + intensity) * 2.35);
                    circle(d, b.x + x, b.y + y, radius);
                    l.add(s, b.x + x, b.y + y, radius * 2.5, e.color, 0.5);
                },
            );
        });
    }
}

fn titan_smoke_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    let intensity = 2.5;
    d.color = Color { a: 0.7, ..e.color };
    for i in 0..4 {
        let mut rand = Rand::new(e.id.wrapping_mul(2).wrapping_add(i) as i64);
        let len_scale = rand.random(0.5, 1.0);
        e.scaled(e.lifetime * len_scale, |b| {
            Angles::rand_len_particles(
                b.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(b.fin()),
                (2.9 * intensity) as i32,
                18.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(b.fout()) * rand.random(0.5, 1.0);
                    let radius = fout * ((2.0 + intensity) * 2.35);
                    circle(d, b.x + x, b.y + y, radius);
                    l.add(s, b.x + x, b.y + y, radius * 2.5, e.color, 0.5);
                },
            );
        });
    }
}

fn missile_trail_smoke(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    let intensity = 2.0;
    d.color = Color { a: 0.7, ..e.color };
    for i in 0..4 {
        let mut rand = Rand::new(e.id.wrapping_mul(2).wrapping_add(i) as i64);
        let len_scale = rand.random(0.5, 1.0);
        e.scaled(e.lifetime * len_scale, |b| {
            Angles::rand_len_particles(
                b.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(b.fin()),
                (2.9 * intensity) as i32,
                13.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(b.fout()) * rand.random(0.5, 1.0);
                    let radius = fout * ((2.0 + intensity) * 2.35);
                    circle(d, b.x + x, b.y + y, radius);
                    l.add(s, b.x + x, b.y + y, radius * 2.5, e.color, 0.5);
                },
            );
        });
    }
}

fn missile_trail_smoke_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    let intensity = 1.3;
    d.color = Color { a: 0.7, ..e.color };
    for i in 0..3 {
        let mut rand = Rand::new(e.id.wrapping_mul(2).wrapping_add(i) as i64);
        let len_scale = rand.random(0.5, 1.0);
        e.scaled(e.lifetime * len_scale, |b| {
            Angles::rand_len_particles(
                b.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(b.fin()),
                (2.9 * intensity) as i32,
                13.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(b.fout()) * rand.random(0.5, 1.0);
                    let radius = fout * ((2.0 + intensity) * 2.35);
                    circle(d, b.x + x, b.y + y, radius);
                    l.add(s, b.x + x, b.y + y, radius * 2.5, e.color, 0.5);
                },
            );
        });
    }
}

fn neoplasm_splat(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    let intensity = 3.0;
    d.color = Color {
        a: 1.0,
        ..Pal::NEOPLASM1
    };
    for i in 0..4 {
        let mut rand = Rand::new(e.id.wrapping_mul(2).wrapping_add(i) as i64);
        let len_scale = rand.random(0.5, 1.0);
        e.scaled(e.lifetime * len_scale, |b| {
            Angles::rand_len_particles(
                b.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(b.fin()),
                (5.0 * intensity) as i32,
                22.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(b.fout()) * rand.random(0.5, 1.0);
                    let radius = fout * ((2.0 + intensity) * 1.35);
                    circle(d, b.x + x, b.y + y, radius);
                    l.add(s, b.x + x, b.y + y, radius * 2.5, e.color, 0.5);
                },
            );
        });
    }
}

fn scathe_light(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let radius = 6.0 + e.finpow() * 60.0;
    d.color = Color {
        a: e.foutpow(),
        ..e.color
    };
    circle(d, e.x, e.y, radius);
}

fn scathe_light_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let radius = 6.0 + e.finpow() * 40.0;
    d.color = Color {
        a: e.foutpow(),
        ..e.color
    };
    circle(d, e.x, e.y, radius);
}

fn titan_light_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let radius = 6.0 + e.finpow() * 20.0;
    d.color = Color {
        a: e.foutpow(),
        ..e.color
    };
    circle(d, e.x, e.y, radius);
}

fn scathe_slash(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    for sign in [-1.0, 1.0] {
        Drawf::tri(
            d,
            e.x,
            e.y,
            e.fout() * 25.0,
            e.foutpow() * 66.0 + 6.0,
            e.rotation + sign * 90.0,
        );
    }
}

fn smoke_aoe_cloud(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color { a: 0.65, ..e.color };
    Angles::rand_len_vectors(e.id as i64, 80, 90.0, |x, y| {
        circle(
            d,
            e.x + x,
            e.y + y,
            6.0 * (e.fin() / 0.1).clamp(0.0, 1.0) * (e.fout() / 0.1).clamp(0.0, 1.0),
        )
    });
}

fn core_explosion(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout() * 4.0;
    let radius = 6.0 + e.finpow() * 120.0;
    ring(d, e.x, e.y, radius);
    d.stroke = e.fout() * 2.5;
    let mut rand = Rand::new(e.id as i64);
    for _ in 0..30 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        let length = e.foutpow() * 50.0 * rand.random(1.0, 0.6) + 2.0;
        let offset = e.finpow() * 100.0 * len_rand + 6.0;
        line_angle_offset(d, e.x, e.y, angle, length, offset);
    }
    d.stroke = e.fout() * 2.0;
    for _ in 0..30 {
        let angle = rand.random_max(360.0);
        let len_rand = rand.random(0.5, 1.0);
        let speed = rand.random(1.0, 0.6);
        let fin = e.finpow() / rand.random(0.3, 1.0);
        let fout = 1.0 - fin;
        if fin < 1.0 {
            d.stroke = fout * 2.0;
            line_angle_offset(
                d,
                e.x,
                e.y,
                angle,
                Interp::POW3_OUT.apply(fin) * 80.0 * speed + 2.0,
                fin * 100.0 * len_rand + 6.0,
            );
        }
    }
}
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java, lineAngle with offset.
fn line_angle_offset(d: &mut DrawList, x: f32, y: f32, angle: f32, length: f32, offset: f32) {
    let mut v = Vec2::ZERO;
    v.trns(angle, 1.0);
    crate::entities::effect::lines::line(
        d,
        x + v.x * offset,
        y + v.y * offset,
        x + v.x * (length + offset),
        y + v.y * (length + offset),
        true,
    );
}
