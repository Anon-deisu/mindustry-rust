// Source: core/src/mindustry/core/NetClient.java (effect and effectReliable)
// Source: core/src/mindustry/entities/Effect.java (at/create/add)
use crate::{
    arc::graphics::Color,
    core::{Logic, runtime_context::RuntimeServices},
    entities::effect::{EffectData, EffectSpawn, strong_position_parent},
    io::type_io::Object,
};
use std::rc::Rc;

/// The generated receiver has already read the unsigned effect ID, color and
/// complete Object. Retain that same Object and its content/entity/array handles
/// until EffectState is reset, including while a startDelay task owns the spawn.
pub fn receive_effect(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    effect: u16,
    x: f32,
    y: f32,
    rotation: f32,
    color: Color,
    data: Object,
) {
    let effect = i32::from(effect);
    // TypeIO.readEffect -> Effect.get returns null past Effect.all.size;
    // NetClient.effect explicitly ignores that null reference.
    if effect >= logic.effects.definition_id_limit() {
        return;
    }
    if services.headless {
        return;
    }
    let parent = match &data {
        Object::Unit(reference) => Some(reference.id()),
        Object::Building(reference) => Some(reference.id()),
        _ => None,
    };
    let data: Option<EffectData> = match data {
        Object::Null => None,
        value => Some(Rc::new(value)),
    };
    // This aliases only the data handle. Parent resolution reads the actual
    // World/UnitWorld, and never a copied Unit or Building body.
    let parent_data = data.as_ref().map(Rc::clone);
    logic.effects.create(
        EffectSpawn { effect, x, y, rotation, color, data, parent },
        services.effect_viewport.unwrap(),
        false,
        services.settings.get_bool_or("effects", true),
        &logic.world.timers,
        |_| parent_data.as_ref().and_then(|data| {
            strong_position_parent(data, &logic.world, &logic.units, None)
        }),
        |random, sound, x, y, pitch, volume| {
            services.logic_sound_at(random, sound, x, y, pitch, volume, true);
        },
    );
}
