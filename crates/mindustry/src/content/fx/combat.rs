// Source: core/src/mindustry/content/Fx.java
use super::*;

pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, f32, EffectRenderer); 16] = [
        (90, "hitBeam", 12.0, 50.0, hit_beam),
        (91, "hitFlameBeam", 19.0, 50.0, hit_flame_beam),
        (94, "instBomb", 15.0, 100.0, inst_bomb),
        (95, "instTrail", 30.0, 50.0, inst_trail),
        (96, "instShoot", 24.0, 50.0, inst_shoot),
        (97, "instHit", 20.0, 200.0, inst_hit),
        (102, "flakExplosion", 20.0, 50.0, flak_explosion),
        (103, "plasticExplosion", 24.0, 50.0, plastic_explosion),
        (107, "massiveExplosion", 30.0, 50.0, massive_explosion),
        (143, "shockwave", 10.0, 80.0, shockwave),
        (144, "shockwaveSmaller", 9.0, 80.0, shockwave_smaller),
        (162, "shootBigColor", 11.0, 50.0, shoot_big_color),
        (184, "colorSparkBig", 25.0, 50.0, color_spark_big),
        (198, "railHit", 18.0, 200.0, rail_hit),
        (205, "lightningShoot", 12.0, 50.0, lightning_shoot),
        (223, "smokeCloud", 70.0, 50.0, smoke_cloud),
    ];
    for (id, name, lifetime, clip, renderer) in definitions {
        system.register_at(id, Effect::new(name, lifetime, clip, renderer));
    }
}

fn hit_beam(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout() * 2.0;
    Angles::rand_len_vectors(e.id as i64, 6, e.finpow() * 18.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 4.0 + 1.0,
        );
    });
}

fn hit_flame_beam(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    Angles::rand_len_vectors(e.id as i64, 7, e.finpow() * 11.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 2.0 + 0.5);
    });
}

fn inst_bomb(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = Pal::BULLET_YELLOW_BACK;
    d.stroke = e.fout() * 4.0;
    ring(d, e.x, e.y, 4.0 + e.finpow() * 20.0);
    for i in 0..4 {
        Drawf::tri(d, e.x, e.y, 6.0, 80.0 * e.fout(), (i * 90 + 45) as f32);
    }
    d.color = Color::WHITE;
    for i in 0..4 {
        Drawf::tri(d, e.x, e.y, 3.0, 30.0 * e.fout(), (i * 90 + 45) as f32);
    }
    l.add(s, e.x, e.y, 150.0, Pal::BULLET_YELLOW_BACK, 0.9 * e.fout());
}

fn inst_trail(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    for i in 0..2 {
        d.color = if i == 0 {
            Pal::BULLET_YELLOW_BACK
        } else {
            Pal::BULLET_YELLOW
        };
        let m = if i == 0 { 1.0 } else { 0.5 };
        let rot = e.rotation + 180.0;
        let w = 15.0 * e.fout() * m;
        Drawf::tri(
            d,
            e.x,
            e.y,
            w,
            (30.0 + Mathf::random_seed_range(e.id as i64, 15.0)) * m,
            rot,
        );
        Drawf::tri(d, e.x, e.y, w, 10.0 * m, rot + 180.0);
    }
    l.add(s, e.x, e.y, 60.0, Pal::BULLET_YELLOW_BACK, 0.6 * e.fout());
}

fn inst_shoot(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    e.scaled(10.0, |b| {
        d.color = lerp(Color::WHITE, Pal::BULLET_YELLOW_BACK, b.fin());
        d.stroke = b.fout() * 3.0 + 0.2;
        ring(d, b.x, b.y, b.fin() * 50.0);
    });
    d.color = Pal::BULLET_YELLOW_BACK;
    for sign in [-1.0, 1.0] {
        Drawf::tri(d, e.x, e.y, 13.0 * e.fout(), 85.0, e.rotation + 90.0 * sign);
        Drawf::tri(d, e.x, e.y, 13.0 * e.fout(), 50.0, e.rotation + 20.0 * sign);
    }
    l.add(s, e.x, e.y, 180.0, Pal::BULLET_YELLOW_BACK, 0.9 * e.fout());
}

fn inst_hit(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::BULLET_YELLOW_BACK;
    for i in 0..2 {
        d.color = if i == 0 {
            Pal::BULLET_YELLOW_BACK
        } else {
            Pal::BULLET_YELLOW
        };
        let m = if i == 0 { 1.0 } else { 0.5 };
        for j in 0..5 {
            let seed = e.id.wrapping_add(j) as i64;
            let rot = e.rotation + Mathf::random_seed_range(seed, 50.0);
            let w = 23.0 * e.fout() * m;
            Drawf::tri(
                d,
                e.x,
                e.y,
                w,
                (80.0 + Mathf::random_seed_range(seed, 40.0)) * m,
                rot,
            );
            Drawf::tri(d, e.x, e.y, w, 20.0 * m, rot + 180.0);
        }
    }
    e.scaled(10.0, |c| {
        d.color = Pal::BULLET_YELLOW;
        d.stroke = c.fout() * 2.0 + 0.2;
        ring(d, e.x, e.y, c.fin() * 30.0);
    });
    e.scaled(12.0, |c| {
        d.color = Pal::BULLET_YELLOW_BACK;
        Angles::rand_len_vectors_angle(
            e.id as i64,
            25,
            5.0 + e.fin() * 80.0,
            e.rotation,
            60.0,
            |x, y| {
                square(d, e.x + x, e.y + y, c.fout() * 3.0, 45.0);
            },
        );
    });
}

fn flak_explosion(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = Pal::BULLET_YELLOW;
    e.scaled(6.0, |i| {
        d.stroke = 3.0 * i.fout();
        ring(d, e.x, e.y, 3.0 + i.fin() * 10.0);
    });
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 5, 2.0 + 23.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 3.0 + 0.5);
    });
    d.color = Pal::LIGHTER_ORANGE;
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
            );
        },
    );
    l.add(s, e.x, e.y, 50.0, Pal::LIGHTER_ORANGE, 0.8 * e.fout());
}

fn plastic_explosion(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    d.color = Pal::PLASTANIUM_FRONT;
    e.scaled(7.0, |i| {
        d.stroke = 3.0 * i.fout();
        ring(d, e.x, e.y, 3.0 + i.fin() * 24.0);
    });
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 7, 2.0 + 28.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 + 0.5);
    });
    d.color = Pal::PLASTANIUM_BACK;
    d.stroke = e.fout();
    Angles::rand_len_vectors(
        e.id.wrapping_add(1) as i64,
        4,
        1.0 + 25.0 * e.finpow(),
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
    l.add(s, e.x, e.y, 50.0, Pal::PLASTANIUM_BACK, 0.8 * e.fout());
}

fn massive_explosion(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    d.color = Pal::MISSILE_YELLOW;
    e.scaled(7.0, |i| {
        d.stroke = 3.0 * i.fout();
        ring(d, e.x, e.y, 4.0 + i.fin() * 30.0);
    });
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 8, 2.0 + 30.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 + 0.5);
    });
    d.color = Pal::MISSILE_YELLOW_BACK;
    d.stroke = e.fout();
    Angles::rand_len_vectors(
        e.id.wrapping_add(1) as i64,
        6,
        1.0 + 29.0 * e.finpow(),
        |x, y| {
            line_angle(
                d,
                e.x + x,
                e.y + y,
                Mathf::angle(x, y),
                1.0 + e.fout() * 4.0,
            );
        },
    );
    l.add(s, e.x, e.y, 50.0, Pal::MISSILE_YELLOW_BACK, 0.8 * e.fout());
}

fn shockwave(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Color::LIGHT_GRAY, e.fin());
    d.stroke = e.fout() * 2.0 + 0.2;
    ring(d, e.x, e.y, e.fin() * 28.0);
}

fn shockwave_smaller(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(Color::WHITE, Color::LIGHT_GRAY, e.fin());
    d.stroke = e.fout() * 2.0 + 0.2;
    ring(d, e.x, e.y, e.fin() * 22.0);
}

fn shoot_big_color(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Color::GRAY, e.fin());
    shoot_tri(e, d, 1.2 + 9.0 * e.fout(), 32.0, 3.0);
}

fn color_spark_big(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    d.stroke = e.fout() * 1.3 + 0.7;
    Angles::rand_len_vectors_angle(e.id as i64, 8, 41.0 * e.fin(), e.rotation, 10.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fslope() * 6.0 + 0.5,
        );
    });
}

fn rail_hit(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::ORANGE_SPARK;
    for sign in [-1.0, 1.0] {
        Drawf::tri(
            d,
            e.x,
            e.y,
            10.0 * e.fout(),
            60.0,
            e.rotation + 140.0 * sign,
        );
    }
}

fn lightning_shoot(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Pal::LANCER_LASER, e.fin());
    d.stroke = e.fout() * 1.2 + 0.5;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        7,
        25.0 * e.finpow(),
        e.rotation,
        50.0,
        |x, y| {
            line_angle(d, e.x + x, e.y + y, Mathf::angle(x, y), e.fin() * 5.0 + 2.0);
        },
    );
}

fn smoke_cloud(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    Angles::rand_len_particles(e.id as i64, e.fin(), 30, 30.0, |x, y, fin, fout| {
        d.color = Color {
            a: (0.5 - (fin - 0.5).abs()) * 2.0,
            ..Color::GRAY
        };
        circle(d, e.x + x, e.y + y, 0.5 + fout * 4.0);
    });
}
