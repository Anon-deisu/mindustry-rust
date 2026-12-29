// Source: Arc/arc-core/src/arc/audio/{Audio,AudioBus,Sound,Music,AudioSource}.java
// Source: core/src/mindustry/audio/SoundControl.java
use super::{MusicAssets, MusicBackend, MusicId, SoundBackend, SoundControl, SoundId};
use std::{cell::RefCell, io, path::Path, rc::Rc};

/// The script realm, the editor and the application all retain the same audio
/// objects. Device resources never enter the script heap.
pub struct ClientAudio {
    pub control: RefCell<SoundControl>,
    pub device: Rc<RefCell<dyn AudioDevice>>,
}

impl ClientAudio {
    pub fn new(device: Rc<RefCell<dyn AudioDevice>>) -> Rc<Self> {
        Rc::new(Self {
            control: RefCell::default(),
            device,
        })
    }

    /// NetClient.playMusic and LExecutor.PlayMusicI both run synchronously:
    /// a missing track still interrupts when requested.
    pub fn play_music_named(
        &self, name: &str, interrupt: bool, state: &crate::game::GameState, music_volume_percent: i32,
    ) {
        let mut device = self.device.borrow_mut();
        let track = SoundControl::find_music(Some(name), &mut *device);
        let volume = super::MusicSelection::volume(state, music_volume_percent);
        self.control.borrow_mut().play_music(&mut *device, track, interrupt, volume);
    }

    pub fn reload(&self) {
        let mut device = self.device.borrow_mut();
        self.control.borrow_mut().reload(|name| device.loaded_music(name).unwrap());
        device.route_ui_sounds();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AudioSource {
    Sound(SoundId),
    Music(MusicId),
}

/// AudioBus object identity is independent of the voice id allocated by play().
/// Indices 0..3 are created by Audio and SoundControl before scripts load.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AudioBus(pub usize);

impl AudioBus {
    pub const SOUND: Self = Self(0);
    pub const MUSIC: Self = Self(1);
    pub const UI: Self = Self(2);
}

#[derive(Clone, Copy, Debug)]
pub struct AudioRoutes {
    pub sound: AudioBus,
    pub music: AudioBus,
    pub ui: AudioBus,
}

impl Default for AudioRoutes {
    fn default() -> Self {
        Self { sound: AudioBus::SOUND, music: AudioBus::MUSIC, ui: AudioBus::UI }
    }
}

/// Arc constructors propagate decode errors. Audio.new* and the static
/// factories have separate rules for disabled audio and failed streams.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioLoad {
    Constructor,
    Factory,
    Stream,
    Lazy,
}

#[derive(Clone, Copy, Debug)]
pub enum SoundParameter {
    Bus(Option<AudioBus>),
    FalloffOffset(f32),
    MinInterval(i64),
}

#[derive(Clone, Copy, Debug)]
pub enum PlaybackSource {
    Audio(AudioSource),
    Bus(AudioBus),
}

/// Parameters inherited from Arc AudioSource by sounds, tracks and buses.
#[derive(Clone, Copy, Debug)]
pub enum SourceParameter {
    Priority(f32),
    MaxConcurrent(i32),
    ConcurrentGroup(i32),
    MinInterrupt { seconds: f32, fraction: Option<f32> },
    SingleInstance(bool),
}

#[derive(Clone, Copy, Debug)]
pub struct AudioSettings {
    pub routes: AudioRoutes,
    pub sfx_volume: f32,
    pub global_pitch: f32,
    pub falloff: f32,
    pub default_sound_max_concurrent: i32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            routes: AudioRoutes::default(),
            sfx_volume: 0.0,
            global_pitch: 1.0,
            falloff: 16000.0,
            default_sound_max_concurrent: 6,
        }
    }
}

pub trait AudioDevice: MusicAssets + MusicBackend + SoundBackend {
    fn initialized(&self) -> bool;
    fn dispose_audio(&mut self);
    fn audio_settings(&self) -> AudioSettings;
    fn set_audio_settings(&mut self, settings: AudioSettings);
    fn camera_position(&self) -> (f32, f32);
    fn file_tree(&self) -> &crate::core::FileTree;
    fn create_sound(&mut self, file: Option<&Path>, mode: AudioLoad) -> io::Result<SoundId>;
    fn create_music(&mut self, file: Option<&Path>, mode: AudioLoad) -> io::Result<MusicId>;
    fn load_audio_file(&mut self, source: AudioSource, file: &Path, lazy: bool) -> io::Result<()>;
    fn load_audio_bytes(&mut self, source: AudioSource, bytes: Vec<u8>, stream: bool) -> io::Result<()>;
    fn set_source_file(&mut self, source: AudioSource, file: Option<&Path>);
    fn check_lazy_load(&mut self, sound: SoundId, complete: Box<dyn FnOnce(bool)>) -> bool;
    fn create_random_sound(&mut self, children: Vec<SoundId>) -> SoundId;
    fn set_sound_children(&mut self, sound: SoundId, children: Vec<SoundId>);
    fn route_ui_sounds(&mut self);
    fn reset_ambient(&mut self);
    fn logic_music_name(
        &self,
        owner: &crate::modding::data_manager::DataManagerHandle,
        music: MusicId,
    ) -> Option<String>;
    fn generated_sound(&self, name: &str) -> Option<SoundId>;
    fn content_sound(&mut self, name: &str) -> Option<SoundId>;
    fn content_sound_name(&mut self, sound: SoundId) -> String;
    fn content_choices(&mut self, owner: &str, names: &[String]) -> SoundId;
    fn sound_children(&self, sound: SoundId) -> Option<Vec<SoundId>>;
    fn load_sound(&mut self, name: &str) -> SoundId;
    fn get_sound(&self, registered: i32) -> SoundId;
    fn get_sound_id(&self, sound: SoundId) -> i32;
    fn register_sound_id(&mut self, sound: SoundId, id: i32);
    fn unregister_sound(&mut self, sound: SoundId);
    fn create_bus(&mut self) -> AudioBus;
    fn bus_id(&self, bus: AudioBus) -> i32;
    fn set_bus_id(&mut self, bus: AudioBus, id: i32);
    fn bus_voice_count(&self, bus: AudioBus) -> usize;
    fn stop_bus_source(&mut self, bus: AudioBus);
    fn play_bus_source(&mut self, bus: AudioBus, volume: f32, pitch: f32, pan: f32) -> i32;
    fn bus_valid(&self, bus: AudioBus) -> bool;
    fn bus_play(&mut self, bus: AudioBus);
    fn bus_stop(&mut self, bus: AudioBus);
    fn bus_dispose(&mut self, bus: AudioBus);
    fn sound_bus(&self, sound: SoundId) -> Option<AudioBus>;
    fn sound_parameter(&mut self, sound: SoundId, value: SoundParameter);
    fn source_parameter(&mut self, source: PlaybackSource, value: SourceParameter);
    fn play_sound_on_bus(
        &mut self,
        sound: SoundId,
        volume: f32,
        pitch: f32,
        pan: f32,
        looping: bool,
        check_frame: bool,
        bus: Option<AudioBus>,
    ) -> i32;
    fn play_source(
        &mut self,
        source: AudioSource,
        volume: f32,
        pitch: f32,
        pan: f32,
        looping: bool,
    ) -> i32;
    /// (Fi.path(), backing file). Internal assets keep their logical paths.
    fn source_file(&self, source: AudioSource) -> Option<(&Path, &Path)>;
    fn source_valid(&self, source: AudioSource) -> bool;
    fn source_is_lazy(&self, source: AudioSource) -> bool;
    fn source_length(&mut self, source: AudioSource) -> io::Result<f32>;
    fn count_playing(&self, source: AudioSource) -> usize;
    fn dispose_source(&mut self, source: AudioSource);
    fn music_volume(&self, music: MusicId) -> f32;
    fn music_set(&mut self, music: MusicId, pan: f32, volume: f32);
    fn music_looping(&self, music: MusicId) -> bool;
    fn music_pause(&mut self, music: MusicId, paused: bool);
    fn music_position(&self, music: MusicId) -> f32;
    fn music_seek(&mut self, music: MusicId, seconds: f32) -> io::Result<()>;
    fn voice_set_paused(&mut self, id: i32, paused: bool);
    fn voice_set_volume(&mut self, id: i32, volume: f32);
    fn voice_set_looping(&mut self, id: i32, looping: bool);
    fn count_total_playing(&self) -> usize;
}
