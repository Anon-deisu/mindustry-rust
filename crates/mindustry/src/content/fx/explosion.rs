// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{arc::math::Interp, graphics::Layer};

pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, f32, EffectRenderer); 6] = [
        (148, "explosion", 30.0, 50.0, explosion),
        (149, "dynamicExplosion", 30.0, 500.0, dynamic_explosion),
        (150, "reactorExplosion", 30.0, 500.0, reactor_explosion),
        (
            151,
            "impactReactorExplosion",
            30.0,
            500.0,
            impact_reactor_explosion,
        ),
        (
            152,
            "blockExplosionSmoke",
            30.0,
            50.0,
            block_explosion_smoke,
        ),
        (207, "reactorsmoke", 17.0, 50.0, reactor_smoke),
    ];
    for (id, name, lifetime, clip, renderer) in definitions {
        system.register_at(id, Effect::new(name, lifetime, clip, renderer));
    }
}

fn explosion(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    e.scaled(7.0, |i| {
        d.stroke = 3.0 * i.fout();
        ring(d, e.x, e.y, 3.0 + i.fin() * 10.0);
    });
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 6, 2.0 + 19.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 3.0 + 0.5);
        circle(d, e.x + x / 2.0, e.y + y / 2.0, e.fout());
    });
    d.color = three_colors(Pal::LIGHTER_ORANGE, Pal::LIGHT_ORANGE, Color::GRAY, e.fin());
    d.stroke = 1.5 * e.fout();
    Angles::rand_len_vectors(
        e.id.wrapping_add(1) as i64,
        8,
        1.0 + 23.0 * e.finpow(),
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                1.0 + e.fout() * 3.0,
            );
        },
    );
}

fn dynamic_explosion(
    b: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    let intensity = b.rotation;
    let base_lifetime = 26.0 + intensity * 15.0;
    b.lifetime = 43.0 + intensity * 35.0;
    d.color = Color {
        a: 0.9,
        ..Color::GRAY
    };
    for i in 0..4 {
        let mut rand = Rand::new(b.id.wrapping_mul(2).wrapping_add(i) as i64);
        let length_scale = rand.random(0.4, 1.0);
        b.scaled(b.lifetime * length_scale, |e| {
            Angles::rand_len_particles(
                e.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(e.fin()),
                (3.0 * intensity) as i32,
                14.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(e.fout()) * rand.random(0.5, 1.0);
                    circle(d, e.x + x, e.y + y, fout * ((2.0 + intensity) * 1.8));
                },
            );
        });
    }
    b.scaled(base_lifetime, |e| {
        e.scaled(5.0 + intensity * 2.5, |i| {
            d.stroke = (3.1 + intensity / 5.0) * i.fout();
            ring(d, e.x, e.y, (3.0 + i.fin() * 14.0) * intensity);
            l.add(
                s,
                e.x,
                e.y,
                i.fin() * 14.0 * 2.0 * intensity,
                Color::WHITE,
                0.9 * e.fout(),
            );
        });
        d.color = three_colors(Pal::LIGHTER_ORANGE, Pal::LIGHT_ORANGE, Color::GRAY, e.fin());
        d.stroke = (1.7 * e.fout()) * (1.0 + (intensity - 1.0) / 2.0);
        d.z = Layer::EFFECT + 0.001;
        Angles::rand_len_particles(
            e.id.wrapping_add(1) as i64,
            e.finpow() + 0.001,
            (9.0 * intensity) as i32,
            40.0 * intensity,
            |x, y, _, out| {
                line_angle(
                    d,
                    e.x + x,
                    e.y + y,
                    Mathf::angle(x, y),
                    1.0 + out * 4.0 * (3.0 + intensity),
                );
                l.add(
                    s,
                    e.x + x,
                    e.y + y,
                    (out * 4.0 * (3.0 + intensity)) * 3.5,
                    d.color,
                    0.8,
                );
            },
        );
    });
}

fn reactor_explosion(
    b: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    let intensity = 6.8;
    let base_lifetime = 25.0 + intensity * 11.0;
    b.lifetime = 50.0 + intensity * 65.0;
    d.color = Color {
        a: 0.7,
        ..Pal::REACTOR_PURPLE2
    };
    for i in 0..4 {
        let mut rand = Rand::new(b.id.wrapping_mul(2).wrapping_add(i) as i64);
        let length_scale = rand.random(0.4, 1.0);
        b.scaled(b.lifetime * length_scale, |e| {
            Angles::rand_len_particles(
                e.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(e.fin()),
                (2.9 * intensity) as i32,
                22.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(e.fout()) * rand.random(0.5, 1.0);
                    let radius = fout * ((2.0 + intensity) * 2.35);
                    circle(d, e.x + x, e.y + y, radius);
                    l.add(s, e.x + x, e.y + y, radius * 2.5, Pal::REACTOR_PURPLE, 0.5);
                },
            );
        });
    }
    b.scaled(base_lifetime, |e| {
        d.color = Color::WHITE;
        e.scaled(5.0 + intensity * 2.0, |i| {
            d.stroke = (3.1 + intensity / 5.0) * i.fout();
            ring(d, e.x, e.y, (3.0 + i.fin() * 14.0) * intensity);
            l.add(
                s,
                e.x,
                e.y,
                i.fin() * 14.0 * 2.0 * intensity,
                Color::WHITE,
                0.9 * e.fout(),
            );
        });
        d.color = lerp(Pal::LIGHTER_ORANGE, Pal::REACTOR_PURPLE, e.fin());
        d.stroke = 2.0 * e.fout();
        d.z = Layer::EFFECT + 0.001;
        Angles::rand_len_particles(
            e.id.wrapping_add(1) as i64,
            e.finpow() + 0.001,
            (8.0 * intensity) as i32,
            28.0 * intensity,
            |x, y, _, out| {
                line_angle(
                    d,
                    e.x + x,
                    e.y + y,
                    Mathf::angle(x, y),
                    1.0 + out * 4.0 * (4.0 + intensity),
                );
                l.add(
                    s,
                    e.x + x,
                    e.y + y,
                    (out * 4.0 * (3.0 + intensity)) * 3.5,
                    d.color,
                    0.8,
                );
            },
        );
    });
}

fn impact_reactor_explosion(
    b: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    let intensity = 8.0;
    let base_lifetime = 25.0 + intensity * 15.0;
    b.lifetime = 50.0 + intensity * 64.0;
    d.color = Color {
        a: 0.8,
        ..Pal::LIGHTER_ORANGE
    };
    for i in 0..5 {
        let mut rand = Rand::new(b.id.wrapping_mul(2).wrapping_add(i) as i64);
        let length_scale = rand.random(0.25, 1.0);
        b.scaled(b.lifetime * length_scale, |e| {
            Angles::rand_len_particles(
                e.id.wrapping_add(i).wrapping_sub(1) as i64,
                Interp::POW10_OUT.apply(e.fin()),
                (2.8 * intensity) as i32,
                25.0 * intensity,
                |x, y, _, _| {
                    let fout = Interp::POW5_OUT.apply(e.fout()) * rand.random(0.5, 1.0);
                    let radius = fout * ((2.0 + intensity) * 2.35);
                    circle(d, e.x + x, e.y + y, radius);
                    l.add(s, e.x + x, e.y + y, radius * 2.6, Pal::LIGHTER_ORANGE, 0.7);
                },
            );
        });
    }
    b.scaled(base_lifetime, |e| {
        d.color = Color::WHITE;
        e.scaled(5.0 + intensity * 2.0, |i| {
            d.stroke = (3.1 + intensity / 5.0) * i.fout();
            ring(d, e.x, e.y, (3.0 + i.fin() * 14.0) * intensity);
            l.add(
                s,
                e.x,
                e.y,
                i.fin() * 14.0 * 2.0 * intensity,
                Color::WHITE,
                0.9 * e.fout(),
            );
        });
        d.color = lerp(Color::WHITE, Pal::LIGHTER_ORANGE, e.fin());
        d.stroke = 2.0 * e.fout();
        d.z = Layer::EFFECT + 0.001;
        Angles::rand_len_particles(
            e.id.wrapping_add(1) as i64,
            e.finpow() + 0.001,
            (8.0 * intensity) as i32,
            30.0 * intensity,
            |x, y, _, out| {
                line_angle(
                    d,
                    e.x + x,
                    e.y + y,
                    Mathf::angle(x, y),
                    1.0 + out * 4.0 * (4.0 + intensity),
                );
                l.add(
                    s,
                    e.x + x,
                    e.y + y,
                    (out * 4.0 * (3.0 + intensity)) * 3.5,
                    d.color,
                    0.8,
                );
            },
        );
    });
}

fn block_explosion_smoke(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 6, 4.0 + 30.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 3.0);
        circle(d, e.x + x / 2.0, e.y + y / 2.0, e.fout());
    });
}

fn reactor_smoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    Angles::rand_len_vectors(e.id as i64, 4, e.fin() * 8.0, |x, y| {
        let size = 1.0 + e.fout() * 5.0;
        d.color = lerp(Color::LIGHT_GRAY, Color::GRAY, e.fin());
        circle(d, e.x + x, e.y + y, size / 2.0);
    });
}
