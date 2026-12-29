// Source: core/src/mindustry/content/UnitTypes.java
use crate::{
    entities::effect::{EffectSystem, ExplosionEffect, WaveEffect},
    graphics::Pal,
};

/// Keep WaveEffect.init deferred until first use, as for block effects.
pub(super) fn tech_wave(lifetime: f32, size: f32, stroke: f32) -> WaveEffect {
    let mut effect = WaveEffect::new();
    effect.color_from = Pal::TECH_BLUE;
    effect.color_to = Pal::TECH_BLUE;
    effect.size_to = size;
    effect.lifetime = lifetime;
    effect.stroke_from = stroke;
    effect
}

pub(super) fn register_explosion(
    effects: &mut EffectSystem,
    name: &str,
    lifetime: f32,
    mut explosion: ExplosionEffect,
) -> i32 {
    explosion.lifetime = lifetime;
    explosion.register(effects, name)
}
