// Source: core/src/mindustry/audio/SoundControl.java
use super::{MusicId, SoundBackend, SoundId};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub trait MusicBackend {
    fn music_play(&mut self, music: MusicId);
    fn music_stop(&mut self, music: MusicId);
    fn music_is_playing(&self, music: MusicId) -> bool;
    fn music_set_looping(&mut self, music: MusicId, looping: bool);
    fn music_set_volume(&mut self, music: MusicId, volume: f32);
    fn sound_bus_play(&mut self);
    fn sound_bus_stop(&mut self);
    fn music_bus_play(&mut self);
    fn sound_bus_set_paused(&mut self, paused: bool);
    fn setup_lowpass_filter(&mut self, frequency: f32, resonance: f32);
    fn fade_lowpass_wet(&mut self, wet: f32, seconds: f32);
    fn random_chance(&mut self, chance: f64) -> bool;
    fn random_index(&mut self, length: usize) -> usize;
    fn random_range(&mut self, minimum: f32, maximum: f32) -> f32;
}

pub trait MusicAssets {
    fn loaded_music_utf16(&self, name: &[u16]) -> Option<MusicId>;
    fn has_ordered_mods(&self) -> bool;
    fn audio_path_utf16(&self, name: &[u16]) -> Option<Vec<u16>>;
    fn load_music_utf16(&mut self, name: &[u16]) -> MusicId;

    fn loaded_music(&self, name: &str) -> Option<MusicId> {
        self.loaded_music_utf16(&name.encode_utf16().collect::<Vec<_>>())
    }
    fn audio_path(&self, name: &str) -> Option<String> {
        self.audio_path_utf16(&name.encode_utf16().collect::<Vec<_>>())
            .map(|path| String::from_utf16(&path).unwrap())
    }
    fn load_music(&mut self, name: &str) -> MusicId {
        self.load_music_utf16(&name.encode_utf16().collect::<Vec<_>>())
    }
}

/// A read-only projection of the game/UI/settings needed by the original audio controller.
pub struct MusicFrame<'a> {
    pub delta: f32,
    pub tick: f32,
    pub now_millis: i64,
    pub is_game: bool,
    pub is_menu: bool,
    pub is_paused: bool,
    pub dialog_shown: bool,
    pub editor: bool,
    pub editor_shown: bool,
    pub planet_shown: bool,
    pub menu_music: Option<MusicId>,
    pub editor_music: Option<MusicId>,
    pub planet_launch_music: Option<MusicId>,
    pub disable_music: bool,
    pub always_play_music: bool,
    pub has_boss: bool,
    pub core_health_fraction: Option<f32>,
    pub wave: i32,
    pub enemies: i32,
    pub music_volume_percent: i32,
    pub rule_music_volume: f32,
    pub ambient_volume_percent: i32,
    /// Rule overrides are resolved before planet overrides by the caller.
    pub ambient_music: Option<&'a [MusicId]>,
    pub dark_music: Option<&'a [MusicId]>,
    pub boss_music: Option<&'a [MusicId]>,
}

/// The original getAmbientMusic/getDarkMusic/getBossMusic branch selected now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MusicKind {
    Ambient,
    Dark,
    Boss,
}

/// Current gameplay values used when choosing or starting music. Delayed
/// callbacks need no invented UI state, frame delta, or animation clock.
pub struct MusicSelection<'a> {
    pub disable_music: bool,
    pub has_boss: bool,
    pub core_health_fraction: Option<f32>,
    pub wave: i32,
    pub enemies: i32,
    pub music_volume_percent: i32,
    pub rule_music_volume: f32,
    pub ambient_music: Option<&'a [MusicId]>,
    pub dark_music: Option<&'a [MusicId]>,
    pub boss_music: Option<&'a [MusicId]>,
}
impl MusicSelection<'_> {
    pub fn volume_multiplier(&self) -> f32 {
        self.music_volume_percent as f32 / 100.0 * self.rule_music_volume.clamp(0.0, 1.0)
    }
}
impl<'a> MusicFrame<'a> {
    pub fn selection(&self) -> MusicSelection<'a> {
        MusicSelection {
            disable_music: self.disable_music,
            has_boss: self.has_boss,
            core_health_fraction: self.core_health_fraction,
            wave: self.wave,
            enemies: self.enemies,
            music_volume_percent: self.music_volume_percent,
            rule_music_volume: self.rule_music_volume,
            ambient_music: self.ambient_music,
            dark_music: self.dark_music,
            boss_music: self.boss_music,
        }
    }
    pub fn volume_multiplier(&self) -> f32 {
        self.selection().volume_multiplier()
    }
}

#[derive(Debug, Clone, Default)]
pub struct SoundData {
    pub volume: f32,
    pub pitch: f32,
    pub total: f32,
    pub sum_x: f32,
    pub sum_y: f32,
    pub sound_id: i32,
    pub cur_volume: f32,
    pub total_volume: f32,
    pub sound: SoundId,
}

impl SoundData {
    pub fn accumulate(&mut self, base_volume: f32, x: f32, y: f32, volume: f32, pitch: f32) {
        let vol = base_volume * volume;
        self.volume = (self.volume + vol).clamp(0.0, 1.0);
        self.pitch += pitch * vol;
        self.total += base_volume;
        self.total_volume += vol;
        self.sum_x += x * base_volume;
        self.sum_y += y * base_volume;
    }

    pub fn clear_accumulation(&mut self) {
        self.pitch = 0.0;
        self.volume = 0.0;
        self.total = 0.0;
        self.total_volume = 0.0;
        self.sum_x = 0.0;
        self.sum_y = 0.0;
    }
}

#[derive(Debug)]
pub struct SoundControl {
    pub fin_time: f32,
    pub fout_time: f32,
    pub music_interval: f32,
    pub music_chance: f32,
    pub music_wave_chance: f32,
    pub ambient_music: Vec<MusicId>,
    pub dark_music: Vec<MusicId>,
    pub boss_music: Vec<MusicId>,
    pub last_random_played: Option<MusicId>,
    pub last_played: i64,
    current: Option<MusicId>,
    pub fade: f32,
    silenced: bool,
    keep_silent: bool,
    was_playing: bool,
    last_filter_tick: f32,
    pub sounds: BTreeMap<SoundId, SoundData>,
    pub ambient: super::building_ambient_control::AmbientSources,
}

impl Default for SoundControl {
    fn default() -> Self {
        Self {
            fin_time: 120.0,
            fout_time: 120.0,
            music_interval: 3.0 * 60.0 * 60.0,
            music_chance: 0.8,
            music_wave_chance: 0.46,
            ambient_music: Vec::new(),
            dark_music: Vec::new(),
            boss_music: Vec::new(),
            last_random_played: None,
            last_played: 0,
            current: None,
            fade: 0.0,
            silenced: false,
            keep_silent: false,
            was_playing: false,
            last_filter_tick: 0.0,
            sounds: BTreeMap::new(),
            ambient: super::building_ambient_control::AmbientSources::default(),
        }
    }
}

impl SoundControl {
    pub fn find_music(name: Option<&str>, assets: &mut impl MusicAssets) -> Option<MusicId> {
        let name = name?;
        Self::find_music_utf16(Some(&name.encode_utf16().collect::<Vec<_>>()), assets)
    }
    /// PrintI.toString returns Java UTF-16. Keep those exact keys through asset
    /// lookup and FileTree, including unpaired surrogate code units.
    pub fn find_music_utf16(name: Option<&[u16]>, assets: &mut impl MusicAssets) -> Option<MusicId> {
        let name = name?;
        let suffix = |value: &str| {
            name.iter().copied().chain(value.encode_utf16()).collect::<Vec<_>>()
        };
        let path = |extension: &str| {
            "music/".encode_utf16().chain(name.iter().copied())
                .chain(extension.encode_utf16()).collect::<Vec<_>>()
        };
        for candidate in [name.to_vec(), suffix(".ogg"), suffix(".mp3"), path(".ogg"), path(".mp3")] {
            if let Some(music) = assets.loaded_music_utf16(&candidate) {
                return Some(music);
            }
        }
        if assets.has_ordered_mods() {
            assets.audio_path_utf16(&path(""))?;
            return Some(assets.load_music_utf16(name));
        }
        None
    }
    pub fn current(&self) -> Option<MusicId> {
        self.current
    }
    pub fn keep_silent(&mut self) {
        self.keep_silent = true;
    }
    pub fn is_playing(&self, audio: &impl MusicBackend) -> bool {
        self.current.is_some_and(|id| audio.music_is_playing(id))
    }

    pub fn stop(&mut self, audio: &mut impl MusicBackend) {
        self.silenced = true;
        if let Some(current) = self.current.take() {
            audio.music_stop(current);
            self.fade = 0.0;
        }
    }

    pub fn reset(&mut self, audio: &mut impl MusicBackend, now_millis: i64) {
        self.last_played = now_millis;
        audio.sound_bus_stop();
        audio.sound_bus_play();
        self.ambient.reset();
    }

    pub fn reload(&mut self, mut music: impl FnMut(&str) -> MusicId) {
        self.current = None;
        self.fade = 0.0;
        self.ambient_music = ["game1", "game3", "game6", "game8", "game9", "fine"]
            .map(&mut music)
            .to_vec();
        self.dark_music = ["game2", "game5", "game7", "game4"]
            .map(&mut music)
            .to_vec();
        self.boss_music = ["boss1", "boss2", "game2", "game5"]
            .map(&mut music)
            .to_vec();
    }

    pub fn update(
        &mut self,
        audio: &mut (impl MusicBackend + SoundBackend),
        frame: &MusicFrame<'_>,
    ) {
        self.update_with(audio, frame, |kind, _| {
            match kind {
                MusicKind::Ambient => frame.ambient_music,
                MusicKind::Dark => frame.dark_music,
                MusicKind::Boss => frame.boss_music,
            }.map(Cow::Borrowed)
        });
    }

    pub fn update_with<'a, B: MusicBackend + SoundBackend>(
        &mut self,
        audio: &mut B,
        frame: &MusicFrame<'_>,
        mut resolve: impl FnMut(MusicKind, &mut B) -> Option<Cow<'a, [MusicId]>>,
    ) {
        if self.current.is_some_and(|id| !audio.music_is_playing(id)) {
            self.current = None;
            self.fade = 0.0;
        }
        if frame.tick - self.last_filter_tick >= 30.0 || frame.tick < self.last_filter_tick {
            self.last_filter_tick = frame.tick;
            audio.fade_lowpass_wet(
                if frame.is_game && frame.dialog_shown {
                    1.0
                } else {
                    0.0
                },
                0.4,
            );
        }
        if frame.is_game != self.was_playing {
            self.was_playing = frame.is_game;
            if frame.is_game {
                audio.sound_bus_play();
                audio.setup_lowpass_filter(500.0, 1.0);
            } else {
                audio.sound_bus_stop();
                audio.music_bus_play();
                audio.sound_bus_play();
            }
        }
        audio.sound_bus_set_paused(frame.is_paused);
        if self.keep_silent {
            self.keep_silent = false;
            self.stop(audio);
        } else if frame.is_menu {
            self.silenced = false;
            self.play(
                audio,
                if frame.planet_shown {
                    frame.planet_launch_music
                } else if frame.editor_shown {
                    frame.editor_music
                } else {
                    frame.menu_music
                },
                frame,
            );
        } else if frame.editor {
            self.silenced = false;
            self.play(audio, frame.editor_music, frame);
        } else {
            self.play(audio, None, frame);
            if !frame.disable_music {
                if frame.always_play_music {
                    if self.current.is_none() {
                        self.play_random_with(audio, &frame.selection(), &mut resolve);
                    }
                } else if (frame.now_millis - self.last_played) as f32
                    > 1000.0 * self.music_interval / 60.0
                    && audio.random_chance(self.music_chance as f64)
                {
                    self.last_played = frame.now_millis;
                    self.play_random_with(audio, &frame.selection(), &mut resolve);
                }
            }
        }
        self.update_loops(audio, frame);
    }

    pub fn play_music(
        &mut self,
        audio: &mut impl MusicBackend,
        music: Option<MusicId>,
        interrupt: bool,
        music_volume_percent: i32,
        rule_music_volume: f32,
    ) {
        if interrupt {
            if let Some(current) = self.current.take() {
                audio.music_stop(current);
            }
        }
        self.play_once(audio, music, music_volume_percent, rule_music_volume);
        if self.current == music {
            self.silenced = true;
        }
    }

    pub fn is_dark(audio: &mut impl MusicBackend, frame: &MusicSelection<'_>) -> bool {
        if frame
            .core_health_fraction
            .is_some_and(|health| health < 0.85)
        {
            return true;
        }
        let wave_chance = ((((frame.wave as f32 - 17.0) / 19.0) as f64).log10() + 1.0) as f32 / 4.0;
        audio.random_chance(wave_chance as f64)
            || audio.random_chance((frame.enemies as f32 / 70.0 + 0.1) as f64)
    }

    pub fn play_random(&mut self, audio: &mut impl MusicBackend, frame: &MusicSelection<'_>) {
        self.play_random_with(audio, frame, |kind, _| {
            match kind {
                MusicKind::Ambient => frame.ambient_music,
                MusicKind::Dark => frame.dark_music,
                MusicKind::Boss => frame.boss_music,
            }.map(Cow::Borrowed)
        });
    }

    /// Resolve a rule/planet override only after the source chooses its music
    /// branch. MusicContainer.get may load an asset, so resolution cannot be
    /// moved before isDark or the wave-music chance.
    pub fn play_random_with<'a, B: MusicBackend>(
        &mut self,
        audio: &mut B,
        frame: &MusicSelection<'_>,
        mut resolve: impl FnMut(MusicKind, &mut B) -> Option<Cow<'a, [MusicId]>>,
    ) {
        let kind = if frame.has_boss {
            MusicKind::Boss
        } else if Self::is_dark(audio, frame) {
            MusicKind::Dark
        } else {
            MusicKind::Ambient
        };
        self.play_kind(audio, frame, kind, &mut resolve);
    }

    fn play_kind<'a, B: MusicBackend>(
        &mut self,
        audio: &mut B,
        frame: &MusicSelection<'_>,
        kind: MusicKind,
        resolve: &mut impl FnMut(MusicKind, &mut B) -> Option<Cow<'a, [MusicId]>>,
    ) {
        let override_tracks = resolve(kind, audio);
        let tracks = override_tracks.as_deref().unwrap_or(match kind {
            MusicKind::Ambient => &self.ambient_music,
            MusicKind::Dark => &self.dark_music,
            MusicKind::Boss => &self.boss_music,
        });
        let music = Self::random_except(audio, tracks, self.last_random_played);
        self.play_once(audio, music, frame.music_volume_percent, frame.rule_music_volume);
    }

    pub fn on_wave_music(
        &mut self,
        audio: &mut impl MusicBackend,
        boss_spawned: bool,
        frame: &MusicSelection<'_>,
    ) {
        self.on_wave_music_with(audio, boss_spawned, frame, |kind, _| {
            match kind {
                MusicKind::Ambient => frame.ambient_music,
                MusicKind::Dark => frame.dark_music,
                MusicKind::Boss => frame.boss_music,
            }.map(Cow::Borrowed)
        });
    }

    pub fn on_wave_music_with<'a, B: MusicBackend>(
        &mut self,
        audio: &mut B,
        boss_spawned: bool,
        frame: &MusicSelection<'_>,
        mut resolve: impl FnMut(MusicKind, &mut B) -> Option<Cow<'a, [MusicId]>>,
    ) {
        if frame.disable_music {
            return;
        }
        if boss_spawned {
            self.play_kind(audio, frame, MusicKind::Boss, &mut resolve);
        } else if audio.random_chance(self.music_wave_chance as f64) {
            self.play_random_with(audio, frame, resolve);
        }
    }

    fn random_except(
        audio: &mut impl MusicBackend,
        tracks: &[MusicId],
        except: Option<MusicId>,
    ) -> Option<MusicId> {
        if tracks.is_empty() {
            return None;
        }
        if except.is_none() {
            return Some(tracks[audio.random_index(tracks.len())]);
        }
        if tracks.len() == 1 {
            return Some(tracks[0]);
        }
        let except_index = except.and_then(|id| tracks.iter().position(|&m| m == id));
        let index = if let Some(except_index) = except_index {
            let index = audio.random_index(tracks.len() - 1);
            if index >= except_index {
                index + 1
            } else {
                index
            }
        } else {
            audio.random_index(tracks.len())
        };
        Some(tracks[index])
    }

    pub fn play(
        &mut self,
        audio: &mut impl MusicBackend,
        music: Option<MusicId>,
        frame: &MusicFrame<'_>,
    ) {
        if frame.music_volume_percent <= 0 {
            if let Some(current) = self.current {
                audio.music_set_volume(current, 0.0);
            }
            self.fade = 0.0;
            return;
        }
        if let Some(current) = self.current {
            audio.music_set_volume(current, self.fade * frame.volume_multiplier());
        }
        if self.silenced {
            return;
        }
        if self.current.is_none() && music.is_some() {
            self.current = music;
            let music = music.unwrap();
            audio.music_set_looping(music, true);
            self.fade = 0.0;
            audio.music_set_volume(music, self.fade);
            audio.music_play(music);
            self.silenced = false;
        } else if self.current == music && music.is_some() {
            self.fade = (self.fade + frame.delta / self.fin_time).clamp(0.0, 1.0);
        } else if let Some(current) = self.current {
            self.fade = (self.fade - frame.delta / self.fout_time).clamp(0.0, 1.0);
            if self.fade <= 0.01 {
                audio.music_stop(current);
                self.current = None;
                self.silenced = true;
                if let Some(music) = music {
                    self.current = Some(music);
                    self.fade = 0.0;
                    audio.music_set_volume(music, self.fade);
                    audio.music_set_looping(music, true);
                    audio.music_play(music);
                    self.silenced = false;
                }
            }
        }
    }

    pub fn play_once(
        &mut self,
        audio: &mut impl MusicBackend,
        music: Option<MusicId>,
        music_volume_percent: i32,
        rule_music_volume: f32,
    ) {
        if self.current.is_some() || music.is_none() || music_volume_percent <= 0 {
            return;
        }
        let music = music.unwrap();
        self.last_random_played = Some(music);
        self.fade = 1.0;
        self.current = Some(music);
        audio.music_set_volume(music, music_volume_percent as f32 / 100.0 * rule_music_volume.clamp(0.0, 1.0));
        audio.music_set_looping(music, false);
        audio.music_play(music);
    }

    pub fn add_loop(
        &mut self,
        audio: &impl SoundBackend,
        sound: SoundId,
        x: f32,
        y: f32,
        volume: f32,
        pitch: f32,
    ) {
        if volume <= 0.00001 { return; }
        self.add_loop_falloff(sound, x, y, audio.calc_falloff(sound, x, y), volume, pitch);
    }

    pub fn add_loop_falloff(&mut self, sound: SoundId, x: f32, y: f32,
        falloff: f32, volume: f32, pitch: f32) {
        let data = self.sounds.entry(sound).or_insert_with(|| SoundData {
            sound,
            ..SoundData::default()
        });
        data.accumulate(falloff, x, y, volume, pitch);
    }

    pub fn update_loops(&mut self, audio: &mut impl SoundBackend, frame: &MusicFrame<'_>) {
        if !frame.is_game {
            self.sounds.clear();
            return;
        }
        if frame.is_paused {
            return;
        }
        let ambient_volume = frame.ambient_volume_percent as f32 / 100.0;
        for (&sound, data) in &mut self.sounds {
            data.cur_volume += (data.volume * ambient_volume - data.cur_volume)
                * (0.11 * frame.delta).clamp(0.0, 1.0);
            let play = data.cur_volume > 0.01;
            let pan = if data.total.abs() <= 0.0001 {
                0.0
            } else {
                audio.calc_pan(sound, data.sum_x / data.total, data.sum_y / data.total)
            };
            let pitch = if data.total_volume.abs() <= 0.0001 {
                1.0
            } else {
                data.pitch / data.total_volume
            };
            if data.sound_id <= 0 || !audio.is_voice_playing(data.sound_id) {
                if play {
                    data.sound_id = audio.loop_sound(sound, data.cur_volume, pitch, pan);
                    audio.protect_voice(data.sound_id, true);
                }
            } else {
                if data.cur_volume <= 0.001 {
                    audio.stop_sound(sound);
                    data.sound_id = -1;
                    continue;
                }
                audio.set_voice(data.sound_id, pan, data.cur_volume);
                if !((pitch - 1.0).abs() <= 0.001) {
                    audio.set_pitch(data.sound_id, pitch);
                }
            }
            data.clear_accumulation();
        }
    }

    /// BuildingComp.init passes its original object, including repeated init calls.
    pub fn add_ambient_source(
        &mut self,
        source: crate::world::BuildingRef,
        tasks: &crate::arc::util::TaskQueue<crate::entities::application_tasks::ApplicationTask>,
    ) {
        self.ambient.add_source(source, tasks);
    }

    /// Service the 20 Hz worker's owner-thread read, then copy its output at the
    /// original updateLoops tail. No per-frame building projections are made.
    pub fn update_ambient(
        &mut self,
        calc_falloff: impl Fn(SoundId, f32, f32) -> f32,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        state: &crate::game::GameState,
    ) {
        let output = self.ambient.update(world, units, state, calc_falloff);
        if state.is_game() && !state.is_paused() {
            self.accept_ambient_data(&output);
        }
    }

    pub fn accept_ambient_data(&mut self, ambient: &[SoundData]) {
        for data in ambient {
            let target = self.sounds.entry(data.sound).or_insert_with(|| SoundData {
                sound: data.sound,
                ..SoundData::default()
            });
            target.pitch = data.pitch;
            target.volume = data.volume;
            target.total = data.total;
            target.total_volume = data.total_volume;
            target.sum_x = data.sum_x;
            target.sum_y = data.sum_y;
        }
    }
}

pub trait AmbientEnvironment: Send + Sync + 'static {
    fn is_menu(&self) -> bool;
    fn is_playing(&self) -> bool;
    fn falloff(&self, sound: SoundId, x: f32, y: f32) -> f32;
}

type SharedAmbientSource = Arc<dyn super::AmbientSource + Send + Sync>;

/// The original 20 Hz background ambient-source collector. Device calls stay on
/// the client thread; only spatial mixing and source validity run here.
pub struct AmbientThread {
    input_sources: mpsc::Sender<SharedAmbientSource>,
    output_data: Arc<Mutex<Vec<SoundData>>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl AmbientThread {
    pub fn start(
        environment: Arc<dyn AmbientEnvironment>,
        mut sources: Vec<SharedAmbientSource>,
    ) -> Self {
        let (input_sources, input) = mpsc::channel();
        let output_data = Arc::new(Mutex::new(Vec::new()));
        let output = Arc::clone(&output_data);
        let running = Arc::new(AtomicBool::new(true));
        let active = Arc::clone(&running);
        let thread = thread::Builder::new()
            .name("AmbientAudio".into())
            .spawn(move || {
                let mut sounds: BTreeMap<SoundId, SoundData> = BTreeMap::new();
                let mut local_data = Vec::new();
                while active.load(Ordering::Acquire) {
                    let started = Instant::now();
                    if environment.is_menu() {
                        break;
                    }
                    if environment.is_playing() {
                        let mut size = sources.len();
                        local_data.clear();
                        while let Ok(source) = input.try_recv() {
                            sources.push(source);
                        }
                        let mut index = 0;
                        while index < size {
                            let source = &sources[index];
                            if source.is_valid() {
                                if source.should_ambient_sound() {
                                    let volume = source.ambient_volume();
                                    if volume > 0.00001 {
                                        let sound = source.ambient_sound();
                                        let data =
                                            sounds.entry(sound).or_insert_with(|| SoundData {
                                                sound,
                                                ..SoundData::default()
                                            });
                                        let silent = data.volume == 0.0;
                                        data.accumulate(
                                            environment.falloff(sound, source.x(), source.y()),
                                            source.x(),
                                            source.y(),
                                            volume,
                                            1.0,
                                        );
                                        if silent && data.volume > 0.0 {
                                            local_data.push(sound);
                                        }
                                    }
                                }
                            } else {
                                sources.swap_remove(index);
                                size -= 1;
                                continue;
                            }
                            index += 1;
                        }
                        let mut output = output.lock().unwrap();
                        output.clear();
                        for sound in &local_data {
                            output.push(sounds[sound].clone());
                        }
                        drop(output);
                        for data in sounds.values_mut() {
                            data.clear_accumulation();
                        }
                    }
                    let elapsed = started.elapsed();
                    let target = Duration::from_nanos(1_000_000_000 / 20);
                    if elapsed < target {
                        thread::park_timeout(target - elapsed);
                    }
                }
            })
            .unwrap();
        Self {
            input_sources,
            output_data,
            running,
            thread: Some(thread),
        }
    }

    pub fn add_source(&self, source: SharedAmbientSource) {
        self.input_sources
            .send(source)
            .unwrap_or_else(|_| panic!("ambient audio thread disconnected"));
    }

    pub fn copy_output(&self, output: &mut Vec<SoundData>) {
        output.clone_from(&self.output_data.lock().unwrap());
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.thread().unpark();
            thread.join().unwrap();
        }
    }
}

impl Drop for AmbientThread {
    fn drop(&mut self) {
        self.stop();
    }
}
