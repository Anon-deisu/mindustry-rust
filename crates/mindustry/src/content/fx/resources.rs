// Source: core/src/mindustry/content/Fx.java
use super::*;
use crate::{arc::math::Interp, entities::comp::fire_comp::Fire, graphics::Layer};
pub(super) fn load(system: &mut EffectSystem) {
    let definitions: [(i32, &str, f32, EffectRenderer); 4] = [
        (4, "unitCapKill", 80.0, unit_cap_kill),
        (5, "unitEnvKill", 80.0, unit_env_kill),
        (101, "airBubble", 100.0, air_bubble),
        (118, "fireRemove", 70.0, fire_remove),
    ];
    for (id, name, lifetime, renderer) in definitions {
        let mut effect = Effect::new(name, lifetime, 50.0, renderer);
        if id == 101 {
            effect.layer = Layer::FLYING_UNIT_LOW + 1.0;
        }
        system.register_at(id, effect);
    }
}
fn unit_cap_kill(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: Interp::POW4_OUT.apply(e.fout()),
        ..Color::SCARLET
    };
    let size = 10.0 + Interp::POW10_IN.apply(e.fout()) * 25.0;
    let region = e.assets.warning_icon();
    d.sprite(&region.name, e.x, e.y, size, size, 0.0);
}
fn unit_env_kill(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    d.color = Color {
        a: Interp::POW4_OUT.apply(e.fout()),
        ..Color::SCARLET
    };
    let size = 10.0 + Interp::POW10_IN.apply(e.fout()) * 25.0;
    let region = e.assets.cancel_icon();
    d.sprite(&region.name, e.x, e.y, size, size, 0.0);
}
fn air_bubble(e: &mut EffectContainer, d: &mut DrawList, _: &mut LightRenderer, _: &Lighting) {
    Angles::rand_len_vectors(e.id as i64, 1, e.fin() * 12.0, |x, y| {
        let regions = e.assets.bubbles();
        let index = ((regions.len() as f32 * Mathf::curve_margin(e.fin(), 0.11, 0.06)) as usize)
            .min(regions.len() - 1);
        let region = &regions[index];
        d.sprite(
            &region.name,
            e.x + x,
            e.y + y,
            region.width * region.scale,
            region.height * region.scale,
            0.0,
        );
    });
}
fn fire_remove(e: &mut EffectContainer, d: &mut DrawList, l: &mut LightRenderer, s: &Lighting) {
    let Some(regions) = e.assets.fire_regions() else {
        return;
    };
    d.color.a = e.fout();
    let index = (e.rotation + e.fin() * Fire::FRAMES as f32) as i32 % Fire::FRAMES;
    let region = &regions[index as usize];
    d.sprite(
        &region.name,
        e.x + Mathf::random_seed_range(e.y as i32 as i64, 2.0),
        e.y + Mathf::random_seed_range(e.x as i32 as i64, 2.0),
        region.width * region.scale,
        region.height * region.scale,
        0.0,
    );
    l.add(
        s,
        e.x,
        e.y,
        50.0 + Mathf::absin(e.world.time, 5.0, 5.0),
        Pal::LIGHT_FLAME,
        0.6 * e.fout(),
    );
}
