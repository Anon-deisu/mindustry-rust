// Source: core/src/mindustry/content/Fx.java; construction IDs 11, 69, 84, 105.
use super::*;
pub(super) fn load(system: &mut EffectSystem) {
    for (id, name, lifetime, render) in [
        (11, "pointHit", 8.0, point_hit as EffectRenderer),
        (69, "greenCloud", 80.0, green_cloud as EffectRenderer),
        (
            84,
            "hitFlamePlasma",
            14.0,
            hit_flame_plasma as EffectRenderer,
        ),
        (
            105,
            "blastExplosion",
            22.0,
            blast_explosion as EffectRenderer,
        ),
    ] {
        system.register_at(id, Effect::new(name, lifetime, 50.0, render));
    }
}
fn point_hit(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = lerp(Color::WHITE, e.color, e.fin());
    d.stroke = e.fout() + 0.2;
    ring(d, e.x, e.y, e.fin() * 6.0);
}
fn green_cloud(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Pal::HEAL;
    Angles::rand_len_particles(e.id as i64, e.fin(), 7, 9.0, |x, y, _fin, fout| {
        circle(d, e.x + x, e.y + y, 5.0 * fout)
    });
}
fn hit_flame_plasma(
    e: &mut EffectContainer,
    d: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    d.color = lerp(Color::WHITE, Pal::HEAL, e.fin());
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
fn blast_explosion(
    e: &mut EffectContainer,
    d: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    d.color = Pal::MISSILE_YELLOW;
    e.scaled(6.0, |scaled| {
        d.stroke = 3.0 * scaled.fout();
        ring(d, e.x, e.y, 3.0 + scaled.fin() * 15.0);
    });
    d.color = Color::GRAY;
    Angles::rand_len_vectors(e.id as i64, 5, 2.0 + 23.0 * e.finpow(), |x, y| {
        circle(d, e.x + x, e.y + y, e.fout() * 4.0 + 0.5)
    });
    d.color = Pal::MISSILE_YELLOW_BACK;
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
    lights.add(
        lighting,
        e.x,
        e.y,
        45.0,
        Pal::MISSILE_YELLOW_BACK,
        0.8 * e.fout(),
    );
}
