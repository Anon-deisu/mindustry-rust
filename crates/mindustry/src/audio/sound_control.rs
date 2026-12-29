// Source: core/src/mindustry/audio/SoundControl.java
// Source: core/src/mindustry/core/Control.java (WaveEvent)
use super::{ClientAudio, MusicId, SoundBackend, SoundId};
use crate::{
    arc::{events::EventListener, math::Mathf},
    core::{
        World, runtime_context::UnitFrameContext,
        simulation_events::{SimulationEventBus, SimulationEvents},
    },
    entities::{PlayerWorld, UnitWorld, simulation_timers::SimulationTask},
    game::{GameState, event_type::{ResetEvent, WaveEvent}},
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

pub type MusicPlaylist = Rc<RefCell<Vec<MusicId>>>;

#[derive(Debug, Default)]
struct PlanetMusic {
    ambient: Option<Vec<String>>,
    dark: Option<Vec<String>>,
}

/// Both an explicit playRandom call and a frame-triggered choice resolve the
/// live rules. MusicContainer.get runs only for the selected playlist.
pub struct MusicSelection<'a> {
    pub state: &'a mut GameState,
    pub core_health_fraction: Option<f32>,
    pub volume: Option<f32>,
}

impl<'a> MusicSelection<'a> {
    pub fn new(
        logic: &'a mut crate::core::Logic,
        player: Option<crate::EntityId>,
        music_volume_percent: i32,
    ) -> Self {
        Self::from_parts(
            &mut logic.state, &logic.world, &logic.units, &logic.players, player, music_volume_percent,
        )
    }

    pub(crate) fn from_parts(
        state: &'a mut GameState,
        world: &World,
        units: &UnitWorld,
        players: &PlayerWorld,
        player: Option<crate::EntityId>,
        music_volume_percent: i32,
    ) -> Self {
        let core_health_fraction = player
            .and_then(|id| players.player(id).core(state, world, units))
            .map(|core| core.healthf());
        Self {
            core_health_fraction,
            volume: Self::volume(state, music_volume_percent),
            state,
        }
    }

    pub fn volume(state: &GameState, percent: i32) -> Option<f32> {
        (percent > 0).then(|| percent as f32 / 100.0 * state.rules.music_volume.clamp(0.0, 1.0))
    }
}

pub struct MusicFrame<'a> {
    pub delta: f32,
    pub tick: f32,
    pub now_millis: i64,
    pub dialog_shown: bool,
    pub editor_shown: bool,
    pub planet_shown: bool,
    pub menu_music: Option<MusicId>,
    pub editor_music: Option<MusicId>,
    pub planet_launch_music: Option<MusicId>,
    pub always_play_music: bool,
    pub ambient_volume_percent: i32,
    pub selection: MusicSelection<'a>,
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
#[derive(Clone)]
pub struct WaveMusicTask(Rc<ClientAudio>);

impl WaveMusicTask {
    pub(crate) fn run(
        &self,
        world: &World,
        units: &UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if frame.state.rules.disable_music {
            return;
        }
        let wave = frame.state.wave.wrapping_sub(2);
        let boss = frame.state.rules.spawns.iter_mut().any(|group| {
            group.get_spawned(wave) > 0 && group.effect == Some(crate::content::StatusEffects::BOSS)
        });
        let mut control = self.0.control.borrow_mut();
        let planet = frame.state.get_planet() as usize;
        control.sync_planet(planet, &frame.services.planets[planet]);
        let mut selection = MusicSelection::from_parts(
            frame.state, world, units, frame.players, frame.services.local_player_id,
            frame.services.settings.get_int("musicvol"),
        );
        control.on_wave_music(&mut *self.0.device.borrow_mut(), boss, &mut selection);
    }
}

impl ClientAudio {
    pub fn register_events(self: &Rc<Self>, events: &SimulationEventBus) {
        let client = self.clone();
        events.on(&EventListener::<SimulationEvents, WaveEvent>::new(
            move |_, context, _| {
                context.world.timers.run(
                    Mathf::random_range(8.0, 15.0) * 60.0,
                    SimulationTask::WaveMusic(WaveMusicTask(client.clone())),
                );
                let mut device = client.device.borrow_mut();
                let wave = device.generated_sound("waveSpawn").unwrap();
                let volume = device.audio_settings().sfx_volume;
                let bus = device.sound_bus(wave);
                device.play_sound_on_bus(wave, volume, 1.0, 0.0, false, true, bus);
                Ok(())
            },
        ));
        let client = self.clone();
        events.on(&EventListener::<SimulationEvents, ResetEvent>::new(
            move |_, _, _| {
                let mut device = client.device.borrow_mut();
                client.control.borrow_mut().reset(&mut *device, crate::arc::util::Time::millis());
                device.reset_ambient();
                Ok(())
            },
        ));
    }
}

#[derive(Debug)]
pub struct SoundControl {
    pub fin_time: f32,
    pub fout_time: f32,
    pub music_interval: f32,
    pub music_chance: f32,
    pub music_wave_chance: f32,
    pub ambient_music: MusicPlaylist,
    pub dark_music: MusicPlaylist,
    pub boss_music: MusicPlaylist,
    pub last_random_played: Option<MusicId>,
    pub last_played: i64,
    current: Option<MusicId>,
    pub fade: f32,
    silenced: bool,
    keep_silent: bool,
    was_playing: bool,
    last_filter_tick: f32,
    pub sounds: BTreeMap<SoundId, SoundData>,
    planet_music: Vec<PlanetMusic>,
}

impl Default for SoundControl {
    fn default() -> Self {
        Self {
            fin_time: 120.0,
            fout_time: 120.0,
            music_interval: 3.0 * 60.0 * 60.0,
            music_chance: 0.8,
            music_wave_chance: 0.46,
            ambient_music: Rc::default(),
            dark_music: Rc::default(),
            boss_music: Rc::default(),
            last_random_played: None,
            last_played: 0,
            current: None,
            fade: 0.0,
            silenced: false,
            keep_silent: false,
            was_playing: false,
            last_filter_tick: 0.0,
            sounds: BTreeMap::new(),
            planet_music: Vec::new(),
        }
    }
}

impl SoundControl {
    pub fn find_music(name: Option<&str>, assets: &mut (impl MusicAssets + ?Sized)) -> Option<MusicId> {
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
    pub fn is_playing(&self, audio: &(impl MusicBackend + ?Sized)) -> bool {
        self.current.is_some_and(|id| audio.music_is_playing(id))
    }

    pub fn stop(&mut self, audio: &mut (impl MusicBackend + ?Sized)) {
        self.silenced = true;
        if let Some(current) = self.current.take() {
            audio.music_stop(current);
            self.fade = 0.0;
        }
    }

    pub fn reset(&mut self, audio: &mut (impl MusicBackend + ?Sized), now_millis: i64) {
        self.last_played = now_millis;
        audio.sound_bus_stop();
        audio.sound_bus_play();
    }

    pub fn reload(&mut self, mut music: impl FnMut(&str) -> MusicId) {
        self.current = None;
        self.fade = 0.0;
        self.ambient_music = Rc::new(RefCell::new(
            ["game1", "game3", "game6", "game8", "game9", "fine"].map(&mut music).to_vec(),
        ));
        self.dark_music = Rc::new(RefCell::new(
            ["game2", "game5", "game7", "game4"].map(&mut music).to_vec(),
        ));
        self.boss_music = Rc::new(RefCell::new(
            ["boss1", "boss2", "game2", "game5"].map(&mut music).to_vec(),
        ));
    }

    pub fn set_planets(&mut self, planets: &[crate::type_::Planet]) {
        self.planet_music = planets
            .iter()
            .map(|planet| PlanetMusic {
                ambient: planet.ambient_music.clone(),
                dark: planet.dark_music.clone(),
            })
            .collect();
    }

    pub fn sync_planet(&mut self, index: usize, planet: &crate::type_::Planet) {
        let tracks = &mut self.planet_music[index];
        if tracks.ambient != planet.ambient_music {
            tracks.ambient.clone_from(&planet.ambient_music);
        }
        if tracks.dark != planet.dark_music {
            tracks.dark.clone_from(&planet.dark_music);
        }
    }

    pub fn update(
        &mut self,
        audio: &mut (impl MusicBackend + MusicAssets + SoundBackend),
        frame: &mut MusicFrame<'_>,
    ) {
        if self.current.is_some_and(|id| !audio.music_is_playing(id)) {
            self.current = None;
            self.fade = 0.0;
        }
        if frame.tick - self.last_filter_tick >= 30.0 || frame.tick < self.last_filter_tick {
            self.last_filter_tick = frame.tick;
            audio.fade_lowpass_wet(
                if frame.selection.state.is_game() && frame.dialog_shown {
                    1.0
                } else {
                    0.0
                },
                0.4,
            );
        }
        if frame.selection.state.is_game() != self.was_playing {
            self.was_playing = frame.selection.state.is_game();
            if frame.selection.state.is_game() {
                audio.sound_bus_play();
                audio.setup_lowpass_filter(500.0, 1.0);
            } else {
                audio.sound_bus_stop();
                audio.music_bus_play();
                audio.sound_bus_play();
            }
        }
        audio.sound_bus_set_paused(frame.selection.state.is_paused());
        if self.keep_silent {
            self.keep_silent = false;
            self.stop(audio);
        } else if frame.selection.state.is_menu() {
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
        } else if frame.selection.state.is_editor() {
            self.silenced = false;
            self.play(audio, frame.editor_music, frame);
        } else {
            self.play(audio, None, frame);
            if !frame.selection.state.rules.disable_music {
                if frame.always_play_music {
                    if self.current.is_none() {
                        self.play_random(audio, &mut frame.selection);
                    }
                } else if (frame.now_millis - self.last_played) as f32
                    > 1000.0 * self.music_interval / 60.0
                    && audio.random_chance(self.music_chance as f64)
                {
                    self.last_played = frame.now_millis;
                    self.play_random(audio, &mut frame.selection);
                }
            }
        }
        self.update_loops(audio, frame);
    }

    pub fn play_music(
        &mut self,
        audio: &mut (impl MusicBackend + ?Sized),
        music: Option<MusicId>,
        interrupt: bool,
        volume: Option<f32>,
    ) {
        if interrupt {
            if let Some(current) = self.current.take() {
                audio.music_stop(current);
            }
        }
        self.play_once(audio, music, volume);
        if self.current == music {
            self.silenced = true;
        }
    }

    pub fn is_dark(
        audio: &mut (impl MusicBackend + ?Sized),
        selection: &MusicSelection<'_>,
    ) -> bool {
        if selection.core_health_fraction.is_some_and(|health| health < 0.85) {
            return true;
        }
        let wave = selection.state.wave as f32;
        let wave_chance = ((((wave - 17.0) / 19.0) as f64).log10() + 1.0) as f32 / 4.0;
        audio.random_chance(wave_chance as f64)
            || audio.random_chance((selection.state.enemies as f32 / 70.0 + 0.1) as f64)
    }

    pub fn play_random(
        &mut self,
        audio: &mut (impl MusicBackend + MusicAssets + ?Sized),
        selection: &mut MusicSelection<'_>,
    ) {
        let boss = selection.state.boss().is_some();
        let dark = boss || Self::is_dark(audio, selection);
        self.play_selection(audio, selection, dark, boss);
    }

    fn play_selection(
        &mut self,
        audio: &mut (impl MusicBackend + MusicAssets + ?Sized),
        selection: &mut MusicSelection<'_>,
        dark: bool,
        boss: bool,
    ) {
        let state = &mut *selection.state;
        let planet = self.planet_music.get(state.get_planet() as usize);
        // Both getDarkMusic and getBossMusic read darkMusic overrides.
        let (rules, names, defaults) = if dark {
            (
                &mut state.rules.dark_music,
                planet.and_then(|tracks| tracks.dark.as_ref()),
                if boss { &self.boss_music } else { &self.dark_music },
            )
        } else {
            (
                &mut state.rules.ambient_music,
                planet.and_then(|tracks| tracks.ambient.as_ref()),
                &self.ambient_music,
            )
        };
        let music = if let Some(list) = rules {
            let tracks: Vec<_> = list.iter_mut()
                .filter_map(|track| track.get(|name| Self::find_music(Some(name), audio)))
                .collect();
            Self::random_except(audio, &tracks, self.last_random_played)
        } else if let Some(names) = names {
            let tracks: Vec<_> = names.iter()
                .filter_map(|name| Self::find_music(Some(name), audio))
                .collect();
            Self::random_except(audio, &tracks, self.last_random_played)
        } else {
            Self::random_except(audio, &defaults.borrow(), self.last_random_played)
        };
        self.play_once(audio, music, selection.volume);
    }

    fn on_wave_music(
        &mut self,
        audio: &mut (impl MusicBackend + MusicAssets + ?Sized),
        boss_spawned: bool,
        selection: &mut MusicSelection<'_>,
    ) {
        if boss_spawned {
            self.play_selection(audio, selection, true, true);
        } else if audio.random_chance(self.music_wave_chance as f64) {
            self.play_random(audio, selection);
        }
    }

    pub(crate) fn random_except(
        audio: &mut (impl MusicBackend + ?Sized),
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
        audio: &mut (impl MusicBackend + ?Sized),
        music: Option<MusicId>,
        frame: &MusicFrame<'_>,
    ) {
        let Some(volume) = frame.selection.volume else {
            if let Some(current) = self.current {
                audio.music_set_volume(current, 0.0);
            }
            self.fade = 0.0;
            return;
        };
        if let Some(current) = self.current {
            audio.music_set_volume(current, self.fade * volume);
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
        audio: &mut (impl MusicBackend + ?Sized),
        music: Option<MusicId>,
        volume: Option<f32>,
    ) {
        let (None, Some(music), Some(volume)) = (self.current, music, volume) else {
            return;
        };
        self.last_random_played = Some(music);
        self.fade = 1.0;
        self.current = Some(music);
        audio.music_set_volume(music, volume);
        audio.music_set_looping(music, false);
        audio.music_play(music);
    }

    pub fn add_loop(
        &mut self,
        audio: &(impl SoundBackend + ?Sized),
        sound: SoundId,
        x: f32,
        y: f32,
        volume: f32,
        pitch: f32,
    ) {
        if sound == -1 || volume <= 0.00001 {
            return;
        }
        let data = self.sounds.entry(sound).or_insert_with(|| SoundData {
            sound,
            ..SoundData::default()
        });
        data.accumulate(audio.calc_falloff(sound, x, y), x, y, volume, pitch);
    }

    pub fn update_loops(&mut self, audio: &mut impl SoundBackend, frame: &MusicFrame<'_>) {
        if !frame.selection.state.is_game() {
            // The game-state transition stopped the sound bus. Do not stop
            // separate instances of the same source playing via another bus.
            self.sounds.clear();
            return;
        }
        if frame.selection.state.is_paused() {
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
