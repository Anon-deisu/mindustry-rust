// Source: core/src/mindustry/audio/SoundControl.java
// Source: core/src/mindustry/core/Control.java (WaveEvent)
use super::{MusicId, SoundBackend, SoundId};
use crate::{
    arc::{events::EventListener, math::Mathf},
    core::simulation_events::{SimulationEventBus, SimulationEvents},
    entities::{combat_world::CombatEvent, simulation_timers::SimulationTask},
    game::{GameState, event_type::WaveEvent},
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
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
}

pub trait MusicAssets {
    fn loaded_music(&self, name: &str) -> Option<MusicId>;
    fn has_ordered_mods(&self) -> bool;
    fn audio_path(&self, name: &str) -> Option<String>;
    fn load_music(&mut self, name: &str) -> MusicId;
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

impl MusicFrame<'_> {
    pub fn volume_multiplier(&self) -> f32 {
        self.music_volume_percent as f32 / 100.0 * self.rule_music_volume.clamp(0.0, 1.0)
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

/// Runs on the same Time queue as the spawned groups. Reset clears queued
/// callbacks, and a loaded map's tick value never shifts their deadlines.
#[derive(Clone, Debug, Default)]
pub struct WaveMusicTask(Rc<RefCell<Vec<bool>>>);

impl WaveMusicTask {
    pub(crate) fn run(&self, state: &mut GameState) {
        if state.rules.disable_music {
            return;
        }
        let wave = state.wave.wrapping_sub(2);
        let boss = state.rules.spawns.iter_mut().any(|group| {
            group.get_spawned(wave) > 0 && group.effect == Some(crate::content::StatusEffects::BOSS)
        });
        self.0.borrow_mut().push(boss);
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
    wave_music: WaveMusicTask,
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
            wave_music: WaveMusicTask::default(),
        }
    }
}

impl SoundControl {
    pub fn find_music(name: Option<&str>, assets: &mut impl MusicAssets) -> Option<MusicId> {
        let name = name?;
        for candidate in [
            name.to_owned(),
            format!("{name}.ogg"),
            format!("{name}.mp3"),
            format!("music/{name}.ogg"),
            format!("music/{name}.mp3"),
        ] {
            if let Some(music) = assets.loaded_music(&candidate) {
                return Some(music);
            }
        }
        if assets.has_ordered_mods() {
            assets.audio_path(&format!("music/{name}"))?;
            return Some(assets.load_music(name));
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
        self.wave_music.0.borrow_mut().clear();
        audio.sound_bus_stop();
        audio.sound_bus_play();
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
        let due = self.wave_music.0.take();
        for boss in due {
            self.on_wave_music(audio, boss, frame);
        }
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
                        self.play_random(audio, frame);
                    }
                } else if (frame.now_millis - self.last_played) as f32
                    > 1000.0 * self.music_interval / 60.0
                    && audio.random_chance(self.music_chance as f64)
                {
                    self.last_played = frame.now_millis;
                    self.play_random(audio, frame);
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
        frame: &MusicFrame<'_>,
    ) {
        if interrupt {
            if let Some(current) = self.current.take() {
                audio.music_stop(current);
            }
        }
        self.play_once(audio, music, frame);
        if self.current == music {
            self.silenced = true;
        }
    }

    pub fn is_dark(audio: &mut impl MusicBackend, frame: &MusicFrame<'_>) -> bool {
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

    pub fn play_random(&mut self, audio: &mut impl MusicBackend, frame: &MusicFrame<'_>) {
        let tracks = if frame.has_boss {
            frame.boss_music.unwrap_or(&self.boss_music)
        } else if Self::is_dark(audio, frame) {
            frame.dark_music.unwrap_or(&self.dark_music)
        } else {
            frame.ambient_music.unwrap_or(&self.ambient_music)
        };
        let music = Self::random_except(audio, tracks, self.last_random_played);
        self.play_once(audio, music, frame);
    }

    fn on_wave_music(
        &mut self,
        audio: &mut impl MusicBackend,
        boss_spawned: bool,
        frame: &MusicFrame<'_>,
    ) {
        if boss_spawned {
            let music = Self::random_except(
                audio,
                frame.boss_music.unwrap_or(&self.boss_music),
                self.last_random_played,
            );
            self.play_once(audio, music, frame);
        } else if audio.random_chance(self.music_wave_chance as f64) {
            self.play_random(audio, frame);
        }
    }

    pub fn register_wave_events(&self, events: &SimulationEventBus) {
        let wave_music = self.wave_music.clone();
        events.on(&EventListener::<SimulationEvents, WaveEvent>::new(
            move |_, context, _| {
                context.world.timers.run(
                    Mathf::random_range(8.0, 15.0) * 60.0,
                    SimulationTask::WaveMusic(wave_music.clone()),
                );
                let combat = &mut context.combat.as_mut().unwrap().combat;
                combat.events.push(CombatEvent::SoundGlobal {
                    name: "waveSpawn".into(),
                    pitch: 1.0,
                    volume: 1.0,
                    pan: 0.0,
                });
                Ok(())
            },
        ));
    }

    fn random_except(
        audio: &mut impl MusicBackend,
        tracks: &[MusicId],
        except: Option<MusicId>,
    ) -> Option<MusicId> {
        if tracks.is_empty() {
            return None;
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
        frame: &MusicFrame<'_>,
    ) {
        if self.current.is_some() || music.is_none() || frame.music_volume_percent <= 0 {
            return;
        }
        let music = music.unwrap();
        self.last_random_played = Some(music);
        self.fade = 1.0;
        self.current = Some(music);
        audio.music_set_volume(music, frame.volume_multiplier());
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
        if volume <= 0.00001 {
            return;
        }
        let data = self.sounds.entry(sound).or_insert_with(|| SoundData {
            sound,
            ..SoundData::default()
        });
        data.accumulate(audio.calc_falloff(sound, x, y), x, y, volume, pitch);
    }

    pub fn update_loops(&mut self, audio: &mut impl SoundBackend, frame: &MusicFrame<'_>) {
        if !frame.is_game {
            // Drop any active loop voices when leaving gameplay. Clearing the
            // bookkeeping alone leaves the backend voices orphaned and they
            // continue playing with no subsequent update to stop them.
            for (&sound, data) in &self.sounds {
                if data.sound_id > 0 {
                    audio.stop_sound(sound);
                }
            }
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
