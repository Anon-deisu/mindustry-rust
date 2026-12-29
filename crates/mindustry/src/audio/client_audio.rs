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

    pub fn reload(&self) {
        let mut device = self.device.borrow_mut();
        self.control.borrow_mut().reload(|name| device.loaded_music(name).unwrap());
        device.route_ui_sounds();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioSource {
    Sound(SoundId),
    Music(MusicId),
}

/// Buses created by Core.audio and SoundControl. The script-facing bus
/// object survives stop/play; each play allocates a new mixer voice ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioBus {
    Sound,
    Music,
    Ui,
}

#[derive(Clone, Copy, Debug)]
pub enum SoundParameter {
    Bus(Option<AudioBus>),
    FalloffOffset(f32),
    MinInterval(i64),
    Priority(f32),
    MaxConcurrent(i32),
    ConcurrentGroup(i32),
    MinInterrupt { seconds: f32, fraction: f32 },
    SingleInstance(bool),
}

#[derive(Clone, Copy, Debug)]
pub struct AudioSettings {
    pub sfx_volume: f32,
    pub global_pitch: f32,
    pub falloff: f32,
    pub default_sound_max_concurrent: i32,
}

pub trait AudioDevice: MusicAssets + MusicBackend + SoundBackend {
    fn initialized(&self) -> bool;
    fn audio_settings(&self) -> AudioSettings;
    fn set_audio_settings(&mut self, settings: AudioSettings);
    fn camera_position(&self) -> (f32, f32);
    fn route_ui_sounds(&mut self);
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
    fn bus_id(&self, bus: AudioBus) -> i32;
    fn bus_valid(&self, bus: AudioBus) -> bool;
    fn bus_play(&mut self, bus: AudioBus);
    fn bus_stop(&mut self, bus: AudioBus);
    fn bus_dispose(&mut self, bus: AudioBus);
    fn sound_bus(&self, sound: SoundId) -> Option<AudioBus>;
    fn sound_parameter(&mut self, sound: SoundId, value: SoundParameter);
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
