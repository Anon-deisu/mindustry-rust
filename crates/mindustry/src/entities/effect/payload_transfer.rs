// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
use super::{Effect, EffectContainer, EffectSystem};
use crate::{
    graphics::{
        DrawList, Layer,
        light_renderer::{LightRenderer, Lighting},
    },
    world::blocks::payloads::payload_mass_driver::PayloadMassDriverData,
};

/// Each PayloadMassDriver owns its original anonymous transfer effect.
pub fn register(system: &mut EffectSystem, name: &str, lifetime: f32) -> i32 {
    let mut effect = Effect::new(name, lifetime, 600.0, render);
    effect.layer = Layer::FLYING_UNIT_LOW - 1.0;
    system.register(effect)
}

fn render(
    effect: &mut EffectContainer<'_>,
    draw: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
    let Some(data) = effect.data.as_ref() else {
        return;
    };
    let Ok(data) = data.clone().downcast::<PayloadMassDriverData>() else {
        return;
    };
    // The draw owner immediately resumes this same effect with its mutable
    // canonical Payload, retaining the submitted draw state and command order.
    draw.defer_payload_transfer(data, effect.fin(), effect.rotation);
}
