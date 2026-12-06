// Source: core/src/mindustry/entities/effect/SoundEffect.java
use super::{EffectCreation, EffectSystem};
use crate::{arc::math::Rand, audio::SoundId};
use std::{cell::RefCell, rc::Rc};

/// The Sound reference is the declaration's object ID, not a playback name.
pub struct SoundEffect {
    pub sound: SoundId,
    pub min_pitch: f32,
    pub max_pitch: f32,
    pub min_volume: f32,
    pub max_volume: f32,
    pub effect: Option<i32>,
}

impl Default for SoundEffect {
    fn default() -> Self {
        Self {
            sound: -1,
            min_pitch: 0.8,
            max_pitch: 1.2,
            min_volume: 1.0,
            max_volume: 1.0,
            effect: None,
        }
    }
}

impl SoundEffect {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_effect(sound: SoundId, effect: i32) -> Self {
        Self { sound, effect: Some(effect), ..Self::default() }
    }

    pub fn register(self, effects: &mut EffectSystem, name: impl Into<String>) -> i32 {
        effects.register_sound(name, self)
    }

    pub fn play(
        &self,
        random: &mut Rand,
        x: f32,
        y: f32,
        play: &mut dyn FnMut(&mut Rand, SoundId, f32, f32, f32, f32),
    ) {
        let sound = self.sound;
        let pitch = random.random(self.min_pitch, self.max_pitch);
        let volume = random.random(self.min_volume, self.max_volume);
        play(random, sound, x, y, pitch, volume);
    }
}

pub(super) fn init_sound(effects: &mut EffectSystem, id: i32) {
    if effects.definitions[&id].start_delay < 0.0 {
        let EffectCreation::Sound(sound) = &effects.creation[&id] else { unreachable!() };
        let child = sound.borrow().effect.unwrap();
        let delay = effects.definitions[&child].start_delay;
        effects.definitions.get_mut(&id).unwrap().start_delay = delay;
    }
}

/// Time.run captures this SoundEffect and the position. The Sound and both
/// random ranges are read when the original task executes, not when queued.
#[derive(Clone)]
pub struct SoundEffectTask {
    pub effect: Rc<RefCell<SoundEffect>>,
    pub x: f32,
    pub y: f32,
}

impl SoundEffectTask {
    pub fn run(
        self,
        random: &mut Rand,
        services: &mut crate::core::runtime_context::RuntimeServices<'_>,
    ) {
        self.effect.borrow().play(random, self.x, self.y, &mut |random, sound, x, y, pitch, volume| {
            services.logic_sound_at(random, sound, x, y, pitch, volume, true);
        });
    }
}
