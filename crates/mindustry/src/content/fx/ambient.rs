// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{arc::math::Interp, content::Liquids, graphics::Layer};
pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, EffectRenderer); 27] = [
        (117, "burning", 35.0, burning),
        (119, "fire", 50.0, fire),
        (121, "fireSmoke", 35.0, fire_smoke),
        (122, "neoplasmHeal", 120.0, neoplasm_heal),
        (123, "steam", 35.0, steam),
        (124, "ventSteam", 140.0, vent_steam),
        (126, "fluxVapor", 140.0, flux_vapor),
        (127, "corrosionVapor", 50.0, corrosion_vapor),
        (130, "fireballsmoke", 25.0, fireballsmoke),
        (131, "ballfire", 25.0, ballfire),
        (132, "freezing", 40.0, freezing),
        (133, "melting", 40.0, melting),
        (134, "wet", 80.0, wet),
        (135, "muddy", 80.0, muddy),
        (136, "sapped", 40.0, sapped),
        (137, "electrified", 40.0, electrified),
        (138, "sporeSlowed", 40.0, spore_slowed),
        (139, "oily", 42.0, oily),
        (140, "overdriven", 20.0, overdriven),
        (141, "overclocked", 50.0, overclocked),
        (153, "steamCoolSmoke", 35.0, steam_cool_smoke),
        (154, "smokePuff", 30.0, smoke_puff),
        (176, "regenParticle", 100.0, regen_particle),
        (177, "regenSuppressParticle", 35.0, regen_suppress_particle),
        (179, "surgeCruciSmoke", 160.0, surge_cruci_smoke),
        (180, "neoplasiaSmoke", 280.0, neoplasia_smoke),
        (181, "heatReactorSmoke", 180.0, heat_reactor_smoke),
    ];
    for (id, name, lifetime, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, 50.0, renderer);
        match id {
            122 => {
                effect.follow_parent = true;
                effect.rot_with_parent = true;
                effect.layer = Layer::BULLET - 2.0;
            }
            124 => effect.layer = Layer::DARKNESS - 1.0,
            126 => effect.layer = Layer::BULLET - 1.0,
            _ => {}
        }
        system.register_at(id, effect);
    }
}

fn burning(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::LIGHT_FLAME, Pal::DARK_FLAME, e.fin());
    Angles::rand_len_vectors(e.id as i64, 3, 2.0 + e.fin() * 7.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.1 + e.fout() * 1.4)
    });
}

fn fire_smoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 1, 2.0 + e.fin() * 7.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.2 + e.fslope() * 1.5)
    });
}

fn neoplasm_heal(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::NEOPLASM1, Pal::NEOPLASM2, e.fin());
    Angles::rand_len_vectors(e.id as i64, 1, e.fin() * 3.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.2 + e.fslope() * 2.0)
    });
}

fn steam(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color::LIGHT_GRAY;
    Angles::rand_len_vectors(e.id as i64, 2, 2.0 + e.fin() * 7.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.2 + e.fslope() * 1.5)
    });
}

fn fireballsmoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 1, 2.0 + e.fin() * 7.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.2 + e.fout() * 1.5)
    });
}

fn ballfire(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::LIGHT_FLAME, Pal::DARK_FLAME, e.fin());
    Angles::rand_len_vectors(e.id as i64, 2, 2.0 + e.fin() * 7.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.2 + e.fout() * 1.5)
    });
}

fn freezing(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.world.liquids.resolve(&e.world.processors.registry.liquid_builtin_reference(Liquids::CRYOFLUID)).color;
    Angles::rand_len_vectors(e.id as i64, 2, 1.0 + e.fin() * 2.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 1.2)
    });
}

fn melting(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(
        e.world.liquids.resolve(&e.world.processors.registry.liquid_builtin_reference(Liquids::SLAG)).color,
        Color::WHITE,
        e.fout() / 5.0 + Mathf::random_seed_range(e.id as i64, 0.12),
    );
    Angles::rand_len_vectors(e.id as i64, 2, 1.0 + e.fin() * 3.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.2 + e.fout() * 1.2)
    });
}

fn oily(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.world.liquids.resolve(&e.world.processors.registry.liquid_builtin_reference(Liquids::OIL)).color;
    Angles::rand_len_vectors(e.id as i64, 2, 1.0 + e.fin() * 2.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout())
    });
}

fn sapped(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::SAP;
    Angles::rand_len_vectors(e.id as i64, 2, 1.0 + e.fin() * 2.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fslope() * 1.1, 45.0)
    });
}

fn electrified(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::HEAL;
    Angles::rand_len_vectors(e.id as i64, 2, 1.0 + e.fin() * 2.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fslope() * 1.1, 45.0)
    });
}

fn wet(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.world.liquids.resolve(&e.world.processors.registry.liquid_builtin_reference(Liquids::WATER)).color;
    d.color.a = (e.fin() * 2.0).clamp(0.0, 1.0);
    circle(d, e.x, e.y, e.fout());
}

fn muddy(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::MUDDY;
    d.color.a = (e.fin() * 2.0).clamp(0.0, 1.0);
    circle(d, e.x, e.y, e.fout());
}

fn surge_cruci_smoke(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::SLAG_ORANGE;
    d.color.a = 0.6;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..3 {
        let len = rand.random_max(6.0);
        let rotation = rand.range(40.0) + e.rotation;
        e.scaled(e.lifetime * rand.random(0.3, 1.0), |b| {
            v.trns(rotation, len * b.finpow());
            circle(d, e.x + v.x, e.y + v.y, 2.0 * b.fslope() + 0.2);
        });
    }
}

fn neoplasia_smoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::NEOPLASM_MID;
    d.color.a = 0.6;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..6 {
        let len = rand.random_max(10.0);
        let rotation = rand.range(120.0) + e.rotation;
        e.scaled(e.lifetime * rand.random(0.3, 1.0), |b| {
            v.trns(rotation, len * b.finpow());
            circle(d, e.x + v.x, e.y + v.y, 3.3 * b.fslope() + 0.2);
        });
    }
}

fn heat_reactor_smoke(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Color::GRAY;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..5 {
        let len = rand.random_max(6.0);
        let rotation = rand.range(50.0) + e.rotation;
        e.scaled(e.lifetime * rand.random(0.3, 1.0), |b| {
            d.color.a = 0.9 * b.fout();
            v.trns(rotation, len * b.finpow());
            circle(d, e.x + v.x, e.y + v.y, 2.4 * b.fin() + 0.6);
        });
    }
}

fn fire(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    d.color = lerp(Pal::LIGHT_FLAME, Pal::DARK_FLAME, e.fin());
    Angles::rand_len_vectors(e.id as i64, 2, 2.0 + e.fin() * 9.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.2 + e.fslope() * 1.5)
    });
    d.color = Color::WHITE;
    l.add(s, e.x, e.y, 20.0 * e.fslope(), Pal::LIGHT_FLAME, 0.5);
}
fn vent_steam(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Pal::VENT2, e.fin());
    d.color.a = e.fslope() * 0.78;
    let length = 3.0 + e.finpow() * 10.0;
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    let mut i = 0;
    while i < rand.random_int(3, 5) {
        v.trns(rand.random_max(360.0), rand.random_max(length));
        circle(
            d,
            e.x + v.x,
            e.y + v.y,
            rand.random(1.2, 3.5) + e.fslope() * 1.1,
        );
        i += 1;
    }
}
fn flux_vapor(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: e.fout() * 0.7,
        ..e.color
    };
    Angles::rand_len_vectors(e.id as i64, 2, 3.0 + e.finpow() * 10.0, |x, y| {
        circle(d, e.x + x, e.y + y, 0.6 + e.fin() * 5.0)
    });
}
fn corrosion_vapor(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: Interp::POW2_OUT.apply(e.fslope()) * 0.5,
        ..e.color
    };
    Angles::rand_len_vectors(e.id as i64, 2, 8.0 + e.finpow() * 3.0, |x, y| {
        circle(d, e.x + x, e.y + y, 3.0)
    });
}
fn spore_slowed(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::SPORE;
    circle(d, e.x, e.y, e.fslope() * 1.1);
}
fn overdriven(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    Angles::rand_len_vectors(e.id as i64, 2, 1.0 + e.fin() * 2.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() * 2.3 + 0.5, 0.0)
    });
}
fn overclocked(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    square(d, e.x, e.y, e.fslope() * 2.0, 45.0);
}
fn steam_cool_smoke(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(
        Pal::WATER,
        Color::LIGHT_GRAY,
        Interp::POW2_OUT.apply(e.fin()),
    );
    d.color.a = Interp::POW3_OUT.apply(e.fout());
    Angles::rand_len_vectors_angle(
        e.id as i64,
        4,
        e.finpow() * 7.0,
        e.rotation,
        30.0,
        |x, y| {
            circle(
                d,
                e.x + x,
                e.y + y,
                e.fout().max(1.0_f32.min(e.fin() * 8.0)) * 2.8,
            )
        },
    );
}
fn smoke_puff(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    Angles::rand_len_vectors(e.id as i64, 6, 4.0 + 30.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 3.0);
        circle(d, e.x + x / 2.0, e.y + y / 2.0, e.fout());
    });
}
fn regen_particle(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::REGEN;
    square(d, e.x, e.y, e.fslope() * 1.5 + 0.14, 45.0);
}
fn regen_suppress_particle(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(e.color, Color::WHITE, e.fin());
    d.stroke = e.fout() * 1.4 + 0.5;
    Angles::rand_len_vectors(e.id as i64, 4, 17.0 * e.fin(), |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fslope() * 3.0 + 0.5,
        )
    });
}
