// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{graphics::Layer, world::TILE_SIZE};
pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, EffectRenderer); 32] = [
        (208, "redgeneratespark", 90.0, redgeneratespark),
        (209, "turbinegenerate", 100.0, turbinegenerate),
        (210, "generatespark", 18.0, generatespark),
        (211, "fuelburn", 23.0, fuelburn),
        (212, "incinerateSlag", 34.0, incinerate_slag),
        (213, "coreBurn", 23.0, core_burn),
        (214, "plasticburn", 40.0, plasticburn),
        (215, "conveyorPoof", 35.0, conveyor_poof),
        (219, "pulverizeMedium", 30.0, pulverize_medium),
        (220, "unitMine", 30.0, unit_mine),
        (221, "producesmoke", 12.0, producesmoke),
        (225, "coalSmeltsmoke", 40.0, coal_smeltsmoke),
        (227, "blastsmoke", 26.0, blastsmoke),
        (228, "lava", 18.0, lava),
        (229, "dooropen", 10.0, dooropen),
        (230, "doorclose", 10.0, doorclose),
        (231, "dooropenlarge", 10.0, dooropenlarge),
        (232, "doorcloselarge", 10.0, doorcloselarge),
        (233, "generate", 11.0, generate),
        (234, "mineWallSmall", 50.0, mine_wall_small),
        (235, "mineSmall", 30.0, mine_small),
        (236, "mine", 20.0, mine),
        (237, "mineBig", 30.0, mine_big),
        (238, "mineHuge", 40.0, mine_huge),
        (239, "mineImpact", 90.0, mine_impact),
        (240, "mineImpactWave", 50.0, mine_impact_wave),
        (241, "payloadReceive", 30.0, payload_receive),
        (242, "teleportActivate", 50.0, teleport_activate),
        (243, "teleport", 60.0, teleport),
        (244, "teleportOut", 20.0, teleport_out),
        (245, "ripple", 30.0, ripple),
        (246, "bubble", 20.0, bubble),
    ];
    for (id, name, lifetime, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, 50.0, renderer);
        match id {
            208 | 209 => effect.layer = Layer::BULLET - 1.0,
            245 => effect.layer = Layer::DEBRIS,
            _ => {}
        }
        system.register_at(id, effect);
    }
}

fn generatespark(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::ORANGE_SPARK, Color::GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 5, e.fin() * 8.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 / 2.0)
    });
}

fn fuelburn(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::LIGHT_GRAY, Color::GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 5, e.fin() * 9.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 2.0)
    });
}

fn incinerate_slag(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::SLAG_ORANGE, Color::GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 4, e.finpow() * 5.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 1.7)
    });
}

fn core_burn(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::ACCENT, Color::GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 5, e.fin() * 9.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 / 2.0)
    });
}

fn plasticburn(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::PLASTIC_BURN, Color::GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 5, 3.0 + e.fin() * 5.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout())
    });
}

fn conveyor_poof(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Pal::PLASTIC_BURN, Color::GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 4, 3.0 + e.fin() * 4.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 1.11)
    });
}

fn blastsmoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::LIGHT_GRAY, Color::DARK_GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 12, 1.0 + e.fin() * 23.0, |x, y| {
        circle(d, e.x + x, e.y + y, (2.0 + e.fout() * 6.0) / 2.0)
    });
}

fn lava(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::ORANGE, Color::GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 3, 1.0 + e.fin() * 10.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fslope() * 4.0 / 2.0)
    });
}

fn mine_wall_small(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Color::DARK_GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 2, e.fin() * 6.0, |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() + 0.5)
    });
}

fn pulverize_medium(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Pal::STONE_GRAY;
    Angles::rand_len_vectors(e.id as i64, 5, 3.0 + e.fin() * 8.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() + 0.5, 45.0)
    });
}

fn unit_mine(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Pal::STONE_GRAY, e.finpowdown());
    Angles::rand_len_vectors(e.id as i64, 4, e.fin() * 6.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() * 1.3 + 0.4, 45.0)
    });
}

fn producesmoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Pal::ACCENT, e.fin());
    Angles::rand_len_vectors(e.id as i64, 8, 4.0 + e.fin() * 18.0, |x, y| {
        square(d, e.x + x, e.y + y, 1.0 + e.fout() * 3.0, 45.0)
    });
}

fn mine_small(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Color::LIGHT_GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 3, e.fin() * 5.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() + 0.5, 45.0)
    });
}

fn mine(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Color::LIGHT_GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 6, 3.0 + e.fin() * 6.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() * 2.0, 45.0)
    });
}

fn mine_big(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Color::LIGHT_GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 6, 4.0 + e.fin() * 8.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() * 2.0 + 0.2, 45.0)
    });
}

fn mine_huge(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Color::LIGHT_GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 8, 5.0 + e.fin() * 10.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() * 2.0 + 0.5, 45.0)
    });
}

fn mine_impact(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(e.color, Color::LIGHT_GRAY, e.fin());
    Angles::rand_len_vectors(e.id as i64, 12, 5.0 + e.finpow() * 22.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() * 2.5 + 0.5, 45.0)
    });
}

fn payload_receive(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, Pal::ACCENT, e.fin());
    Angles::rand_len_vectors(e.id as i64, 12, 7.0 + e.fin() * 13.0, |x, y| {
        square(d, e.x + x, e.y + y, e.fout() * 2.1 + 0.5, 45.0)
    });
}

fn dooropen(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.stroke = e.fout() * 1.6;
    super::block::outline_square(d, e.x, e.y, e.rotation * TILE_SIZE / 2.0 + e.fin() * 2.0);
}

fn doorclose(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.stroke = e.fout() * 1.6;
    super::block::outline_square(d, e.x, e.y, e.rotation * TILE_SIZE / 2.0 + e.fout() * 2.0);
}

fn dooropenlarge(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.stroke = e.fout() * 1.6;
    super::block::outline_square(d, e.x, e.y, TILE_SIZE + e.fin() * 2.0);
}

fn doorcloselarge(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.stroke = e.fout() * 1.6;
    super::block::outline_square(d, e.x, e.y, TILE_SIZE + e.fout() * 2.0);
}

fn redgeneratespark(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = Color {
        a: e.fslope(),
        ..Pal::RED_SPARK
    };
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..2 {
        v.trns(rand.random_max(360.0), rand.random_max(e.finpow() * 9.0))
            .add_xy(e.x, e.y);
        circle(d, v.x, v.y, rand.random(1.4, 2.4));
    }
}

fn turbinegenerate(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: e.fslope() * 0.8,
        ..Pal::VENT
    };
    let mut rand = Rand::new(e.id as i64);
    let mut v = Vec2::ZERO;
    for _ in 0..3 {
        v.trns(rand.random_max(360.0), rand.random_max(e.finpow() * 14.0))
            .add_xy(e.x, e.y);
        circle(d, v.x, v.y, rand.random(1.4, 3.4));
    }
}

fn coal_smeltsmoke(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    Angles::rand_len_particles(e.id as i64, 0.2 + e.fin(), 4, 6.3, |x, y, _, out| {
        d.color = lerp(Color::DARK_GRAY, Pal::COAL_BLACK, e.finpowdown());
        circle(d, e.x + x, e.y + y, out * 2.0 + 0.35);
    });
}
fn generate(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::ORANGE, Color::YELLOW, e.fin());
    d.stroke = 1.0;
    super::movement::spikes(d, e.x, e.y, e.fin() * 5.0, 2.0, 8, 0.0);
}
fn mine_impact_wave(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    d.stroke = e.fout() * 1.5;
    Angles::rand_len_vectors(e.id as i64, 12, 4.0 + e.finpow() * e.rotation, |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fout() * 5.0 + 1.0,
        )
    });
    e.scaled(30.0, |b| {
        d.stroke = 5.0 * b.fout();
        ring(d, e.x, e.y, b.finpow() * 28.0);
    });
}
fn teleport_activate(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = e.color;
    e.scaled(8.0, |b| {
        d.stroke = b.fout() * 4.0;
        ring(d, b.x, b.y, 4.0 + b.fin() * 27.0);
    });
    d.stroke = e.fout() * 2.0;
    Angles::rand_len_vectors(e.id as i64, 30, 4.0 + 40.0 * e.fin(), |x, y| {
        line_angle(d, e.x + x, e.y + y, Mathf::angle(x, y), e.fin() * 4.0 + 1.0)
    });
}
fn teleport(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fin() * 2.0;
    ring(d, e.x, e.y, 7.0 + e.fout() * 8.0);
    Angles::rand_len_vectors(e.id as i64, 20, 6.0 + 20.0 * e.fout(), |x, y| {
        line_angle(d, e.x + x, e.y + y, Mathf::angle(x, y), e.fin() * 4.0 + 1.0)
    });
}
fn teleport_out(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.stroke = e.fout() * 2.0;
    ring(d, e.x, e.y, 7.0 + e.fin() * 8.0);
    Angles::rand_len_vectors(e.id as i64, 20, 4.0 + 20.0 * e.fin(), |x, y| {
        line_angle(
            d,
            e.x + x,
            e.y + y,
            Mathf::angle(x, y),
            e.fslope() * 4.0 + 1.0,
        )
    });
}
fn ripple(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    e.lifetime = 30.0 * e.rotation;
    d.color = e.color;
    d.color.mul(1.5);
    d.stroke = e.fout() * 1.4;
    ring(d, e.x, e.y, (2.0 + e.fin() * 4.0) * e.rotation);
}
fn bubble(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = e.color;
    d.color.shift_value(0.1);
    d.stroke = e.fout() + 0.2;
    Angles::rand_len_vectors(e.id as i64, 2, e.rotation * 0.9, |x, y| {
        ring(d, e.x + x, e.y + y, 1.0 + e.fin() * 3.0)
    });
}
