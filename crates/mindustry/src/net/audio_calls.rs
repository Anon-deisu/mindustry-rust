// Source: core/src/mindustry/core/NetClient.java
//! Client sound RPC bodies use the live sound registry and native playback host.
use crate::{
    arc::math::{Mathf, Rand},
    audio::SoundId,
    core::runtime_context::RuntimeServices,
};

/// `sound` is the object resolved by generated Sounds.getSound at decode time.
/// The global RPC deliberately bypasses Sound's per-frame playback limiter.
pub fn sound(
    random: &mut Rand,
    services: &mut RuntimeServices<'_>,
    sound: SoundId,
    volume: f32,
    pitch: f32,
    pan: f32,
) {
    if services.headless {
        return;
    }
    let volume = Mathf::clamp_range(volume, 0.0, 8.0) * services.logic_sfx_volume();
    services.logic_sound_global(
        random, sound, volume, Mathf::clamp_range(pitch, 0.0, 20.0), pan, false,
    );
}

/// Sound.at retains native listener attenuation, panning and frame limiting.
pub fn sound_at(
    random: &mut Rand,
    services: &mut RuntimeServices<'_>,
    sound: SoundId,
    x: f32,
    y: f32,
    volume: f32,
    pitch: f32,
) {
    if services.headless {
        return;
    }
    services.logic_sound_at(
        random, sound, x, y, Mathf::clamp_range(pitch, 0.0, 20.0),
        Mathf::clamp_range(volume, 0.0, 4.0), true,
    );
}

/// A null wire string does nothing; a non-null unresolved name passes None to
/// SoundControl, allowing the original interrupt/stop-current behavior.
pub fn play_music(
    random: &mut Rand,
    services: &mut RuntimeServices<'_>,
    music_name: Option<&[u16]>,
    interrupt: bool,
    rule_music_volume: f32,
) {
    let Some(music_name) = music_name else { return; };
    if services.headless {
        return;
    }
    let music = services.logic_find_music(music_name);
    services.logic_play_music(random, music, interrupt, rule_music_volume);
}
