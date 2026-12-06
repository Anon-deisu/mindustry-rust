// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{arc::math::Interp, graphics::Layer};
pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, f32, EffectRenderer); 31] = [
        (14, "coreBuildShockwave", 120.0, 500.0, core_build_shockwave),
        (16, "pointShockwave", 20.0, 50.0, point_shockwave),
        (17, "moveCommand", 20.0, 50.0, move_command),
        (18, "attackCommand", 20.0, 50.0, attack_command),
        (19, "commandSend", 28.0, 50.0, command_send),
        (27, "select", 23.0, 50.0, select),
        (28, "smoke", 100.0, 50.0, smoke),
        (29, "fallSmoke", 110.0, 50.0, fall_smoke),
        (30, "unitWreck", 200.0, 50.0, unit_wreck),
        (31, "rocketSmoke", 120.0, 50.0, rocket_smoke),
        (32, "rocketSmokeLarge", 220.0, 50.0, rocket_smoke_large),
        (33, "magmasmoke", 110.0, 50.0, magmasmoke),
        (35, "unitAssemble", 70.0, 50.0, unit_assemble),
        (36, "padlaunch", 10.0, 50.0, padlaunch),
        (37, "breakProp", 23.0, 50.0, break_prop),
        (38, "unitDrop", 30.0, 50.0, unit_drop),
        (39, "unitLand", 30.0, 50.0, unit_land),
        (40, "unitDust", 30.0, 50.0, unit_dust),
        (41, "unitLandSmall", 30.0, 50.0, unit_land_small),
        (42, "unitPickup", 18.0, 50.0, unit_pickup),
        (43, "crawlDust", 35.0, 50.0, crawl_dust),
        (44, "landShock", 12.0, 50.0, land_shock),
        (45, "pickup", 18.0, 50.0, pickup),
        (145, "bigShockwave", 10.0, 80.0, big_shockwave),
        (146, "spawnShockwave", 20.0, 400.0, spawn_shockwave),
        (147, "podLandShockwave", 12.0, 80.0, pod_land_shockwave),
        (247, "launchAccelerator", 22.0, 50.0, launch_accelerator),
        (248, "launch", 28.0, 50.0, launch),
        (249, "launchPod", 50.0, 50.0, launch_pod),
        (259, "coreLandDust", 100.0, 50.0, core_land_dust),
        (260, "podLandDust", 70.0, 50.0, pod_land_dust),
    ];
    for (id, name, lifetime, clip, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, clip, renderer);
        match id {
            17 | 18 => effect.layer = Layer::OVERLAY_UI,
            35 => effect.layer = Layer::FLYING_UNIT + 5.0,
            37..=44 => effect.layer = Layer::DEBRIS,
            259 | 260 => effect.layer = Layer::GROUND_UNIT + 1.0,
            _ => {}
        }
        system.register_at(id, effect);
    }
}

fn move_command(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::COMMAND;
    d.stroke = e.fout() * 5.0;
    ring(d, e.x, e.y, 6.0 + e.fin() * 2.0);
}

fn attack_command(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::REMOVE;
    d.stroke = e.fout() * 5.0;
    outline_poly(d, e.x, e.y, 4, 7.0 + e.fin() * 2.0, 0.0);
}

fn command_send(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::COMMAND;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 4.0 + e.finpow() * e.rotation);
}

fn select(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::ACCENT;
    d.stroke = e.fout() * 3.0;
    ring(d, e.x, e.y, 3.0 + e.fin() * 14.0);
}

fn padlaunch(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::ACCENT;
    d.stroke = 4.0 * e.fout();
    outline_poly(d, e.x, e.y, 4, 5.0 + e.fin() * 60.0, 0.0);
}

fn unit_pickup(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::LIGHTISH_GRAY;
    d.stroke = e.fin() * 2.0;
    outline_poly(d, e.x, e.y, 4, 13.0 * e.fout(), 0.0);
}

fn land_shock(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::LANCER_LASER;
    d.stroke = e.fout() * 3.0;
    outline_poly(d, e.x, e.y, 12, 20.0 * e.fout(), 0.0);
}

fn big_shockwave(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Color::LIGHT_GRAY, e.fin());
    d.stroke = e.fout() * 3.0;
    ring(d, e.x, e.y, e.fin() * 50.0);
}

fn spawn_shockwave(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Color::LIGHT_GRAY, e.fin());
    d.stroke = e.fout() * 3.0 + 0.5;
    ring(d, e.x, e.y, e.fin() * (e.rotation + 50.0));
}

fn pod_land_shockwave(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::ACCENT;
    d.stroke = e.fout() * 2.0 + 0.2;
    ring(d, e.x, e.y, e.fin() * 26.0);
}

fn launch_accelerator(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::ACCENT;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 4.0 + e.finpow() * 160.0);
}

fn launch(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::COMMAND;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 4.0 + e.finpow() * 120.0);
}

fn smoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::GRAY, Pal::DARKISH_GRAY, e.fin());
    circle(d, e.x, e.y, (7.0 - e.fin() * 7.0) / 2.0);
}

fn fall_smoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::GRAY, Color::DARK_GRAY, e.rotation);
    circle(d, e.x, e.y, e.fout() * 3.5);
}

fn magmasmoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color::GRAY;
    circle(d, e.x, e.y, e.fslope() * 6.0);
}

fn unit_drop(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::LIGHTISH_GRAY;
    Angles::rand_len_vectors(e.id as i64, 9, 3.0 + 20.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 + 0.4)
    });
}

fn unit_land(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.color.mul(1.1);
    Angles::rand_len_vectors(e.id as i64, 6, 17.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 + 0.3)
    });
}

fn unit_dust(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.color.mul(1.3);
    Angles::rand_len_vectors_angle(
        e.id as i64,
        3,
        8.0 * e.finpow(),
        e.rotation,
        30.0,
        |x, y| circle(d, e.x + x, e.y + y, e.fout() * 3.0 + 0.3),
    );
}

fn unit_land_small(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.color.mul(1.1);
    Angles::rand_len_vectors(
        e.id as i64,
        (6.0 * e.rotation) as i32,
        12.0 * e.finpow() * e.rotation,
        |x, y| circle(d, e.x + x, e.y + y, e.fout() * 3.0 + 0.1),
    );
}

fn crawl_dust(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.color.mul(1.6);
    Angles::rand_len_vectors(e.id as i64, 2, 10.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fslope() * 4.0 + 0.3)
    });
}

fn rocket_smoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: (e.fout() * 1.6 - Interp::POW3_IN.apply(e.rotation) * 1.2).clamp(0.0, 1.0),
        ..Color::GRAY
    };
    circle(d, e.x, e.y, (1.0 + 6.0 * e.rotation) - e.fin() * 2.0);
}

fn rocket_smoke_large(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Color {
        a: (e.fout() * 1.6 - Interp::POW3_IN.apply(e.rotation) * 1.2).clamp(0.0, 1.0),
        ..Color::GRAY
    };
    circle(d, e.x, e.y, (1.0 + 6.0 * e.rotation * 1.3) - e.fin() * 2.0);
}

fn core_land_dust(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: fout_margin(e, 0.1),
        ..e.color
    };
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    v.trns(e.rotation, e.finpow() * 90.0 * rand.random(0.2, 1.0));
    circle(
        d,
        e.x + v.x,
        e.y + v.y,
        8.0 * rand.random(0.6, 1.0) * fout_margin(e, 0.2),
    );
}

fn pod_land_dust(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: fout_margin(e, 0.1),
        ..e.color
    };
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    v.trns(e.rotation, e.finpow() * 35.0 * rand.random(0.2, 1.0));
    circle(
        d,
        e.x + v.x,
        e.y + v.y,
        5.0 * rand.random(0.6, 1.0) * fout_margin(e, 0.2),
    );
}

fn core_build_shockwave(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    e.lifetime = e.rotation;
    d.color = Pal::COMMAND;
    d.stroke = Interp::POW5_OUT.apply(e.fout()) * 4.0;
    ring(d, e.x, e.y, e.fin() * e.rotation * 2.0);
}
fn point_shockwave(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, e.finpow() * e.rotation);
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
            )
        },
    );
}
fn break_prop(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let scale = e.rotation.max(1.0);
    d.color = e.color;
    d.color.mul(1.1);
    Angles::rand_len_vectors(e.id as i64, 6, 19.0 * e.finpow() * scale, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 3.5 * scale + 0.3)
    });
}
fn unit_assemble(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(reference) = e.data::<crate::ctype::ContentRef>()
        .filter(|reference| reference.key().content_type == crate::ctype::ContentType::Unit) else {
        return;
    };
    let unit = e.units.resolve_unit_type(reference);
    let region = unit.full_icon.as_ref().unwrap();
    d.color.a = e.fout();
    d.mix = Color {
        a: e.fout(),
        ..Pal::ACCENT
    };
    d.sprite(
        &region.name,
        e.x,
        e.y,
        region.width * region.scale,
        region.height * region.scale,
        e.rotation,
    );
}
fn unit_wreck(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    let Some(region) = e.data::<crate::graphics::TextureRegion>() else {
        return;
    };
    d.mix = Color {
        a: 1.0,
        ..Pal::RUBBLE
    };
    let velocity = Interp::POW5_OUT.apply(e.fin()) * 2.0 * Mathf::random_seed_max(e.id as i64, 1.0);
    let total_rotation = Mathf::random_seed_max(e.id.wrapping_add(1) as i64, 10.0);
    let mut v = Vec2::ZERO;
    v.trns(
        Mathf::random_seed_max(e.id.wrapping_add(2) as i64, 360.0),
        velocity,
    );
    d.z = Mathf::lerp(Layer::FLYING_UNIT_LOW, Layer::DEBRIS, e.fin());
    d.color.a = Interp::POW5_OUT.apply(e.fout());
    d.sprite(
        &region.name,
        e.x + v.x,
        e.y + v.y,
        region.width * region.scale,
        region.height * region.scale,
        e.rotation - 90.0 + total_rotation * Interp::POW5_OUT.apply(e.fin()),
    );
}
fn launch_pod(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::ENGINE;
    e.scaled(25.0, |f| {
        d.stroke = f.fout() * 2.0;
        ring(d, e.x, e.y, 4.0 + f.finpow() * 30.0);
    });
    d.stroke = e.fout() * 2.0;
    Angles::rand_len_vectors(e.id as i64, 24, e.finpow() * 50.0, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 4.0 + 1.0,
        )
    });
}
fn pickup(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::LIGHTISH_GRAY;
    d.stroke = e.fout() * 2.0;
    spikes(d, e.x, e.y, 1.0 + e.fin() * 6.0, e.fout() * 4.0, 6, 0.0);
}
// Source: Arc/arc-core/src/arc/math/Scaled.java, fout(margin).
pub(super) fn fout_margin(e: &EffectContainer, margin: f32) -> f32 {
    let f = e.fin();
    if f >= 1.0 - margin {
        1.0 - (f - (1.0 - margin)) / margin
    } else {
        1.0
    }
}
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java, spikes.
pub(super) fn spikes(
    d: &mut DrawList,
    x: f32,
    y: f32,
    radius: f32,
    length: f32,
    count: i32,
    rotation: f32,
) {
    let step = 360.0 / count as f32;
    let mut v = Vec2::ZERO;
    for i in 0..count {
        v.trns(i as f32 * step + rotation, radius);
        let from = [x + v.x, y + v.y];
        v.set_length(radius + length);
        d.line(from, [x + v.x, y + v.y]);
    }
}
