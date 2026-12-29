// Source: Arc/arc-core/src/arc/audio/Audio.java
// Source: Arc/arc-core/src/arc/audio/Sound.java
// Source: Arc/arc-core/src/arc/audio/RandomSound.java
// Source: Arc/arc-core/src/arc/audio/Music.java
// Source: Arc/arc-core/src/arc/audio/AudioSource.java
// Source: Arc/arc-core/src/arc/audio/AudioBus.java
// Source: core/src/mindustry/mod/DataAudioLoader.java
// Source: core/src/mindustry/ClientLauncher.java (lazy SoundLoader)
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
//! Native CPAL output and Rust Ogg/MP3 decoding for the core audio controllers.
mod allocation;
mod client_audio;
pub(super) mod logic_sound;
mod voices;
use allocation::{SourcePolicy, VoiceInfo};
use voices::{BusState, Voice};
pub use mindustry::audio::AudioSource as MapAudioSource;

use mindustry::{
    arc::math::Mathf,
    audio::{
        AmbientEnvironment, AmbientSource, AmbientThread, AudioBus, AudioRoutes, MusicAssets, MusicBackend, MusicId,
        PlaybackSource, SoundBackend, SoundControl, SoundData, SoundId,
        sound_priority::{SoundPriority, SoundPriorityBackend},
    },
    core::FileTree,
};
use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{
    Decoder, OutputStream, OutputStreamHandle, Sink, Source, source::UniformSourceIterator,
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    error::Error,
    fs,
    io::BufReader,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

type AudioResult<T> = Result<T, Box<dyn Error>>;
/// A stream keeps the bytes or backing file it loaded; the public Fi may
/// subsequently be reassigned by a mod without replacing the decoded handle.
#[derive(Clone)]
enum Media {
    File(PathBuf),
    Bytes(Arc<[u8]>),
}

trait AudioReader: std::io::Read + std::io::Seek + Send + Sync {}
impl AudioReader for fs::File {}
impl AudioReader for std::io::Cursor<Arc<[u8]>> {}

type MediaDecoder = Decoder<BufReader<Box<dyn AudioReader>>>;

impl Media {
    fn decode(&self) -> std::io::Result<MediaDecoder> {
        let input: Box<dyn AudioReader> = match self {
            Self::File(path) => Box::new(fs::File::open(path)?),
            Self::Bytes(bytes) => Box::new(std::io::Cursor::new(Arc::clone(bytes))),
        };
        Decoder::new(BufReader::new(input))
            .map_err(|error| std::io::Error::other(error.to_string()))
    }
}

pub(crate) struct MapAudioSourceView {
    pub valid: bool,
    pub is_lazy: bool,
    pub active: bool,
    pub playing: bool,
    pub length: f32,
    pub position: f32,
}

fn inspect_audio_duration(media: &Media) -> std::io::Result<f32> {
    let decoder = media.decode()?;
    // The pinned Vorbis decoder has no duration metadata. Count actual decoded
    // sample frames once instead of displaying an invented zero-length track.
    let rate = decoder.sample_rate();
    let channels = decoder.channels();
    Ok((decoder.count() as f64 / (rate as f64 * channels as f64)) as f32)
}

#[derive(Clone)]
struct Clip {
    samples: Arc<[f32]>,
    sample_rate: u32,
    duration: f32,
}

struct SoundAsset {
    entry_name: String,
    file: Option<PathBuf>,
    data: SoundAssetData,
    lazy: bool,
    loading: Option<SoundLoad>,
    inspected_duration: Option<f32>,
    bus: Option<AudioBus>,
    policy: SourcePolicy,
    pending_interrupt_fraction: Option<f32>,
    min_interval_millis: i64,
    falloff_offset: f32,
    last_played: i64,
    last_voice: i32,
    last_volume: f32,
}

impl SoundAsset {
    fn empty(bus: AudioBus) -> Self {
        Self {
            entry_name: String::new(),
            file: None,
            data: SoundAssetData::Empty,
            lazy: false,
            loading: None,
            inspected_duration: None,
            bus: Some(bus),
            policy: SourcePolicy::default(),
            pending_interrupt_fraction: None,
            min_interval_millis: 16,
            falloff_offset: 0.0,
            last_played: 0,
            last_voice: -1,
            last_volume: 0.0,
        }
    }

    fn min_interrupt(&mut self, seconds: f32, fraction: Option<f32>) -> std::io::Result<()> {
        self.policy.min_interrupt = seconds;
        self.pending_interrupt_fraction = None;
        if let Some(fraction) = fraction {
            if self.valid() {
                if let SoundAssetData::Stream(media) = &self.data && self.inspected_duration.is_none() {
                    self.inspected_duration = Some(inspect_audio_duration(media)?);
                }
                self.policy.min_interrupt = seconds.min(self.inspected_duration.unwrap() * fraction);
            } else if fraction != 0.0 {
                self.pending_interrupt_fraction = Some(fraction);
            }
        }
        Ok(())
    }

    fn valid(&self) -> bool {
        !matches!(self.data, SoundAssetData::Empty)
    }

    fn is_lazy(&self) -> bool {
        self.lazy || self.loading.is_some()
    }

    fn load_clip(&mut self, clip: Clip, default_max_concurrent: i32, lazy: bool) {
        if lazy {
            // AudioSource.setParamsAfterLoad reapplies nonzero fields only.
            if self.policy.group == 0 {
                self.policy.group = -1;
            }
            if let Some(fraction) = self.pending_interrupt_fraction.take() {
                self.policy.min_interrupt = self.policy.min_interrupt.min(clip.duration * fraction);
            }
        } else {
            self.policy = SourcePolicy::default();
            self.pending_interrupt_fraction = None;
        }
        self.inspected_duration = Some(clip.duration);
        self.data = SoundAssetData::Decoded(clip);
        // Sound.load applies the current default when it obtains a handle,
        // not when ClientLauncher first queues the lazy Fi.
        if default_max_concurrent > 0 {
            self.policy.max_concurrent = default_max_concurrent;
        }
    }

    fn load_file(&mut self, path: &Path, lazy: bool, default_max_concurrent: i32) -> std::io::Result<()> {
        self.file = Some(path.to_owned());
        if lazy {
            self.lazy = true;
        } else {
            self.load_clip(decode_clip(&Media::File(path.to_owned()))?, default_max_concurrent, false);
        }
        Ok(())
    }

    fn start_loading(
        &mut self, first_play: Option<PendingPlay>, complete: Option<Box<dyn FnOnce(bool)>>,
    ) -> bool {
        if self.valid() || !self.lazy || self.loading.is_some() {
            return false;
        }
        let Some(path) = self.file.clone() else {
            return false;
        };
        self.lazy = false;
        let (sender, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let label = path.display().to_string();
            sender.send(decode_clip(&Media::File(path)).map_err(|error| format!("{label}: {error}")))
        });
        self.loading = Some(SoundLoad { result, first_play, complete });
        true
    }
}

struct SoundLoad {
    result: std::sync::mpsc::Receiver<Result<Clip, String>>,
    first_play: Option<PendingPlay>,
    complete: Option<Box<dyn FnOnce(bool)>>,
}

impl Drop for SoundLoad {
    fn drop(&mut self) {
        // Unloading a map can retire a data-patch sound before its decoder
        // completes. Release the one-shot script callback without invoking it.
        if let Some(complete) = self.complete.take() {
            complete(false);
        }
    }
}

struct MusicAsset {
    policy: SourcePolicy,
    file: Option<PathBuf>,
    stream: Option<Media>,
    inspected_duration: Option<f32>,
    volume: f32,
    pan: f32,
    looping: bool,
    voice: i32,
}

impl MusicAsset {
    fn new(file: Option<PathBuf>) -> Self {
        // Music.create assigns file before streamLoadFile. An unreadable
        // stream remains a named, registered Music, but has no playable handle.
        let stream = file.as_ref().and_then(|path| {
            let media = Media::File(path.clone());
            match media.decode() {
                Ok(_) => Some(media),
                Err(error) => {
                    crate::native_log::error!("Failed loading music from {}: {error}", path.display());
                    None
                }
            }
        });
        Self {
            policy: SourcePolicy::default(),
            file,
            stream,
            inspected_duration: None,
            volume: 1.0,
            pan: 0.0,
            looping: false,
            voice: -1,
        }
    }
}

enum SoundAssetData {
    Empty,
    Decoded(Clip),
    Stream(Media),
}
#[derive(Clone, Copy)]
struct PendingPlay {
    volume: f32,
    pitch: f32,
    pan: f32,
    check_frame: bool,
    bus: Option<AudioBus>,
}

type StereoDecoder = UniformSourceIterator<rodio::source::SamplesConverter<MediaDecoder, f32>, f32>;
struct StreamSoundSamples {
    media: Media,
    decoder: StereoDecoder,
    looping: Arc<AtomicBool>,
}
fn decode_stream(media: &Media) -> std::io::Result<StereoDecoder> {
    let decoder = media.decode()?;
    let rate = decoder.sample_rate();
    Ok(UniformSourceIterator::new(
        decoder.convert_samples::<f32>(),
        2,
        rate,
    ))
}
impl Iterator for StreamSoundSamples {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(sample) = self.decoder.next() {
            return Some(sample);
        }
        if !self.looping.load(Ordering::Relaxed) {
            return None;
        }
        self.decoder = decode_stream(&self.media).expect("registered sound stream remains readable");
        self.decoder.next()
    }
}
impl Source for StreamSoundSamples {
    fn current_frame_len(&self) -> Option<usize> {
        self.decoder.current_frame_len()
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        self.decoder.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        if self.looping.load(Ordering::Relaxed) {
            None
        } else {
            self.decoder.total_duration()
        }
    }
}

struct ClipSamples {
    clip: Clip,
    cursor: usize,
    looping: Arc<AtomicBool>,
}
impl Iterator for ClipSamples {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.cursor == self.clip.samples.len() {
            if !self.looping.load(Ordering::Relaxed) || self.clip.samples.is_empty() {
                return None;
            }
            self.cursor = 0;
        }
        let sample = self.clip.samples[self.cursor];
        self.cursor += 1;
        Some(sample)
    }
}
impl Source for ClipSamples {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        self.clip.sample_rate
    }
    fn total_duration(&self) -> Option<Duration> {
        if self.looping.load(Ordering::Relaxed) {
            None
        } else {
            Some(Duration::from_secs_f32(self.clip.duration))
        }
    }
}

fn decode_clip(media: &Media) -> std::io::Result<Clip> {
    let decoder = decode_stream(media)?;
    let sample_rate = decoder.sample_rate();
    let samples: Arc<[f32]> = decoder.collect::<Vec<_>>().into();
    let duration = samples.len() as f32 / (sample_rate as f32 * 2.0);
    Ok(Clip {
        samples,
        sample_rate,
        duration,
    })
}

fn patch_sound_asset(file: Option<&Path>, headless: bool, bus: AudioBus) -> AudioResult<SoundAsset> {
    let mut sound = SoundAsset::empty(bus);
    if let Some(path) = file && !headless {
        sound.file = Some(path.to_owned());
        if path.metadata()?.len() > 100_000 {
            sound.data = stream_data(path);
        } else {
            sound.lazy = true;
        }
    }
    Ok(sound)
}

fn stream_data(path: &Path) -> SoundAssetData {
    let media = Media::File(path.to_owned());
    match decode_stream(&media) {
        Ok(_) => SoundAssetData::Stream(media),
        Err(error) => {
            // Sound.createStream keeps its Sound object after a decode error.
            crate::native_log::error!("Failed loading sound from {}: {error}", path.display());
            SoundAssetData::Empty
        }
    }
}

/// DataAudioLoader still owns Sound/Music objects and protocol registrations
/// when Core.audio.initialized is false. Only device playback and named asset /
/// logic-variable registration are skipped; image and bundle loading is separate.
pub struct OutputlessPatchAudio {
    sounds: BTreeMap<SoundId, SoundAsset>,
    registry: BTreeMap<i32, SoundId>,
    music: Vec<MusicAsset>,
    next_sound: SoundId,
}

impl Default for OutputlessPatchAudio {
    fn default() -> Self {
        Self {
            sounds: BTreeMap::new(),
            registry: BTreeMap::new(),
            music: Vec::new(),
            next_sound: -3,
        }
    }
}

impl OutputlessPatchAudio {
    pub fn load(
        &mut self,
        sounds: &[&mindustry::modding::data::SoundAsset],
        music: &[&mindustry::modding::data::MusicAsset],
        cache: &mindustry::modding::data_asset_cache::DataAssetCache,
        headless: bool,
    ) -> AudioResult<()> {
        for (index, asset) in sounds.iter().enumerate() {
            let sound = patch_sound_asset(
                asset.base.cache_file(cache).as_deref(), headless, AudioBus::SOUND,
            )?;
            let object = self.next_sound;
            self.next_sound -= 1;
            self.sounds.insert(object, sound);
            self.registry.insert(100_001 + index as i32, object);
        }
        for asset in music {
            self.music.push(MusicAsset::new(
                asset.base.cache_file(cache).filter(|_| !headless),
            ));
        }
        Ok(())
    }

    pub fn unload(&mut self) {
        for (_, object) in std::mem::take(&mut self.registry) {
            self.sounds.remove(&object);
        }
        self.music.clear();
    }

    pub fn sound_from_registry(&self, id: i32) -> SoundId {
        self.registry.get(&id).copied().unwrap_or(-1)
    }

    pub fn registered_sound_id(&self, sound: SoundId) -> i32 {
        self.registry
            .iter()
            .find_map(|(&id, &object)| (object == sound).then_some(id))
            .unwrap_or(-1)
    }
}

#[derive(Default)]
struct PatchAudio {
    sounds: Vec<SoundId>,
    sound_ids: Vec<SoundId>,
    music: Vec<MusicId>,
    names: HashSet<String>,
    files: HashMap<PathBuf, String>,
    previous_sound_names: HashMap<String, Option<SoundId>>,
    previous_music_names: HashMap<String, Option<MusicId>>,
}

struct PanControl {
    left: AtomicU32,
    right: AtomicU32,
}

impl PanControl {
    fn new(pan: f32) -> Self {
        let result = Self {
            left: AtomicU32::new(0),
            right: AtomicU32::new(0),
        };
        result.set(pan, 0.0);
        result
    }
    fn set(&self, pan: f32, bus_pan: f32) {
        let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let (mut right, mut left) = angle.sin_cos();
        if bus_pan != 0.0 {
            let bus_angle = (bus_pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            left *= bus_angle.cos() * std::f32::consts::SQRT_2;
            right *= bus_angle.sin() * std::f32::consts::SQRT_2;
        }
        self.left.store(left.to_bits(), Ordering::Relaxed);
        self.right.store(right.to_bits(), Ordering::Relaxed);
    }
}

struct FilterControl {
    frequency: AtomicU32,
    resonance: AtomicU32,
    wet: AtomicU32,
}

impl FilterControl {
    fn new() -> Self {
        Self {
            frequency: AtomicU32::new(0),
            resonance: AtomicU32::new(1.0_f32.to_bits()),
            wet: AtomicU32::new(0),
        }
    }
    fn installed(&self) -> bool {
        self.frequency.load(Ordering::Acquire) != 0
    }

    fn wet(&self) -> f32 {
        f32::from_bits(self.wet.load(Ordering::Relaxed))
    }
}

#[derive(Clone, Copy, Default)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

struct BusLowpass {
    filter: Arc<FilterControl>,
    states: Vec<BiquadState>,
    coefficients: [f32; 5],
    frequency: u32,
    resonance: u32,
}

impl BusLowpass {
    fn new(filter: Arc<FilterControl>, channels: usize) -> Self {
        Self {
            filter,
            states: vec![BiquadState::default(); channels],
            coefficients: [0.0; 5],
            frequency: 0,
            resonance: 0,
        }
    }

    fn apply(&mut self, sample: f32, channel: usize, rate: u32) -> f32 {
        let frequency = self.filter.frequency.load(Ordering::Acquire);
        if frequency == 0 {
            return sample;
        }
        let resonance = self.filter.resonance.load(Ordering::Relaxed);
        if frequency != self.frequency || resonance != self.resonance {
            self.frequency = frequency;
            self.resonance = resonance;
            let omega = 2.0 * std::f32::consts::PI * f32::from_bits(frequency) / rate as f32;
            let alpha = omega.sin() / (2.0 * f32::from_bits(resonance));
            let cosine = omega.cos();
            let inverse_a0 = 1.0 / (1.0 + alpha);
            self.coefficients = [
                (1.0 - cosine) * 0.5 * inverse_a0,
                (1.0 - cosine) * inverse_a0,
                (1.0 - cosine) * 0.5 * inverse_a0,
                -2.0 * cosine * inverse_a0,
                (1.0 - alpha) * inverse_a0,
            ];
        }
        let [b0, b1, b2, a1, a2] = self.coefficients;
        let state = &mut self.states[channel];
        let filtered = b0 * sample + state.z1;
        state.z1 = b1 * sample - a1 * filtered + state.z2;
        state.z2 = b2 * sample - a2 * filtered;
        sample + (filtered - sample) * self.filter.wet()
    }
}

struct SoundSamples {
    samples: Box<dyn Source<Item = f32> + Send>,
    cursor: usize,
    pan: Arc<PanControl>,
    lowpass: Option<BusLowpass>,
}

impl SoundSamples {
    fn new(
        samples: Box<dyn Source<Item = f32> + Send>,
        pan: Arc<PanControl>,
        filter: Option<Arc<FilterControl>>,
    ) -> Self {
        Self {
            samples,
            cursor: 0,
            pan,
            lowpass: filter.map(|filter| BusLowpass::new(filter, 2)),
        }
    }
}

impl Iterator for SoundSamples {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let channel = self.cursor % 2;
        let mut sample = self.samples.next()?;
        self.cursor += 1;
        if let Some(lowpass) = &mut self.lowpass {
            sample = lowpass.apply(sample, channel, self.samples.sample_rate());
        }
        let gain = if channel == 0 {
            &self.pan.left
        } else {
            &self.pan.right
        };
        Some(sample * f32::from_bits(gain.load(Ordering::Relaxed)))
    }
}

impl Source for SoundSamples {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        self.samples.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.samples.total_duration()
    }
}

struct MusicStream {
    media: Media,
    decoder: MediaDecoder,
    looping: Arc<AtomicBool>,
    pan: Arc<PanControl>,
    channel: u16,
    lowpass: Option<BusLowpass>,
}

impl MusicStream {
    fn new(
        media: Media, looping: Arc<AtomicBool>, pan: Arc<PanControl>, filter: Option<Arc<FilterControl>>,
    ) -> Self {
        let decoder = media.decode().expect("music asset was validated when loaded");
        Self {
            lowpass: filter.map(|filter| BusLowpass::new(filter, decoder.channels() as usize)),
            media,
            decoder,
            looping,
            pan,
            channel: 0,
        }
    }
}

impl Iterator for MusicStream {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let sample = match self.decoder.next() {
            Some(sample) => sample,
            None if self.looping.load(Ordering::Relaxed) => {
                self.decoder = self.media.decode().expect("unchanged validated music asset");
                self.channel = 0;
                self.decoder.next()?
            }
            None => return None,
        };
        let mut sample = sample as f32 / 32768.0;
        if let Some(lowpass) = &mut self.lowpass {
            sample = lowpass.apply(sample, self.channel as usize, self.decoder.sample_rate());
        }
        let gain = if self.channel == 0 { &self.pan.left } else { &self.pan.right };
        self.channel = (self.channel + 1) % self.decoder.channels();
        Some(sample * f32::from_bits(gain.load(Ordering::Relaxed)))
    }
}

impl Source for MusicStream {
    fn current_frame_len(&self) -> Option<usize> {
        self.decoder.current_frame_len()
    }
    fn channels(&self) -> u16 {
        self.decoder.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.decoder.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        if self.looping.load(Ordering::Relaxed) {
            None
        } else {
            self.decoder.total_duration()
        }
    }
    fn try_seek(&mut self, position: Duration) -> Result<(), rodio::source::SeekError> {
        // Rodio's pinned Vorbis decoder does not seek. Reposition the original
        // stream by decoding from its beginning to the requested sample frame.
        let mut decoder = self.media.decode()
            .map_err(|error| rodio::source::SeekError::Other(Box::new(error)))?;
        let frames = (position.as_secs_f64() * decoder.sample_rate() as f64) as u64;
        let samples = frames * decoder.channels() as u64;
        for _ in 0..samples {
            if decoder.next().is_none() {
                break;
            }
        }
        self.decoder = decoder;
        self.channel = 0;
        Ok(())
    }
}

struct FilterFade {
    filter: Arc<FilterControl>,
    start: u64,
    duration: u64,
    from: f32,
    target: f32,
}

impl FilterFade {
    fn advance(&self, now: u64) -> bool {
        let elapsed = now - self.start;
        let active = elapsed < self.duration;
        let value = if active {
            self.from + (self.target - self.from) * (elapsed as f32 / self.duration as f32)
        } else {
            self.target
        };
        self.filter.wet.store(value.to_bits(), Ordering::Relaxed);
        active
    }
}

/// SoLoud advances mStreamTime on the device, even when the main thread is
/// blocked loading a map. Rodio's periodic source runs in that same callback
/// and does not create a playable instance or consume a voice slot.
struct DeviceOutput {
    _stream: OutputStream,
    handle: OutputStreamHandle,
    frames: Arc<AtomicU64>,
    rate: u32,
    automation: mpsc::Sender<FilterFade>,
}

impl DeviceOutput {
    fn frame(&self) -> u64 {
        self.frames.load(Ordering::Relaxed)
    }

    fn wet(&self, filter: &Arc<FilterControl>, target: f32, seconds: f32) {
        let from = filter.wet();
        if seconds > 0.0 && from == target {
            return;
        }
        self.automation.send(FilterFade {
            filter: Arc::clone(filter),
            start: self.frame(),
            duration: (seconds * self.rate as f32) as u64,
            from,
            target,
        }).unwrap();
    }
}

struct BuildingAmbientSnapshot {
    valid: AtomicBool,
    x: AtomicU32,
    y: AtomicU32,
    volume: AtomicU32,
    sound: AtomicI32,
}
impl BuildingAmbientSnapshot {
    fn new(x: f32, y: f32, volume: f32, sound: SoundId) -> Self {
        Self {
            valid: AtomicBool::new(true),
            x: AtomicU32::new(x.to_bits()),
            y: AtomicU32::new(y.to_bits()),
            volume: AtomicU32::new(volume.to_bits()),
            sound: AtomicI32::new(sound),
        }
    }
    fn update(&self, x: f32, y: f32, volume: f32, sound: SoundId) {
        self.x.store(x.to_bits(), Ordering::Relaxed);
        self.y.store(y.to_bits(), Ordering::Relaxed);
        self.volume.store(volume.to_bits(), Ordering::Relaxed);
        self.sound.store(sound, Ordering::Relaxed);
    }
}
impl AmbientSource for BuildingAmbientSnapshot {
    fn x(&self) -> f32 {
        f32::from_bits(self.x.load(Ordering::Relaxed))
    }
    fn y(&self) -> f32 {
        f32::from_bits(self.y.load(Ordering::Relaxed))
    }
    fn is_valid(&self) -> bool {
        self.valid.load(Ordering::Acquire)
    }
    fn should_ambient_sound(&self) -> bool {
        self.ambient_volume() > 0.00001
    }
    fn ambient_volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Relaxed))
    }
    fn ambient_sound(&self) -> SoundId {
        self.sound.load(Ordering::Relaxed)
    }
}
struct AmbientCameraSnapshot {
    menu: AtomicBool,
    playing: AtomicBool,
    x: AtomicU32,
    y: AtomicU32,
    falloff: AtomicU32,
    offsets: RwLock<BTreeMap<SoundId, f32>>,
}
impl AmbientCameraSnapshot {
    fn new() -> Self {
        Self {
            menu: AtomicBool::new(false),
            playing: AtomicBool::new(false),
            x: AtomicU32::new(0),
            y: AtomicU32::new(0),
            falloff: AtomicU32::new(16_000.0_f32.to_bits()),
            offsets: RwLock::new(BTreeMap::new()),
        }
    }
}
impl AmbientEnvironment for AmbientCameraSnapshot {
    fn is_menu(&self) -> bool {
        self.menu.load(Ordering::Acquire)
    }
    fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Acquire)
    }
    fn falloff(&self, sound: SoundId, x: f32, y: f32) -> f32 {
        let dx = x - f32::from_bits(self.x.load(Ordering::Relaxed));
        let dy = y - f32::from_bits(self.y.load(Ordering::Relaxed));
        let offset = self.offsets.read().unwrap().get(&sound).copied().unwrap_or(0.0);
        let distance = (dx * dx + dy * dy - offset * offset).max(0.0);
        (1.0 / (distance / f32::from_bits(self.falloff.load(Ordering::Relaxed)))).clamp(0.0, 1.0)
    }
}

pub type NativeAudio = Rc<std::cell::RefCell<NativeMixer>>;

pub struct NativeMixer {
    // OutputStream owns the device callback and must outlive every sink.
    output: Option<DeviceOutput>,
    file_tree: Rc<FileTree>,
    has_ordered_mods: bool,
    sounds: BTreeMap<SoundId, SoundAsset>,
    patch_audio: HashMap<usize, PatchAudio>,
    sound_names: HashMap<String, SoundId>,
    registered_sound_ids: HashMap<SoundId, SoundId>,
    sound_to_id: HashMap<SoundId, i32>,
    music: BTreeMap<MusicId, MusicAsset>,
    next_music: MusicId,
    music_names: HashMap<String, MusicId>,
    tree_music: HashMap<String, MusicId>,
    tree_sounds: HashMap<String, SoundId>,
    content_groups: HashMap<String, SoundId>,
    voices: BTreeMap<i32, Voice>,
    play_index: u32,
    next_auto_group: i32,
    routes: AudioRoutes,
    buses: Vec<BusState>,
    pub sfx_volume: f32,
    pub global_pitch: f32,
    default_sound_max_concurrent: i32,
    pub falloff: f32,
    pub camera_x: f32,
    pub camera_y: f32,
    pub camera_width: f32,
    ambient_environment: Arc<AmbientCameraSnapshot>,
    ambient_sources: Vec<(mindustry::world::BuildingRef, Arc<BuildingAmbientSnapshot>)>,
    ambient_thread: Option<AmbientThread>,
    ambient_output: Vec<SoundData>,
    dialogs: mindustry::ui::dialogs::base_dialog::BaseDialogSounds,
}

impl NativeMixer {
    pub(crate) fn editor_audio_name_exists(&self, name: &str) -> bool {
        self.sound_names.contains_key(name) || self.music_names.contains_key(name)
    }

    pub(crate) fn editor_audio_source(&self, name: &str, music: bool) -> Option<MapAudioSource> {
        if music {
            self.music_names
                .get(name)
                .copied()
                .map(MapAudioSource::Music)
        } else {
            self.sound_names
                .get(name)
                .copied()
                .map(MapAudioSource::Sound)
        }
    }

    /// MapAudioView's checkLazyLoad only resolves the source; it does not play.
    pub(crate) fn prepare_editor_audio(&mut self, source: MapAudioSource) -> std::io::Result<()> {
        match source {
            MapAudioSource::Sound(id) => {
                let asset = self.sounds.get_mut(&id).unwrap();
                asset.start_loading(None, None);
                if let SoundAssetData::Stream(media) = &asset.data && asset.inspected_duration.is_none() {
                    asset.inspected_duration = Some(inspect_audio_duration(media)?);
                }
            }
            MapAudioSource::Music(id) => {
                let asset = self.music.get_mut(&id).unwrap();
                if let Some(media) = &asset.stream && asset.inspected_duration.is_none() {
                    asset.inspected_duration = Some(inspect_audio_duration(media)?);
                }
            }
        }
        Ok(())
    }

    pub(crate) fn editor_audio_active(&self, source: MapAudioSource) -> bool {
        self.voices.values().any(|voice| voice.source == source && !voice.sink.empty())
    }

    pub(crate) fn editor_audio_playable(&self, source: MapAudioSource) -> bool {
        match source {
            MapAudioSource::Sound(id) => self.sounds[&id].valid() || self.sounds[&id].is_lazy(),
            MapAudioSource::Music(id) => self.music[&id].stream.is_some(),
        }
    }

    /// The caller has prepared a source's real duration before reading this view.
    pub(crate) fn editor_audio_view(&self, source: MapAudioSource) -> MapAudioSourceView {
        let active = self.editor_audio_active(source);
        match source {
            MapAudioSource::Sound(id) => {
                let asset = &self.sounds[&id];
                let length = match &asset.data {
                    SoundAssetData::Empty => 0.0,
                    SoundAssetData::Decoded(clip) => clip.duration,
                    SoundAssetData::Stream(_) => asset.inspected_duration.unwrap(),
                };
                MapAudioSourceView {
                    valid: asset.valid(),
                    is_lazy: asset.is_lazy(),
                    active,
                    playing: active,
                    length,
                    position: 0.0,
                }
            }
            MapAudioSource::Music(id) => {
                let asset = &self.music[&id];
                MapAudioSourceView {
                    valid: asset.stream.is_some(),
                    is_lazy: false,
                    active,
                    playing: self.music_is_playing(id),
                    length: if asset.stream.is_some() {
                        asset.inspected_duration.unwrap()
                    } else {
                        0.0
                    },
                    position: self.music_position(id),
                }
            }
        }
    }

    pub(crate) fn stop_editor_audio_source(&mut self, source: MapAudioSource) {
        match source {
            MapAudioSource::Sound(id) => self.stop_sound(id),
            MapAudioSource::Music(id) => self.music_stop(id),
        }
    }

    pub(crate) fn play_editor_audio_source(&mut self, source: MapAudioSource) {
        match source {
            MapAudioSource::Sound(id) => {
                self.play_sound_on_bus(id, self.sfx_volume, 1.0, 0.0, false, true, Some(self.routes.ui));
            }
            MapAudioSource::Music(id) => self.music_play(id),
        }
    }

    pub(crate) fn seek_editor_audio_source(
        &mut self,
        source: MapAudioSource,
        seconds: f32,
    ) -> std::io::Result<()> {
        if let MapAudioSource::Music(id) = source {
            if let Some(voice) = self.voices.get(&self.music[&id].voice) {
                voice.sink.try_seek(Duration::from_secs_f32(seconds))
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
            }
        }
        Ok(())
    }

    /// DataAudioLoader: IDs are independent of the loaded vanilla sound count.
    pub fn load_patch_audio(
        &mut self,
        owner: usize,
        sounds: &[&mindustry::modding::data::SoundAsset],
        music: &[&mindustry::modding::data::MusicAsset],
        cache: &mindustry::modding::data_asset_cache::DataAssetCache,
        world: &mut mindustry::core::World,
        headless: bool,
    ) -> AudioResult<()> {
        self.file_tree.bind_random_sounds(&self.sound_names);
        let patch = self.patch_audio.entry(owner).or_default();
        let mut next_sound = 100_001;
        for asset in sounds {
            let name = format!("dp-{}", asset.base.name.replace(' ', "_"));
            if patch.names.contains(&name) {
                crate::native_log::warn!("Duplicate audio file: {}", asset.base.name);
                continue;
            }
            let file = asset.base.cache_file(cache);
            let mut sound = patch_sound_asset(file.as_deref(), headless, self.routes.sound)?;
            let registered_id = next_sound;
            next_sound += 1;
            // Sound object identity is separate from its network registry ID;
            // a new map may reuse 100001 while old loop objects are disposed.
            let id = self.file_tree.allocate_sound_object();
            sound.entry_name = name.clone();
            self.sounds.insert(id, sound);
            patch.sounds.push(id);
            patch.sound_ids.push(registered_id);
            self.registered_sound_ids.insert(registered_id, id);
            self.sound_to_id.insert(id, registered_id);
            if headless || self.output.is_none() || file.is_none() {
                continue;
            }
            world.processors.globals.put_number(
                &format!("@sfx-{name}"),
                registered_id as f64,
                false,
            );
            let previous = self.sound_names.insert(name.clone(), id);
            patch.previous_sound_names.insert(name.clone(), previous);
            patch.names.insert(name.clone());
            patch.files.insert(file.unwrap(), name);
        }
        for asset in music {
            let name = format!("dp-{}", asset.base.name.replace(' ', "_"));
            if patch.names.contains(&name) {
                crate::native_log::warn!("Duplicate audio file: {}", asset.base.name);
                continue;
            }
            let file = asset.base.cache_file(cache);
            let id = self.next_music;
            self.next_music += 1;
            self.music.insert(
                id,
                MusicAsset::new(file.clone().filter(|_| !headless)),
            );
            patch.music.push(id);
            if headless || self.output.is_none() || file.is_none() {
                continue;
            }
            let previous = self.music_names.insert(name.clone(), id);
            patch.previous_music_names.insert(name.clone(), previous);
            patch.names.insert(name.clone());
            patch.files.insert(file.unwrap(), name);
        }
        Ok(())
    }

    pub fn unload_patch_audio(
        &mut self,
        owner: usize,
        world: &mut mindustry::core::World,
        headless: bool,
    ) {
        let Some(patch) = self.patch_audio.remove(&owner) else {
            return;
        };
        self.file_tree.bind_random_sounds(&self.sound_names);
        for sound in patch.sounds {
            self.sound_to_id.remove(&sound);
            self.stop_sound(sound);
            let asset = self.sounds.get_mut(&sound).unwrap();
            asset.data = SoundAssetData::Empty;
            asset.loading = None;
            asset.lazy = false;
        }
        for id in patch.sound_ids {
            self.registered_sound_ids.remove(&id);
        }
        for music in patch.music {
            self.music_stop(music);
            self.music.get_mut(&music).unwrap().stream = None;
        }
        for name in patch.names {
            if !headless {
                world.processors.globals.remove(&format!("@sfx-{name}"));
            }
        }
        for (name, previous) in patch.previous_sound_names {
            match previous {
                Some(id) => {
                    self.sound_names.insert(name, id);
                }
                None => {
                    self.sound_names.remove(&name);
                }
            }
        }
        for (name, previous) in patch.previous_music_names {
            match previous {
                Some(id) => {
                    self.music_names.insert(name, id);
                }
                None => {
                    self.music_names.remove(&name);
                }
            }
        }
    }
    pub fn patch_audio_name(&self, owner: usize, file: &Path) -> Option<&str> {
        self.patch_audio
            .get(&owner)?
            .files
            .get(file)
            .map(String::as_str)
    }

    fn open_output() -> AudioResult<DeviceOutput> {
        let device = rodio::cpal::default_host()
            .default_output_device()
            .ok_or_else(|| std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "No default audio output device",
            ))?;
        let config = device.default_output_config()?;
        let name = device.name()?;
        let sample_rate = config.sample_rate().0;
        let channels = config.channels();
        let (stream, handle) = OutputStream::try_from_device_config(&device, config)?;
        let frames = Arc::new(AtomicU64::new(0));
        let clock = Arc::clone(&frames);
        let (automation, updates) = mpsc::channel::<FilterFade>();
        let mut fades: Vec<FilterFade> = Vec::new();
        let mut frame = 0;
        let pulse = rodio::source::Zero::<f32>::new(channels, sample_rate);
        handle.play_raw(pulse.periodic_access(Duration::from_millis(1), move |_| {
            clock.store(frame, Ordering::Relaxed);
            while let Ok(update) = updates.try_recv() {
                fades.retain(|fade| !Arc::ptr_eq(&fade.filter, &update.filter));
                fades.push(update);
            }
            fades.retain(|fade| fade.advance(frame));
            // periodic_access rounds its period down to whole frames.
            frame += u64::from(sample_rate / 1000);
        }))?;
        crate::native_log::info!("[Audio] CPAL output: {name} / {sample_rate} Hz / {channels} channels");
        Ok(DeviceOutput { _stream: stream, handle, frames, rate: sample_rate, automation })
    }

    /// ClientLauncher queues generated Sounds/Musics before loading scripts.
    /// FileTree content requests and SoundPriority.init run after mod declarations.
    pub fn new(
        assets: &Path,
        file_tree: Rc<FileTree>,
        has_ordered_mods: bool,
        enabled: bool,
    ) -> AudioResult<NativeAudio> {
        // Arc Audio.initialize disables playback, not the asset manager or
        // Sounds protocol registry, when no output device can be opened.
        let output = match enabled.then(Self::open_output) {
            Some(Ok(output)) => Some(output),
            Some(Err(error)) => {
                crate::native_log::error!("Failed to initialize audio, disabling sound: {error}");
                None
            }
            None => None,
        };
        let initialized = output.is_some();
        let settings = mindustry::audio::AudioSettings::default();
        let mut audio = Self {
            output,
            file_tree,
            has_ordered_mods,
            sounds: BTreeMap::new(),
            patch_audio: HashMap::new(),
            sound_names: HashMap::new(),
            registered_sound_ids: HashMap::new(),
            sound_to_id: HashMap::new(),
            music: BTreeMap::new(),
            next_music: 0,
            music_names: HashMap::new(),
            tree_music: HashMap::new(),
            tree_sounds: HashMap::new(),
            content_groups: HashMap::new(),
            voices: BTreeMap::new(),
            play_index: 0,
            next_auto_group: -4,
            routes: settings.routes,
            buses: (0..3).map(|_| BusState::new(initialized)).collect(),
            sfx_volume: settings.sfx_volume,
            global_pitch: settings.global_pitch,
            default_sound_max_concurrent: settings.default_sound_max_concurrent,
            falloff: settings.falloff,
            camera_x: 0.0,
            camera_y: 0.0,
            camera_width: 1.0,
            ambient_environment: Arc::new(AmbientCameraSnapshot::new()),
            ambient_sources: Vec::new(),
            ambient_thread: None,
            ambient_output: Vec::new(),
            dialogs: Default::default(),
        };
        for bus in [AudioBus::SOUND, AudioBus::MUSIC, AudioBus::UI] {
            audio.play_bus(bus);
        }
        // SoundControl constructor installs its filter on the original soundBus.
        audio.setup_lowpass_filter(500.0, 1.0);
        // AssetsProcess leaves these two unloaded sentinel objects unregistered.
        audio.sound_names.insert("none".into(), -1);
        audio.sound_names.insert("unset".into(), -2);
        audio.sounds.insert(-1, SoundAsset::empty(audio.routes.sound));
        audio.sounds.insert(-2, SoundAsset::empty(audio.routes.sound));
        for path in audio_files(&assets.join("music"))? {
            let logical = path
                .strip_prefix(assets)?
                .to_string_lossy()
                .replace(char::from(92), "/");
            let id = audio.register_music(&logical);
            audio
                .music_names
                .insert(path.file_stem().unwrap().to_string_lossy().into_owned(), id);
        }
        for (index, path) in audio_files(&assets.join("sounds"))?.into_iter().enumerate() {
            let logical = path
                .strip_prefix(assets)?
                .to_string_lossy()
                .replace(char::from(92), "/");
            let id = index as SoundId;
            audio.register_sound(id, &logical);
            audio
                .sound_names
                .insert(path.file_stem().unwrap().to_string_lossy().into_owned(), id);
            audio.registered_sound_ids.insert(id, id);
            audio.sound_to_id.insert(id, id);
        }
        Ok(Rc::new(std::cell::RefCell::new(audio)))
    }

    pub fn request_mod_sounds(&mut self) {
        for (name, logical) in self.file_tree.requested_sounds() {
            self.request_sound(&name, Some(&logical));
        }
        self.file_tree.bind_random_sounds(&self.sound_names);
    }

    pub fn finish_loading(&mut self) {
        SoundPriority::default().init(self);
    }

    fn request_sound(&mut self, name: &str, logical: Option<&str>) -> SoundId {
        if let Some(&sound) = self.tree_sounds.get(name) {
            return sound;
        }
        let id = if let Some(logical) = logical {
            let id = match self.sound_names.get(logical) {
                Some(&id) => id,
                None => {
                    let id = self.file_tree.allocate_sound_object();
                    self.register_sound(id, logical);
                    id
                }
            };
            let stem = Path::new(logical).file_stem().unwrap().to_string_lossy();
            self.sound_names.entry(stem.into_owned()).or_insert(id);
            self.sound_names.insert(name.to_owned(), id);
            id
        } else {
            let id = self.file_tree.allocate_sound_object();
            self.sounds.insert(id, SoundAsset::empty(self.routes.sound));
            id
        };
        self.tree_sounds.insert(name.to_owned(), id);
        id
    }

    fn insert_music(&mut self, asset: MusicAsset) -> MusicId {
        let id = self.next_music;
        self.next_music += 1;
        self.music.insert(id, asset);
        id
    }

    fn register_music(&mut self, logical: &str) -> MusicId {
        let id = self.insert_music(MusicAsset::new(Some(self.file_tree.resolve(logical))));
        self.music_names.insert(logical.to_owned(), id);
        id
    }

    fn register_sound(&mut self, id: SoundId, logical: &str) {
        let file = self.file_tree.resolve(logical);
        self.sounds.insert(
            id,
            SoundAsset {
                entry_name: logical.to_owned(),
                file: Some(file),
                lazy: true,
                ..SoundAsset::empty(self.routes.sound)
            },
        );
        self.sound_names.insert(logical.to_owned(), id);
    }

    pub fn music_id(&self, name: &str) -> MusicId {
        self.music_names[name]
    }
    pub fn sound_id(&self, name: &str) -> SoundId {
        if name.starts_with("/random-sound/") {
            return self.file_tree.random_sound_id(name).unwrap();
        }
        self.sound_names[name]
    }
    /// GlobalVars.init exposes the registered file stems, not the full asset
    /// paths or the unloaded Sounds.none and Sounds.unset objects.
    pub(crate) fn register_logic_sounds(&self, globals: &mut mindustry::logic::GlobalVars) {
        for (&id, sound) in &self.sounds {
            if !sound.entry_name.is_empty() && let Some(file) = &sound.file {
                let name = file.file_stem().unwrap().to_string_lossy();
                let registered = self.registered_sound_id(id);
                globals.put_number(&format!("@sfx-{name}"), f64::from(registered), false);
            }
        }
    }
    /// ContentParser.Sound resolves unknown names to Sounds.none; preserve that
    /// behavior for inline effects whose asset-manager lookup happens here.
    pub fn loaded_sound_id(&self, name: &str) -> Option<SoundId> {
        if name.starts_with("/random-sound/") {
            return self.file_tree.random_sound_id(name);
        }
        let id = self.sound_names.get(name).copied()?;
        (!matches!(id, -1 | -2)).then_some(id)
    }
    /// Generated Sounds.getSound uses the registry, not native object identity.
    pub fn sound_from_registry(&self, id: i32) -> SoundId {
        self.registered_sound_ids.get(&id).copied().unwrap_or(-1)
    }
    pub fn registered_sound_id(&self, sound: SoundId) -> i32 {
        self.sound_to_id.get(&sound).copied().unwrap_or(-1)
    }
    pub fn music_count(&self) -> usize {
        self.music.len()
    }
    /// Arc Music.getPosition: actual mixer playback position, not elapsed UI time.
    pub fn music_position(&self, music: MusicId) -> f32 {
        self.voices.get(&self.music[&music].voice)
            .map_or(0.0, |voice| voice.sink.get_pos().as_secs_f32())
    }
    pub fn sound_count(&self) -> usize {
        self.sounds.len()
    }
    pub fn active_voice_count(&self) -> usize {
        self.voices
            .values()
            .filter(|voice| !voice.sink.empty() && !voice.info.paused())
            .count()
    }
    pub fn set_camera(&mut self, x: f32, y: f32, width: f32) {
        self.camera_x = x;
        self.camera_y = y;
        self.camera_width = width;
    }
    pub fn set_sfx_volume(&mut self, percent: i32) {
        if self.output.is_some() {
            self.sfx_volume = percent as f32 / 100.0;
        }
    }

    /// ResetEvent tears down the Java ambient collector immediately.  The
    /// world is replaced after the event, so waiting for the next ambient sync
    /// leaves the old source snapshots and thread alive during the reset.
    pub fn reset_ambient(&mut self) {
        if let Some(mut thread) = self.ambient_thread.take() {
            thread.stop();
        }
        self.ambient_sources.clear();
        self.ambient_output.clear();
    }

    /// Publish snapshots of the objects registered by BuildingComp.init.
    /// Neither the World nor BuildingRef (Rc) crosses into the 20 Hz worker.
    pub fn sync_world_ambient(
        &mut self,
        world: &mut mindustry::core::World,
        units: &mindustry::entities::UnitWorld,
        game: &mindustry::game::GameState,
        sound: &mut SoundControl,
    ) {
        self.ambient_environment.menu.store(game.is_menu(), Ordering::Release);
        self.ambient_environment.playing.store(game.is_playing(), Ordering::Release);
        self.ambient_environment.x.store(self.camera_x.to_bits(), Ordering::Relaxed);
        self.ambient_environment.y.store(self.camera_y.to_bits(), Ordering::Relaxed);
        self.ambient_environment.falloff.store(self.falloff.to_bits(), Ordering::Relaxed);
        if game.is_menu() {
            self.reset_ambient();
            return;
        }
        let Some((initial, incoming)) = world.pending_ambient.take() else {
            return;
        };

        let mut sources = std::mem::take(&mut self.ambient_sources);
        let values = |reference: &mindustry::world::BuildingRef| {
            let building = world.buildings.get(&reference.id())?;
            if &building.reference != reference || !world.building_is_valid(building) {
                return None;
            }
            let block = world.resolve_block(&building.block);
            let volume = mindustry::audio::ambient_source::building_volume(
                world, units, game, building, block,
            );
            Some((building.x, building.y, volume, self.sound_id(&block.ambient_sound)))
        };
        sources.retain(|(reference, source)| {
            if let Some((x, y, volume, sound)) = values(reference) {
                source.update(x, y, volume, sound);
                true
            } else {
                source.valid.store(false, Ordering::Release);
                false
            }
        });
        let mut register = |reference: mindustry::world::BuildingRef| {
            let (x, y, volume, sound) = values(&reference)?;
            let source = Arc::new(BuildingAmbientSnapshot::new(x, y, volume, sound));
            sources.push((reference, Arc::clone(&source)));
            Some(source as Arc<dyn AmbientSource + Send + Sync>)
        };
        let initial: Vec<_> = initial.into_iter().filter_map(&mut register).collect();
        let incoming: Vec<_> = incoming.into_iter().filter_map(register).collect();
        self.ambient_sources = sources;
        if !initial.is_empty() || !incoming.is_empty() {
            *self.ambient_environment.offsets.write().unwrap() = self.sounds.iter()
                .map(|(&id, asset)| (id, asset.falloff_offset))
                .collect();
        }
        let thread = self.ambient_thread.get_or_insert_with(|| AmbientThread::start(
            Arc::clone(&self.ambient_environment) as Arc<dyn AmbientEnvironment>,
            initial,
        ));
        for source in incoming {
            thread.add_source(source);
        }
        // SoundControl.updateLoops returns before consuming output on pause.
        if game.is_playing() {
            thread.copy_output(&mut self.ambient_output);
            sound.accept_ambient_data(&self.ambient_output);
        }
    }

    /// Publish finished lazy loads and release completed voices.
    pub fn update(&mut self) {
        let mut completed = Vec::new();
        for (&id, asset) in &mut self.sounds {
            let Some(load) = &asset.loading else {
                continue;
            };
            let result = match load.result.try_recv() {
                Ok(result) => result,
                Err(std::sync::mpsc::TryRecvError::Empty) => continue,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    panic!("sound decoder thread terminated without delivering its result")
                }
            };
            let mut load = asset.loading.take().unwrap();
            match result {
                Ok(clip) => {
                    asset.load_clip(clip, self.default_sound_max_concurrent, true);
                    if let Some(first) = load.first_play {
                        completed.push((id, first));
                    }
                    if let Some(complete) = load.complete.take() {
                        complete(true);
                    }
                }
                Err(error) => crate::native_log::error!("Error loading sound: {error}"),
            }
        }
        for (id, first) in completed {
            self.play_sound_on_bus(
                id,
                first.volume,
                first.pitch,
                first.pan,
                false,
                first.check_frame,
                first.bus,
            );
        }
        self.voices.retain(|_, voice| !voice.sink.empty());
    }

    pub(crate) fn sync_dialog_sounds(&mut self, ui: &mindustry::ui::Ui) {
        if self.dialogs.closed(ui) {
            self.play_ui("uiBack");
        }
    }

    pub fn play_ui(&mut self, name: &str) -> i32 {
        self.play_sound(self.sound_id(name), self.sfx_volume, 1.0, 0.0, false, true)
    }

    pub fn play_at(&mut self, sound: SoundId, x: f32, y: f32, pitch: f32, volume: f32) -> i32 {
        self.play_at_checked(sound, x, y, pitch, volume, true)
    }

    pub fn play_at_checked(
        &mut self,
        sound: SoundId,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
        check_frame: bool,
    ) -> i32 {
        let volume = self.calc_volume(sound, x, y) * volume;
        if volume < 0.005 {
            return -1;
        }
        self.play_sound(
            sound,
            volume,
            pitch,
            self.calc_pan(sound, x, y),
            false,
            check_frame,
        )
    }

    /// Positional playback routed through the UI bus, matching Sound.at(..., uiBus).
    pub fn play_at_ui(&mut self, sound: SoundId, x: f32, y: f32, pitch: f32, volume: f32) -> i32 {
        let volume = self.calc_volume(sound, x, y) * volume;
        if volume < 0.005 {
            return -1;
        }
        if sound == -1 || sound == -2 {
            return -1;
        }
        self.play_sound_on_bus(
            sound,
            volume,
            pitch,
            self.calc_pan(sound, x, y),
            false,
            true,
            Some(self.routes.ui),
        )
    }

    /// Source RandomSound.at: the parent Sound performs attenuation before
    /// RandomSound.play selects its child from the shared Mathf random stream.
    pub fn play_random_at(
        &mut self,
        random: &mut mindustry::arc::math::Rand,
        names: &[String],
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    ) -> i32 {
        let volume = self.calc_volume(-1, x, y) * volume;
        if volume < 0.005 || names.is_empty() {
            return -1;
        }
        let index = random.random_int_max(names.len() as i32 - 1) as usize;
        let sound = self.sound_id(&names[index]);
        self.play_sound_on_bus(
            sound,
            volume,
            pitch,
            self.calc_pan(-1, x, y),
            false,
            true,
            Some(self.routes.sound),
        )
    }

    pub fn play_sound(
        &mut self,
        sound: SoundId,
        volume: f32,
        pitch: f32,
        pan: f32,
        looping: bool,
        check_frame: bool,
    ) -> i32 {
        if sound == -1 || sound == -2 {
            return -1;
        }
        // RandomSound is not necessarily registered as a separate asset.
        let bus = self.sounds.get(&sound).map_or(Some(self.routes.sound), |asset| asset.bus);
        self.play_sound_on_bus(sound, volume, pitch, pan, looping, check_frame, bus)
    }

    fn play_sound_on_bus(
        &mut self,
        sound: SoundId,
        volume: f32,
        pitch: f32,
        pan: f32,
        looping: bool,
        check_frame: bool,
        bus: Option<AudioBus>,
    ) -> i32 {
        if self.output.is_none() {
            return -1;
        }
        // Sound.at has already culled inaudible parents. RandomSound forwards
        // the parent's bus and checkFrame to the selected child, so calls
        // through different groups still share the child's last voice.
        let sound = self.file_tree.sound_for_playback(sound, &self.sound_names);
        if matches!(sound, -1 | -2) {
            return -1;
        }
        let asset = self.sounds.get_mut(&sound).unwrap();
        if asset.loading.is_some() {
            return -1;
        }
        if !asset.valid() {
            asset.start_loading((!looping).then_some(PendingPlay {
                volume,
                pitch,
                pan,
                check_frame,
                bus,
            }), None);
            return -1;
        }
        if bus.is_none() || matches!(&asset.data, SoundAssetData::Decoded(clip) if clip.samples.is_empty())
        {
            return -1;
        }
        if check_frame
            && mindustry::arc::util::Time::time_since_millis(asset.last_played) <= asset.min_interval_millis
        {
            if volume > asset.last_volume {
                asset.last_volume = asset
                    .last_volume
                    .max((asset.last_volume + volume).min(volume * 1.25));
                let id = asset.last_voice;
                let volume = asset.last_volume;
                self.set_voice(id, pan, volume);
            }
            return -1;
        }
        let volume = if volume.is_finite() { volume } else { 0.0 };
        let pan = if pan.is_finite() { pan } else { 0.0 };
        let pitch = if pitch.is_finite() { pitch } else { 1.0 };
        asset.last_volume = volume;
        asset.last_played = mindustry::arc::util::Time::millis();
        let id = self.start_voice(
            MapAudioSource::Sound(sound),
            bus,
            volume,
            (pitch * self.global_pitch).clamp(0.0001, 10.0),
            pan.clamp(-1.0, 1.0),
            looping,
        );
        self.sounds.get_mut(&sound).unwrap().last_voice = id;
        id
    }
}

impl SoundBackend for NativeMixer {
    fn calc_volume(&self, sound: SoundId, x: f32, y: f32) -> f32 {
        self.calc_falloff(sound, x, y) * self.sfx_volume
    }
    fn calc_pan(&self, _sound: SoundId, x: f32, _y: f32) -> f32 {
        ((x - self.camera_x) / (self.camera_width / 2.0)).clamp(-0.9, 0.9)
    }
    fn calc_falloff(&self, sound: SoundId, x: f32, y: f32) -> f32 {
        let offset = self.sounds.get(&sound).map_or(0.0, |asset| asset.falloff_offset);
        let dx = x - self.camera_x;
        let dy = y - self.camera_y;
        let distance_squared = (dx * dx + dy * dy - offset * offset).max(0.0);
        (1.0 / (distance_squared / self.falloff)).clamp(0.0, 1.0)
    }
    fn loop_sound(&mut self, sound: SoundId, volume: f32, pitch: f32, pan: f32) -> i32 {
        self.play_sound(sound, volume, pitch, pan, true, true)
    }
    fn stop_voice(&mut self, id: i32) {
        if let Some(bus) = self.bus_for_id(id) {
            self.stop_bus_voice(bus, id);
        } else if let Some(voice) = self.voices.remove(&id) {
            voice.sink.stop();
        }
    }
    fn stop_sound(&mut self, sound: SoundId) {
        self.stop_source(MapAudioSource::Sound(sound));
    }
    fn set_voice(&mut self, id: i32, pan: f32, volume: f32) {
        self.mix_voice(id, pan.is_finite().then_some(pan), volume.is_finite().then_some(volume), None);
    }
    fn set_pitch(&mut self, id: i32, pitch: f32) {
        if pitch.is_finite() {
            self.mix_voice(id, None, None, Some(pitch.max(0.001)));
        }
    }
    fn protect_voice(&mut self, id: i32, protected: bool) {
        self.protect(id, protected);
    }
    fn is_voice_playing(&self, id: i32) -> bool {
        id > 0 && self.voice_valid(id)
    }
}

impl MusicBackend for NativeMixer {
    fn music_play(&mut self, music: MusicId) {
        let track = &self.music[&music];
        if track.stream.is_none() || self.output.is_none() {
            return;
        }
        if self.voices.get(&track.voice).is_some_and(|voice| voice.info.paused() && !voice.sink.empty()) {
            self.pause_voice(track.voice, false);
            return;
        }
        let id = self.start_voice(
            MapAudioSource::Music(music),
            Some(self.routes.music),
            track.volume,
            1.0,
            track.pan,
            track.looping,
        );
        self.music.get_mut(&music).unwrap().voice = id;
        self.protect_voice(id, true);
    }
    fn music_stop(&mut self, music: MusicId) {
        self.stop_source(MapAudioSource::Music(music));
        self.music.get_mut(&music).unwrap().voice = 0;
    }
    fn music_is_playing(&self, music: MusicId) -> bool {
        let id = self.music[&music].voice;
        id > 0 && self.voices.get(&id)
            .is_some_and(|voice| !voice.sink.empty() && !voice.info.paused())
    }
    fn music_set_looping(&mut self, music: MusicId, looping: bool) {
        let track = self.music.get_mut(&music).unwrap();
        track.looping = looping;
        if let Some(voice) = self.voices.get(&track.voice) {
            voice.looping.store(looping, Ordering::Relaxed);
        }
    }
    fn music_set_volume(&mut self, music: MusicId, volume: f32) {
        self.music.get_mut(&music).unwrap().volume = volume;
        self.mix_voice(self.music[&music].voice, None, Some(volume), None);
    }
    fn sound_bus_play(&mut self) {
        self.play_bus(self.routes.sound);
    }
    fn sound_bus_stop(&mut self) {
        self.stop_voice(self.buses[self.routes.sound.0].id);
        self.buses[self.routes.sound.0].id = 0;
    }
    fn music_bus_play(&mut self) {
        self.play_bus(self.routes.music);
    }
    fn sound_bus_set_paused(&mut self, paused: bool) {
        self.pause_voice(self.buses[self.routes.sound.0].id, paused);
    }
    fn setup_lowpass_filter(&mut self, frequency: f32, resonance: f32) {
        let Some(output) = &self.output else { return };
        let bus = &self.buses[self.routes.sound.0];
        if !bus.valid {
            return;
        }
        bus.filter.resonance.store(resonance.to_bits(), Ordering::Relaxed);
        bus.filter.frequency.store(frequency.to_bits(), Ordering::Release);
        if bus.current().is_some_and(|v| v.id == bus.id) {
            output.wet(&bus.filter, 0.0, 0.0);
        }
    }

    fn fade_lowpass_wet(&mut self, wet: f32, seconds: f32) {
        let id = self.buses[self.routes.sound.0].id;
        if let Some(bus) = self.bus_for_id(id) {
            let bus = &self.buses[bus.0];
            if bus.current().is_some_and(|v| v.id == id) && bus.filter.installed() {
                self.output.as_ref().unwrap().wet(&bus.filter, wet, seconds);
            }
        }
    }
    fn random_chance(&mut self, chance: f64) -> bool {
        chance >= 1.0 || (Mathf::random_range(0.0, 1.0) as f64) < chance
    }
    fn random_index(&mut self, length: usize) -> usize {
        Mathf::random_int_max(length as i32 - 1) as usize
    }
}

impl MusicAssets for NativeMixer {
    fn loaded_music(&self, name: &str) -> Option<MusicId> {
        self.music_names.get(name).copied()
    }
    fn has_ordered_mods(&self) -> bool {
        self.has_ordered_mods
    }
    fn audio_path(&self, name: &str) -> Option<String> {
        self.file_tree.audio_path(name)
    }
    fn load_music(&mut self, name: &str) -> MusicId {
        if let Some(&music) = self.tree_music.get(name) {
            return music;
        }
        let music = match self.audio_path(&format!("music/{name}")) {
            Some(logical) => self.register_music(&logical),
            None => self.insert_music(MusicAsset::new(None)),
        };
        self.tree_music.insert(name.to_owned(), music);
        music
    }
}

impl SoundPriorityBackend for NativeMixer {
    fn set_ui_bus(&mut self, name: &str) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().bus = Some(self.routes.ui);
    }
    fn set_priority(&mut self, name: &str, priority: f32) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().policy.priority = priority;
    }
    fn set_max_concurrent(&mut self, name: &str, max: i32) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().policy.max_concurrent = max;
    }
    fn set_concurrent_group(&mut self, name: &str, group: i32) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().policy.group = group;
    }
    fn set_min_concurrent_interrupt_fraction_all(&mut self, min: f32, fraction: f32) {
        for sound in self.sounds.values_mut().filter(|s| !s.entry_name.is_empty()) {
            // Sound.checkLazyLoad applies AudioSource.setParamsAfterLoad once
            // the real length is known, not while the source has no handle.
            sound.min_interrupt(min, Some(fraction)).unwrap();
        }
    }
    fn set_min_concurrent_interrupt(&mut self, name: &str, value: f32) {
        let id = self.sound_id(name);
        let sound = self.sounds.get_mut(&id).unwrap();
        sound.min_interrupt(value, None).unwrap();
    }
    fn set_falloff_offset(&mut self, name: &str, value: f32) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().falloff_offset = value;
    }
}

fn audio_files(directory: &Path) -> AudioResult<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            files.extend(audio_files(&entry.path())?);
        } else if matches!(
            entry
                .path()
                .extension()
                .and_then(|extension| extension.to_str()),
            Some("ogg" | "mp3" | "wav" | "flac")
        ) {
            files.push(entry.path());
        }
    }
    // AssetsProcess.processSounds assigns protocol IDs by Fi.name, not path.
    files.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
    Ok(files)
}
