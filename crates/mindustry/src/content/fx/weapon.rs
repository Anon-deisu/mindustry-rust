// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{arc::math::Interp, graphics::Layer};

pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, f32, EffectRenderer); 5] = [
        (65, "dynamicSpikes", 40.0, 100.0, dynamic_spikes),
        (108, "artilleryTrail", 50.0, 50.0, artillery_trail),
        (164, "shootQuellPulse", 40.0, 50.0, shoot_quell_pulse),
        (165, "shootTitan", 10.0, 50.0, shoot_titan),
        (
            222,
            "artilleryTrailSmoke",
            50.0,
            50.0,
            artillery_trail_smoke,
        ),
    ];
    for (id, name, lifetime, clip, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, clip, renderer);
        if id == 108 {
            effect.layer = Layer::BULLET - 0.01;
        }
        system.register_at(id, effect);
    }
}

fn dynamic_spikes(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout() * 2.0;
    let circle_radius = 4.0 + e.finpow() * e.rotation;
    ring(d, e.x, e.y, circle_radius);
    for i in 0..4 {
        Drawf::tri(
            d,
            e.x,
            e.y,
            6.0,
            e.rotation * 1.5 * e.fout(),
            (i * 90) as f32,
        );
    }
    d.color = Color::WHITE;
    for i in 0..4 {
        Drawf::tri(
            d,
            e.x,
            e.y,
            3.0,
            e.rotation * 1.45 / 3.0 * e.fout(),
            (i * 90) as f32,
        );
    }
    l.add(s, e.x, e.y, circle_radius * 1.6, Pal::HEAL, e.fout());
}

fn artillery_trail(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    circle(d, e.x, e.y, e.rotation * e.fout());
}

fn shoot_quell_pulse(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let mut rand = Rand::new(e.id as i64);
    let rand_size = 0.1;
    let fout = e.fout() * rand.random(1.0 - rand_size, 1.0);
    let _fin = e.fin() * rand.random(1.0 - rand_size, 1.0);
    let core_radius = 30.0 * Interp::SMOOTH2.apply(e.fout());
    let mut core_color = e.color;
    core_color.mul(0.8);
    let edge_color = e.color;
    e.scaled(10.0, |i| {
        d.stroke = 4.0 * i.fout();
        ring(d, e.x, e.y, 2.0 + i.fin() * 40.0);
    });
    for i in 0..8 {
        let t = (i as f32 + 1.0) / 8.0;
        // coreColor aliases Tmp.c1 in Fx.java; each multiplication updates it.
        core_color.mul(1.0 + fout / 8.0);
        d.color = core_color;
        d.color.a = Mathf::pow(1.0 - t, 2.5) * fout * 0.5;
        circle(
            d,
            e.x,
            e.y,
            Mathf::lerp(core_radius * 0.6, core_radius * 1.7, t),
        );
    }
    // Tmp.c1.set(edgeColor) also overwrites the aliased coreColor.
    core_color = edge_color;
    core_color.mul(1.2);
    d.color = core_color;
    e.scaled(fout * 0.8, |i| {
        d.stroke = 3.0 * i.fout();
        ring(d, e.x, e.y, core_radius * 0.6);
    });
    d.color = core_color;
    d.color.a = (0.5 * Interp::SMOOTH.apply(e.fout()) + 0.8).clamp(0.0, 1.0);
    d.stroke = Interp::POW2_IN_INVERSE.apply(e.fout()) * 3.0;
    let circle_radius = e.finpow() * 28.0;
    ring(d, e.x, e.y, circle_radius);
    d.stroke = Interp::SMOOTH.apply(e.fout()) * 3.0;
    let mut v = Vec2::ZERO;
    for _ in 0..9 {
        let angle = rand.random_max(360.0);
        let length_random = rand.random(0.5, 1.2);
        v.trns(angle, circle_radius);
        for sign in [-1.0, 1.0] {
            Drawf::tri(
                d,
                e.x + v.x,
                e.y + v.y,
                e.fout() * 10.0,
                e.fout() * 10.0 * length_random + 8.0,
                angle + 90.0 + sign * 90.0,
            );
        }
    }
    d.color = edge_color;
    d.color.a = (Interp::POW2_IN_INVERSE.apply(e.fout()) + 0.5).clamp(0.0, 1.0);
    let mut i = 0;
    while i < rand.random_int(8, 13) {
        let random_position = rand.random(0.9, 1.1);
        let angle = rand.random_max(360.0);
        let length = rand.random(0.7, 1.3) * 10.0 + fout * 2.0;
        let width = rand.random(1.0, 4.0) * 1.5 * fout + 1.0;
        let distance = 8.0 + core_radius * rand.random(0.8, 1.4);
        v.trns(angle, circle_radius);
        for sign in [-1.0, 1.0] {
            Drawf::tri(
                d,
                e.x + Angles::trnsx(angle, distance) - v.x / 2.0,
                e.y + Angles::trnsy(angle, distance) * random_position
                    - v.y * random_position / 2.0,
                width,
                length,
                angle + 90.0 + sign * 90.0,
            );
        }
        i += 1;
    }
    d.reset();
}

fn shoot_titan(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::LIGHT_ORANGE, e.color, e.fin());
    shoot_tri(e, d, 1.3 + 10.0 * e.fout(), 35.0, 6.0);
}

fn artillery_trail_smoke(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..13 {
        let fin = e.fin() / rand.random(0.5, 1.0);
        let fout = 1.0 - fin;
        let angle = rand.random_max(360.0);
        let length = rand.random(0.5, 1.0);
        if fin <= 1.0 {
            v.trns(angle, fin * 24.0 * length);
            d.color.a = (0.5 - (fin - 0.5).abs()) * 2.0;
            circle(d, e.x + v.x, e.y + v.y, 0.5 + fout * 4.0);
        }
    }
}
