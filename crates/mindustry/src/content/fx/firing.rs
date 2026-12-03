// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::graphics::Layer;
pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, f32, EffectRenderer); 32] = [
        (66, "greenBomb", 40.0, 100.0, green_bomb),
        (67, "greenLaserCharge", 80.0, 100.0, green_laser_charge),
        (
            68,
            "greenLaserChargeSmall",
            40.0,
            100.0,
            green_laser_charge_small,
        ),
        (158, "shootHealYellow", 8.0, 50.0, shoot_heal_yellow),
        (161, "shootBig2", 10.0, 50.0, shoot_big2),
        (
            163,
            "shootScepterSecondary",
            4.0,
            50.0,
            shoot_scepter_secondary,
        ),
        (166, "shootBigSmoke", 17.0, 50.0, shoot_big_smoke),
        (167, "shootBigSmoke2", 18.0, 50.0, shoot_big_smoke2),
        (168, "shootSmokeDisperse", 25.0, 50.0, shoot_smoke_disperse),
        (169, "shootSmokeSquare", 20.0, 50.0, shoot_smoke_square),
        (
            170,
            "shootSmokeSquareSparse",
            30.0,
            50.0,
            shoot_smoke_square_sparse,
        ),
        (
            171,
            "shootSmokeSquareBig",
            32.0,
            50.0,
            shoot_smoke_square_big,
        ),
        (172, "shootSmokeTitan", 70.0, 50.0, shoot_smoke_titan),
        (173, "shootSmokeSmite", 70.0, 50.0, shoot_smoke_smite),
        (174, "shootSmokeMissile", 130.0, 300.0, shoot_smoke_missile),
        (
            175,
            "shootSmokeMissileColor",
            130.0,
            300.0,
            shoot_smoke_missile_color,
        ),
        (185, "randLifeSpark", 24.0, 50.0, rand_life_spark),
        (186, "shootPayloadDriver", 30.0, 50.0, shoot_payload_driver),
        (188, "shootPyraFlame", 33.0, 80.0, shoot_pyra_flame),
        (189, "shootLiquid", 15.0, 80.0, shoot_liquid),
        (190, "casing1", 30.0, 50.0, casing1),
        (191, "casing2", 34.0, 50.0, casing2),
        (192, "casing3", 40.0, 50.0, casing3),
        (193, "casing4", 45.0, 50.0, casing4),
        (194, "casing2Double", 34.0, 50.0, casing2_double),
        (195, "casing3Double", 40.0, 50.0, casing3_double),
        (196, "railShoot", 24.0, 50.0, rail_shoot),
        (197, "railTrail", 16.0, 50.0, rail_trail),
        (199, "lancerLaserShoot", 21.0, 50.0, lancer_laser_shoot),
        (
            200,
            "lancerLaserShootSmoke",
            26.0,
            50.0,
            lancer_laser_shoot_smoke,
        ),
        (203, "lightningCharge", 38.0, 50.0, lightning_charge),
        (206, "thoriumShoot", 12.0, 50.0, thorium_shoot),
    ];
    for (id, name, lifetime, clip, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, clip, renderer);
        match id {
            67 | 68 => {
                effect.follow_parent = true;
                effect.rot_with_parent = true;
            }
            163 => effect.layer = Layer::EFFECT + 1.0,
            188 => effect.follow_parent = false,
            190..=195 => effect.layer = Layer::BULLET,
            _ => {}
        }
        system.register_at(id, effect);
    }
}

fn shoot_big_smoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = three_colors(Pal::LIGHTER_ORANGE, Color::LIGHT_GRAY, Color::GRAY, e.fin());
    Angles::rand_len_vectors_angle(
        e.id as i64,
        8,
        e.finpow() * 19.0,
        e.rotation,
        10.0,
        |x, y| circle(d, e.x + x, e.y + y, e.fout() * 2.0 + 0.2),
    );
}

fn shoot_big_smoke2(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = three_colors(Pal::LIGHT_ORANGE, Color::LIGHT_GRAY, Color::GRAY, e.fin());
    Angles::rand_len_vectors_angle(
        e.id as i64,
        9,
        e.finpow() * 23.0,
        e.rotation,
        20.0,
        |x, y| circle(d, e.x + x, e.y + y, e.fout() * 2.4 + 0.2),
    );
}

fn shoot_smoke_disperse(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = three_colors(Pal::LIGHT_ORANGE, Color::WHITE, Color::GRAY, e.fin());
    Angles::rand_len_vectors_angle(
        e.id as i64,
        9,
        e.finpow() * 29.0,
        e.rotation,
        18.0,
        |x, y| circle(d, e.x + x, e.y + y, e.fout() * 2.2 + 0.1),
    );
}

fn shoot_pyra_flame(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = three_colors(
        Pal::LIGHT_PYRA_FLAME,
        Pal::DARK_PYRA_FLAME,
        Color::GRAY,
        e.fin(),
    );
    Angles::rand_len_vectors_angle(
        e.id as i64,
        13,
        e.finpow() * 70.0,
        e.rotation,
        10.0,
        |x, y| circle(d, e.x + x, e.y + y, 0.65 + e.fout() * 1.6),
    );
}

fn shoot_liquid(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        2,
        e.finpow() * 15.0,
        e.rotation,
        11.0,
        |x, y| circle(d, e.x + x, e.y + y, 0.5 + e.fout() * 2.5),
    );
}

fn shoot_smoke_square(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..6 {
        let rot = e.rotation + rand.range(22.0);
        v.trns(rot, rand.random_max(e.finpow() * 21.0));
        fill_poly4(
            d,
            e.x + v.x,
            e.y + v.y,
            e.fout() * 2.0 + 0.2,
            rand.random_max(360.0),
        );
    }
}

fn shoot_smoke_square_sparse(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..2 {
        let rot = e.rotation + rand.range(30.0);
        v.trns(rot, rand.random_max(e.finpow() * 27.0));
        fill_poly4(
            d,
            e.x + v.x,
            e.y + v.y,
            e.fout() * 3.8 + 0.2,
            rand.random_max(360.0),
        );
    }
}

fn shoot_smoke_square_big(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..13 {
        let rot = e.rotation + rand.range(26.0);
        v.trns(rot, rand.random_max(e.finpow() * 30.0));
        fill_poly4(
            d,
            e.x + v.x,
            e.y + v.y,
            e.fout() * 4.0 + 0.2,
            rand.random_max(360.0),
        );
    }
}

fn shoot_smoke_missile(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Color {
        a: 0.5,
        ..Pal::RED_LIGHT
    };
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..35 {
        v.trns(
            e.rotation + 180.0 + rand.range(21.0),
            rand.random_max(e.finpow() * 90.0),
        )
        .add_xy(rand.range(3.0), rand.range(3.0));
        e.scaled(e.lifetime * rand.random(0.2, 1.0), |b| {
            circle(d, e.x + v.x, e.y + v.y, b.fout() * 9.0 + 0.3)
        });
    }
}

fn shoot_smoke_missile_color(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Color { a: 0.5, ..e.color };
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..35 {
        v.trns(
            e.rotation + 180.0 + rand.range(21.0),
            rand.random_max(e.finpow() * 90.0),
        )
        .add_xy(rand.range(3.0), rand.range(3.0));
        e.scaled(e.lifetime * rand.random(0.2, 1.0), |b| {
            circle(d, e.x + v.x, e.y + v.y, b.fout() * 9.0 + 0.3)
        });
    }
}

fn casing1(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = three_colors(
        Pal::LIGHT_ORANGE,
        Color::LIGHT_GRAY,
        Pal::LIGHTISH_GRAY,
        e.fin(),
    );
    d.color.a = super::movement::fout_margin(e, 0.3);
    let rot = e.rotation.abs() + 90.0;
    let i = -Mathf::sign(e.rotation);
    {
        let len = (2.0 + e.finpow() * 6.0) * i as f32;
        let lr = rot + e.fin() * 30.0 * i as f32;
        let x = e.x
            + Angles::trnsx(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(7) as i64, 3.0 * e.fin());
        let y = e.y
            + Angles::trnsy(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(8) as i64, 3.0 * e.fin());
        fill_rect(d, x, y, 1.0, 2.0, rot + e.fin() * 50.0 * i as f32);
    }
}

fn casing2(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = three_colors(
        Pal::LIGHT_ORANGE,
        Color::LIGHT_GRAY,
        Pal::LIGHTISH_GRAY,
        e.fin(),
    );
    d.color.a = super::movement::fout_margin(e, 0.5);
    let rot = e.rotation.abs() + 90.0;
    let i = -Mathf::sign(e.rotation);
    {
        let len = (2.0 + e.finpow() * 10.0) * i as f32;
        let lr = rot + e.fin() * 20.0 * i as f32;
        let x = e.x
            + Angles::trnsx(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(7) as i64, 3.0 * e.fin());
        let y = e.y
            + Angles::trnsy(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(8) as i64, 3.0 * e.fin());
        d.sprite("casing", x, y, 2.0, 3.0, rot + e.fin() * 50.0 * i as f32);
    }
}

fn casing3(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = three_colors(
        Pal::LIGHT_ORANGE,
        Pal::LIGHTISH_GRAY,
        Pal::LIGHTISH_GRAY,
        e.fin(),
    );
    d.color.a = super::movement::fout_margin(e, 0.5);
    let rot = e.rotation.abs() + 90.0;
    let i = -Mathf::sign(e.rotation);
    {
        let len = (4.0 + e.finpow() * 9.0) * i as f32;
        let lr = rot
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(6) as i64, 20.0 * e.fin())
                * i as f32;
        let x = e.x
            + Angles::trnsx(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(7) as i64, 3.0 * e.fin());
        let y = e.y
            + Angles::trnsy(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(8) as i64, 3.0 * e.fin());
        d.sprite("casing", x, y, 2.5, 4.0, rot + e.fin() * 50.0 * i as f32);
    }
}

fn casing4(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = three_colors(
        Pal::LIGHT_ORANGE,
        Pal::LIGHTISH_GRAY,
        Pal::LIGHTISH_GRAY,
        e.fin(),
    );
    d.color.a = super::movement::fout_margin(e, 0.5);
    let rot = e.rotation.abs() + 90.0;
    let i = -Mathf::sign(e.rotation);
    {
        let len = (4.0 + e.finpow() * 9.0) * i as f32;
        let lr = rot
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(6) as i64, 20.0 * e.fin())
                * i as f32;
        let x = e.x
            + Angles::trnsx(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(7) as i64, 3.0 * e.fin());
        let y = e.y
            + Angles::trnsy(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(8) as i64, 3.0 * e.fin());
        d.sprite("casing", x, y, 3.0, 6.0, rot + e.fin() * 50.0 * i as f32);
    }
}

fn casing2_double(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = three_colors(
        Pal::LIGHT_ORANGE,
        Color::LIGHT_GRAY,
        Pal::LIGHTISH_GRAY,
        e.fin(),
    );
    d.color.a = super::movement::fout_margin(e, 0.5);
    let rot = e.rotation.abs() + 90.0;
    for i in [-1_i32, 1] {
        let len = (2.0 + e.finpow() * 10.0) * i as f32;
        let lr = rot + e.fin() * 20.0 * i as f32;
        let x = e.x
            + Angles::trnsx(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(7) as i64, 3.0 * e.fin());
        let y = e.y
            + Angles::trnsy(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(8) as i64, 3.0 * e.fin());
        d.sprite("casing", x, y, 2.0, 3.0, rot + e.fin() * 50.0 * i as f32);
    }
}

fn casing3_double(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = three_colors(
        Pal::LIGHT_ORANGE,
        Pal::LIGHTISH_GRAY,
        Pal::LIGHTISH_GRAY,
        e.fin(),
    );
    d.color.a = super::movement::fout_margin(e, 0.5);
    let rot = e.rotation.abs() + 90.0;
    for i in [-1_i32, 1] {
        let len = (4.0 + e.finpow() * 9.0) * i as f32;
        let lr = rot
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(6) as i64, 20.0 * e.fin())
                * i as f32;
        let x = e.x
            + Angles::trnsx(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(7) as i64, 3.0 * e.fin());
        let y = e.y
            + Angles::trnsy(lr, len)
            + Mathf::random_seed_range(e.id.wrapping_add(i).wrapping_add(8) as i64, 3.0 * e.fin());
        d.sprite("casing", x, y, 2.5, 4.0, rot + e.fin() * 50.0 * i as f32);
    }
}

fn green_bomb(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = Pal::HEAL;
    d.stroke = e.fout() * 2.0;
    let radius = 4.0 + e.finpow() * 65.0;
    ring(d, e.x, e.y, radius);
    d.color = Pal::HEAL;
    for i in 0..4 {
        Drawf::tri(d, e.x, e.y, 6.0, 100.0 * e.fout(), (i * 90) as f32);
    }
    d.color = Color::WHITE;
    for i in 0..4 {
        Drawf::tri(d, e.x, e.y, 3.0, 35.0 * e.fout(), (i * 90) as f32);
    }
    l.add(s, e.x, e.y, radius * 1.6, Pal::HEAL, e.fout());
}
fn green_laser_charge(
    e: &mut EffectContainer,
    d: &mut DrawList,
    l: &mut LightRenderer,
    s: &Lighting,
) {
    d.color = Pal::HEAL;
    d.stroke = e.fin() * 2.0;
    ring(d, e.x, e.y, 4.0 + e.fout() * 100.0);
    circle(d, e.x, e.y, e.fin() * 20.0);
    Angles::rand_len_vectors(e.id as i64, 20, 40.0 * e.fout(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fin() * 5.0);
        l.add(s, e.x + x, e.y + y, e.fin() * 15.0, Pal::HEAL, 0.7);
    });
    d.color = Color::WHITE;
    circle(d, e.x, e.y, e.fin() * 10.0);
    l.add(s, e.x, e.y, e.fin() * 20.0, Pal::HEAL, 0.7);
}
fn green_laser_charge_small(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::HEAL;
    d.stroke = e.fin() * 2.0;
    ring(d, e.x, e.y, e.fout() * 50.0);
}
fn shoot_heal_yellow(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::LIGHT_TRAIL;
    shoot_tri(e, d, 1.0 + 5.0 * e.fout(), 17.0, 4.0);
}
fn shoot_big2(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::LIGHT_ORANGE, Color::GRAY, e.fin());
    shoot_tri(e, d, 1.2 + 8.0 * e.fout(), 29.0, 5.0);
}
fn shoot_scepter_secondary(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let w = 1.2 + 7.0 * e.fout();
    for sign in [-1.0, 1.0] {
        d.color = lerp(Pal::BULLET_YELLOW, Pal::BULLET_YELLOW_BACK, e.fout() * 1.5);
        Drawf::tri(
            d,
            e.x,
            e.y,
            w,
            10.0 + e.fout() * 2.0,
            e.rotation + sign * 90.0,
        );
    }
    d.color = lerp(Pal::BULLET_YELLOW, Pal::BULLET_YELLOW_BACK, e.fout() * 0.5);
    Drawf::tri(d, e.x, e.y, w, 15.0 * e.fout(), e.rotation);
    Drawf::tri(d, e.x, e.y, w, 3.0 * e.fout(), e.rotation + 180.0);
}
fn shoot_smoke_titan(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..13 {
        v.trns(
            e.rotation + rand.range(30.0),
            rand.random_max(e.finpow() * 40.0),
        );
        e.scaled(e.lifetime * rand.random(0.3, 1.0), |b| {
            d.color = lerp(e.color, Pal::LIGHTISH_GRAY, b.fin());
            circle(d, e.x + v.x, e.y + v.y, b.fout() * 3.4 + 0.3);
        });
    }
}
fn shoot_smoke_smite(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..13 {
        let angle = e.rotation + rand.range(30.0);
        v.trns(angle, rand.random_max(e.finpow() * 50.0));
        e.scaled(e.lifetime * rand.random(0.3, 1.0), |b| {
            d.color = e.color;
            d.stroke = b.fout() * 3.0 + 0.5;
            line_angle(d, e.x + v.x, e.y + v.y, angle, b.fout() * 8.0 + 0.4);
        });
    }
}
fn rand_life_spark(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    d.stroke = e.fout() * 1.5 + 0.5;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..15 {
        let angle = e.rotation + rand.range(9.0);
        let len = rand.random_max(90.0 * e.finpow());
        e.scaled(e.lifetime * rand.random(0.5, 1.0), |p| {
            v.trns(angle, len);
            line_angle(d, e.x + v.x, e.y + v.y, angle, p.fout() * 7.0 + 0.5);
        });
    }
}
fn shoot_payload_driver(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::ACCENT;
    d.stroke = 0.5 + 0.5 * e.fout();
    let spread = 9.0;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..20 {
        let angle = e.rotation + rand.range(17.0);
        v.trns(angle, rand.random_max(e.fin() * 55.0));
        line_angle(
            d,
            e.x + v.x + rand.range(spread),
            e.y + v.y + rand.range(spread),
            angle,
            e.fout() * 5.0 * rand.random_max(1.0) + 1.0,
        );
    }
}
fn rail_shoot(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    e.scaled(10.0, |b| {
        d.color = lerp(Color::WHITE, Color::LIGHT_GRAY, b.fin());
        d.stroke = b.fout() * 3.0 + 0.2;
        ring(d, b.x, b.y, b.fin() * 50.0);
    });
    d.color = Pal::ORANGE_SPARK;
    for sign in [-1.0, 1.0] {
        Drawf::tri(d, e.x, e.y, 13.0 * e.fout(), 85.0, e.rotation + 90.0 * sign);
    }
}
fn rail_trail(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = Pal::ORANGE_SPARK;
    for sign in [-1.0, 1.0] {
        Drawf::tri(
            d,
            e.x,
            e.y,
            10.0 * e.fout(),
            24.0,
            e.rotation + 90.0 + 90.0 * sign,
        );
    }
    l.add(s, e.x, e.y, 60.0 * e.fout(), Pal::ORANGE_SPARK, 0.5);
}
fn lancer_laser_shoot(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::LANCER_LASER;
    for sign in [-1.0, 1.0] {
        Drawf::tri(d, e.x, e.y, 4.0 * e.fout(), 29.0, e.rotation + 90.0 * sign);
    }
}
fn lancer_laser_shoot_smoke(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Color::WHITE;
    let length = match e.data::<f32>() {
        Some(length) => *length,
        None => 70.0,
    };
    Angles::rand_len_vectors_angle(e.id as i64, 7, length, e.rotation, 0.0, |x, y| {
        line_angle(d, e.x + x, e.y + y, Mathf::angle(x, y), e.fout() * 9.0)
    });
}
fn lightning_charge(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::LANCER_LASER;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        2,
        1.0 + 20.0 * e.fout(),
        e.rotation,
        120.0,
        |x, y| {
            Drawf::tri(
                d,
                e.x + x,
                e.y + y,
                e.fslope() * 3.0 + 1.0,
                e.fslope() * 3.0 + 1.0,
                Mathf::angle(x, y),
            )
        },
    );
}
fn thorium_shoot(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Pal::THORIUM_PINK, e.fin());
    d.stroke = e.fout() * 1.2 + 0.5;
    Angles::rand_len_vectors_angle(
        e.id as i64,
        7,
        25.0 * e.finpow(),
        e.rotation,
        50.0,
        |x, y| line_angle(d, e.x + x, e.y + y, Mathf::angle(x, y), e.fin() * 5.0 + 2.0),
    );
}
// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java, four-sided poly.
fn fill_poly4(d: &mut DrawList, x: f32, y: f32, radius: f32, rotation: f32) {
    d.quad([0.0, 90.0, 180.0, 270.0].map(|offset| {
        [
            x + Angles::trnsx(offset + rotation, radius),
            y + Angles::trnsy(offset + rotation, radius),
        ]
    }));
}
// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java, rotated rect.
fn fill_rect(d: &mut DrawList, x: f32, y: f32, width: f32, height: f32, rotation: f32) {
    let c = Mathf::cos_deg(rotation);
    let s = Mathf::sin_deg(rotation);
    d.quad(
        [
            [-width / 2.0, -height / 2.0],
            [width / 2.0, -height / 2.0],
            [width / 2.0, height / 2.0],
            [-width / 2.0, height / 2.0],
        ]
        .map(|[dx, dy]| [x + dx * c - dy * s, y + dx * s + dy * c]),
    );
}
