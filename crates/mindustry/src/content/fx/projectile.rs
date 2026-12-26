// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::graphics::Layer;
pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, EffectRenderer); 22] = [
        (12, "hitScepterSecondary", 8.0, hit_scepter_secondary),
        (73, "dynamicWave", 22.0, dynamic_wave),
        (76, "disperseTrail", 13.0, disperse_trail),
        (81, "hitFuse", 14.0, hit_fuse),
        (85, "hitLiquid", 16.0, hit_liquid),
        (86, "hitLaserBlast", 12.0, hit_laser_blast),
        (87, "hitEmpSpark", 40.0, hit_emp_spark),
        (89, "hitLancerLow", 12.0, hit_lancer_low),
        (92, "hitMeltdown", 12.0, hit_meltdown),
        (93, "hitMeltHeal", 12.0, hit_melt_heal),
        (98, "hitLaser", 8.0, hit_laser),
        (99, "hitLaserColor", 8.0, hit_laser_color),
        (104, "plasticExplosionFlak", 28.0, plastic_explosion_flak),
        (106, "sapExplosion", 25.0, sap_explosion),
        (109, "incendTrail", 50.0, incend_trail),
        (110, "missileTrail", 50.0, missile_trail),
        (111, "missileTrailShort", 22.0, missile_trail_short),
        (
            112,
            "bulletSparkSmokeTrailSmall",
            28.0,
            bullet_spark_smoke_trail_small,
        ),
        (113, "colorTrail", 50.0, color_trail),
        (116, "flakExplosionBig", 30.0, flak_explosion_big),
        (182, "circleColorSpark", 21.0, circle_color_spark),
        (183, "colorSpark", 21.0, color_spark),
    ];
    for (id, name, lifetime, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, 50.0, renderer);
        match id {
            12 => effect.layer = Layer::BULLET - 1.0,
            110 | 111 => effect.layer = Layer::BULLET - 0.001,
            _ => {}
        }
        system.register_at(id, effect);
    }
}

fn hit_laser_blast(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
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

fn hit_lancer_low(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color::WHITE;
    d.stroke = e.fout() * 1.5;
    Angles::rand_len_vectors(e.id as i64, 4, e.finpow() * 17.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 4.0 + 1.0,
        )
    });
}

fn hit_meltdown(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::MELTDOWN_HIT;
    d.stroke = e.fout() * 2.0;
    Angles::rand_len_vectors(e.id as i64, 6, e.finpow() * 18.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 4.0 + 1.0,
        )
    });
}

fn hit_melt_heal(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::HEAL;
    d.stroke = e.fout() * 2.0;
    Angles::rand_len_vectors(e.id as i64, 6, e.finpow() * 18.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 4.0 + 1.0,
        )
    });
}

fn hit_laser(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = lerp(Color::WHITE, Pal::HEAL, e.fin());
    d.stroke = 0.5 + e.fout();
    ring(d, e.x, e.y, e.fin() * 5.0);
    l.add(s, e.x, e.y, 23.0, Pal::HEAL, e.fout() * 0.7);
}

fn hit_laser_color(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    d.stroke = 0.5 + e.fout();
    ring(d, e.x, e.y, e.fin() * 5.0);
    l.add(s, e.x, e.y, 23.0, e.color, e.fout() * 0.7);
}

fn incend_trail(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::LIGHT_ORANGE;
    circle(d, e.x, e.y, e.rotation * e.fout());
}

fn missile_trail(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    circle(d, e.x, e.y, e.rotation * e.fout());
}

fn missile_trail_short(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    circle(d, e.x, e.y, e.rotation * e.fout());
}

fn color_trail(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    circle(d, e.x, e.y, e.rotation * e.fout());
}

fn plastic_explosion_flak(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::PLASTANIUM_FRONT;
    e.scaled(7.0, |i| {
        d.stroke = 3.0 * i.fout();
        ring(d, e.x, e.y, 3.0 + i.fin() * 34.0);
    });
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 7, 2.0 + 30.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 + 0.5)
    });
    d.color = Pal::PLASTANIUM_BACK;
    d.stroke = e.fout();
    Angles::rand_len_vectors(
        e.id.wrapping_add(1) as i64,
        4,
        1.0 + 30.0 * e.finpow(),
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                1.0 + e.fout() * 3.0,
            )
        },
    );
}

fn sap_explosion(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = Pal::SAP_BULLET;
    e.scaled(6.0, |i| {
        d.stroke = 3.0 * i.fout();
        ring(d, e.x, e.y, 3.0 + i.fin() * 80.0);
    });
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 9, 2.0 + 70.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 + 0.5)
    });
    d.color = Pal::SAP_BULLET_BACK;
    d.stroke = e.fout();
    Angles::rand_len_vectors(
        e.id.wrapping_add(1) as i64,
        8,
        1.0 + 60.0 * e.finpow(),
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                1.0 + e.fout() * 3.0,
            )
        },
    );
    l.add(s, e.x, e.y, 90.0, Pal::SAP_BULLET_BACK, 0.8 * e.fout());
}

fn flak_explosion_big(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    d.color = Pal::BULLET_YELLOW_BACK;
    e.scaled(6.0, |i| {
        d.stroke = 3.0 * i.fout();
        ring(d, e.x, e.y, 3.0 + i.fin() * 25.0);
    });
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 6, 2.0 + 23.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 + 0.5)
    });
    d.color = Pal::BULLET_YELLOW;
    d.stroke = e.fout();
    Angles::rand_len_vectors(
        e.id.wrapping_add(1) as i64,
        4,
        1.0 + 23.0 * e.finpow(),
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                1.0 + e.fout() * 3.0,
            )
        },
    );
    l.add(s, e.x, e.y, 60.0, Pal::BULLET_YELLOW_BACK, 0.7 * e.fout());
}

fn dynamic_wave(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color { a: 0.7, ..e.color };
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 4.0 + e.finpow() * e.rotation);
}
fn disperse_trail(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    d.stroke = 0.6 + e.fout() * 1.7;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..2 {
        let rot = e.rotation + rand.range(15.0) + 180.0;
        v.trns(rot, rand.random_max(e.fin() * 27.0));
        line_angle(
            d,
            e.x + v.x,
            e.y + v.y,
            rot,
            e.fout() * rand.random(2.0, 7.0) + 1.5,
        );
    }
}
fn hit_fuse(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Pal::SURGE, e.fin());
    e.scaled(7.0, |s| {
        d.stroke = 0.5 + s.fout();
        ring(d, e.x, e.y, s.fin() * 7.0);
    });
    d.stroke = 0.5 + e.fout();
    Angles::rand_len_vectors(e.id as i64, 6, e.fin() * 15.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 3.0 + 1.0,
        )
    });
}
fn hit_liquid(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        5,
        1.0 + e.fin() * 15.0,
        e.rotation,
        60.0,
        |x, y| circle(d, e.x + x, e.y + y, e.fout() * 2.0),
    );
}
fn hit_emp_spark(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::HEAL;
    d.stroke = e.fout() * 1.6;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        18,
        e.finpow() * 27.0,
        e.rotation,
        360.0,
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                e.fout() * 6.0 + 1.0,
            )
        },
    );
}
fn circle_color_spark(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    d.stroke = e.fout() * 1.1 + 0.5;
    Angles::rand_len_vectors_min(e.id as i64, 9, 27.0 * e.fin(), 9.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fslope() * 5.0 + 0.5,
        )
    });
}
fn color_spark(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    d.stroke = e.fout() * 1.1 + 0.5;
    Angles::rand_len_vectors_angle(e.id as i64, 5, 27.0 * e.fin(), e.rotation, 9.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fslope() * 5.0 + 0.5,
        )
    });
}
fn hit_scepter_secondary(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let mut rand = Rand::new(e.id as i64);
    for sign in [-1.0, 1.0] {
        d.color = lerp(Pal::BULLET_YELLOW, Pal::BULLET_YELLOW_BACK, e.fout() * 1.2);
        Drawf::tri(
            d,
            e.x,
            e.y,
            e.fout() * 0.2 + 2.0,
            5.0 + 30.0 * e.fout(),
            e.rotation + 155.0 * sign,
        );
    }
    let mut i = 0;
    let mut v = Vec2::ZERO;
    while i < rand.random_int(1, 5) {
        let stroke = rand.random(0.5 * e.fin(), e.fin());
        let angle = rand.random(e.rotation - 20.0, e.rotation + 20.0);
        v.trns(angle, rand.random(2.0, 40.0) * e.fin());
        d.color.a = (e.fout() * rand.random(0.4, 2.0)).clamp(0.0, 1.0);
        d.color = lerp(Pal::SURGE, Color::WHITE, e.fin() * 0.8);
        d.stroke = stroke * 1.5 * e.fin() + 0.2;
        line_angle(
            d,
            e.x + v.x,
            e.y + v.y,
            angle,
            rand.random(3.0, 9.0) + 1.5 * e.fin(),
        );
        i += 1;
    }
}
fn bullet_spark_smoke_trail_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..3 {
        let len = rand.random(0.3, 0.8);
        let angle = rand.random_max(360.0);
        v.trns(angle, e.fin() * 10.0 * len);
        let alpha = 0.4 - (e.fin() - 0.5).abs() * 1.5;
        d.color.a = rand.random(alpha, alpha * 2.0).clamp(0.0, 1.0);
        circle(d, e.x + v.x, e.y + v.y, 0.4 + e.fout() * 3.5);
    }
    let mut i = 0;
    while i < rand.random_int(0, 2) {
        let len = rand.random(0.5, 1.2);
        let angle = rand.random_max(360.0);
        v.trns(angle, e.fin() * 10.0 * len);
        d.color = lerp(Pal::SURGE, Color::WHITE, e.fin());
        d.color.a = e.fout() * 0.9;
        d.stroke = 1.5 * e.fout();
        line_angle(d, e.x + v.x, e.y + v.y, angle, 2.5 + 3.0 * e.fout());
        i += 1;
    }
}
