// Source: core/src/mindustry/audio/SoundControl.java
//! Source-order music selection over the application's real rule containers.
use mindustry::{
    audio::{MusicAssets, MusicBackend, MusicId, MusicKind, MusicSelection, SoundControl},
    game::{GameState, Rules},
    type_::Planet,
};
use std::borrow::Cow;

pub(crate) fn resolve_tracks<B: MusicAssets>(
    kind: MusicKind,
    assets: &mut B,
    rules: &mut Rules,
    planet: &Planet,
) -> Option<Cow<'static, [MusicId]>> {
    // Upstream getBossMusic intentionally reads darkMusic, not bossMusic.
    let (rule, planet) = match kind {
        MusicKind::Ambient => (&mut rules.ambient_music, &planet.ambient_music),
        MusicKind::Dark | MusicKind::Boss => (&mut rules.dark_music, &planet.dark_music),
    };
    if let Some(containers) = rule {
        return Some(Cow::Owned(containers.iter_mut().filter_map(|music| {
            music.get(|name| SoundControl::find_music(Some(name), assets))
        }).collect()));
    }
    planet.as_ref().map(|names| Cow::Owned(names.iter().map(|name| {
        // Planet playlists contain actual generated Music fields.
        assets.loaded_music(name).unwrap()
    }).collect()))
}

pub(crate) fn wave_music<B: MusicAssets + MusicBackend>(
    control: &mut SoundControl,
    audio: &mut B,
    state: &mut GameState,
    planet: &Planet,
    core_health_fraction: Option<f32>,
    music_volume_percent: i32,
    boss_spawned: bool,
) {
    let frame = MusicSelection {
        disable_music: state.rules.borrow().disable_music,
        has_boss: state.boss().is_some(),
        core_health_fraction,
        wave: state.wave,
        enemies: state.enemies,
        music_volume_percent,
        rule_music_volume: state.rules.borrow().music_volume,
        ambient_music: None,
        dark_music: None,
        boss_music: None,
    };
    control.on_wave_music_with(audio, boss_spawned, &frame, |kind, audio| {
        resolve_tracks(kind, audio, &mut state.rules.borrow_mut(), planet)
    });
}
