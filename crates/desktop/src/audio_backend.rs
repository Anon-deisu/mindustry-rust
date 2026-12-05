// Source: Arc/arc-core/src/arc/audio/Audio.java
// Source: Arc/arc-core/src/arc/audio/Sound.java
// Source: Arc/arc-core/src/arc/audio/Music.java
// Source: Arc/arc-core/src/arc/audio/AudioSource.java
// Source: Arc/arc-core/src/arc/audio/AudioBus.java
// Source: core/src/mindustry/mod/DataAudioLoader.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
//! Native CPAL output and Rust Ogg/MP3 decoding for the core audio controllers.
use mindustry::{
    arc::math::{Mathf, Rand},
    audio::{
        AmbientEnvironment, AmbientSource, AmbientThread, MusicAssets, MusicBackend, MusicId,
        SoundBackend, SoundControl, SoundData, SoundId,
        sound_loop::VoiceStop,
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
    io::{BufReader, Cursor},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

type AudioResult<T> = Result<T, Box<dyn Error>>;
type MusicDecoder = Decoder<BufReader<fs::File>>;

/// The editor retains the same source object across list rebuilds and reloads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MapAudioSource {
    Sound(SoundId),
    Music(MusicId),
}

pub(crate) struct MapAudioSourceView {
    pub valid: bool,
    pub is_lazy: bool,
    pub active: bool,
    pub playing: bool,
    pub length: f32,
    pub position: f32,
}

fn decode_music(path: &Path) -> AudioResult<MusicDecoder> {
    Ok(Decoder::new(BufReader::new(fs::File::open(path)?))?)
}

fn inspect_audio_duration(path: &Path) -> std::io::Result<f32> {
    let decoder = Decoder::new(BufReader::new(fs::File::open(path)?))
        .map_err(|error| std::io::Error::other(error.to_string()))?;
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
    data: SoundAssetData,
    inspected_duration: Option<f32>,
    ui: bool,
    priority: f32,
    max_concurrent: usize,
    concurrent_group: Option<i32>,
    min_interrupt: f32,
    falloff_offset: f32,
    last_played: Option<Instant>,
    last_voice: i32,
    last_volume: f32,
}

struct MusicAsset {
    file: Option<PathBuf>,
    inspected_duration: Option<f32>,
    volume: f32,
    looping: Arc<AtomicBool>,
    sink: Option<Sink>,
    previous_voices: Vec<Sink>,
}

impl MusicAsset {
    fn stop(&mut self) {
        if let Some(sink) = self.sink.take() {
            sink.stop();
        }
        for sink in self.previous_voices.drain(..) {
            sink.stop();
        }
    }
}

enum SoundAssetData {
    Empty,
    Decoded(Clip),
    Lazy(PathBuf),
    Loading {
        result: std::sync::mpsc::Receiver<Result<Clip, String>>,
        first_play: Option<PendingPlay>,
    },
    Stream(PathBuf),
}
#[derive(Clone, Copy)]
struct PendingPlay {
    volume: f32,
    pitch: f32,
    pan: f32,
    check_frame: bool,
    ui_bus: bool,
}

type StereoFileDecoder =
    UniformSourceIterator<rodio::source::SamplesConverter<Decoder<BufReader<fs::File>>, f32>, f32>;
struct StreamSoundSamples {
    path: PathBuf,
    decoder: StereoFileDecoder,
    looping: bool,
}
fn decode_stream(path: &Path) -> AudioResult<StereoFileDecoder> {
    let decoder = Decoder::new(BufReader::new(fs::File::open(path)?))?;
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
        if !self.looping {
            return None;
        }
        self.decoder = decode_stream(&self.path).expect("registered sound stream remains readable");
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
        if self.looping {
            None
        } else {
            self.decoder.total_duration()
        }
    }
}

struct ClipSamples {
    clip: Clip,
    cursor: usize,
    looping: bool,
}
impl Iterator for ClipSamples {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.cursor == self.clip.samples.len() {
            if !self.looping || self.clip.samples.is_empty() {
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
        if self.looping {
            None
        } else {
            Some(Duration::from_secs_f32(self.clip.duration))
        }
    }
}

fn decode_clip(path: &Path) -> AudioResult<Clip> {
    let decoder = decode_stream(path)?;
    let sample_rate = decoder.sample_rate();
    let samples: Arc<[f32]> = decoder.collect::<Vec<_>>().into();
    let duration = samples.len() as f32 / (sample_rate as f32 * 2.0);
    Ok(Clip {
        samples,
        sample_rate,
        duration,
    })
}

fn patch_sound_data(file: Option<&Path>, headless: bool) -> AudioResult<SoundAssetData> {
    if headless || file.is_none() {
        return Ok(SoundAssetData::Empty);
    }
    let path = file.unwrap();
    if path.metadata()?.len() <= 100_000 {
        return Ok(SoundAssetData::Lazy(path.to_path_buf()));
    }
    Ok(match decode_stream(path) {
        Ok(_) => SoundAssetData::Stream(path.to_path_buf()),
        Err(error) => {
            // Sound.createStream keeps its Sound object after a decode error.
            eprintln!("Failed loading sound from {}: {error}", path.display());
            SoundAssetData::Empty
        }
    })
}

fn patch_music_file(file: Option<&Path>, headless: bool) -> Option<PathBuf> {
    if headless || file.is_none() {
        return None;
    }
    let path = file.unwrap();
    match decode_music(path) {
        Ok(_) => Some(path.to_path_buf()),
        Err(error) => {
            eprintln!("Failed loading music from {}: {error}", path.display());
            None
        }
    }
}

/// DataAudioLoader still owns Sound/Music objects and protocol registrations
/// when Core.audio.initialized is false. Only device playback and named asset /
/// logic-variable registration are skipped; image and bundle loading is separate.
pub struct OutputlessPatchAudio {
    sounds: BTreeMap<SoundId, SoundAssetData>,
    registry: BTreeMap<i32, SoundId>,
    music: Vec<Option<PathBuf>>,
}

impl Default for OutputlessPatchAudio {
    fn default() -> Self {
        Self {
            sounds: BTreeMap::new(),
            registry: BTreeMap::new(),
            music: Vec::new(),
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
        declarations: &mindustry::modding::declared_sounds::DeclaredSounds,
    ) -> AudioResult<()> {
        for (index, asset) in sounds.iter().enumerate() {
            let data = patch_sound_data(asset.base.cache_file(cache), headless)?;
            let object = declarations.allocate_sound_id();
            self.sounds.insert(object, data);
            self.registry.insert(100_001 + index as i32, object);
        }
        for asset in music {
            self.music
                .push(patch_music_file(asset.base.cache_file(cache), headless));
        }
        Ok(())
    }

    pub fn unload(&mut self) {
        for (_, object) in std::mem::take(&mut self.registry) {
            *self.sounds.get_mut(&object).unwrap() = SoundAssetData::Empty;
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
        result.set(pan);
        result
    }
    fn set(&self, pan: f32) {
        let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        self.left.store(angle.cos().to_bits(), Ordering::Relaxed);
        self.right.store(angle.sin().to_bits(), Ordering::Relaxed);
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
            frequency: AtomicU32::new(500.0_f32.to_bits()),
            resonance: AtomicU32::new(1.0_f32.to_bits()),
            wet: AtomicU32::new(0),
        }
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

struct SoundSamples {
    samples: Box<dyn Source<Item = f32> + Send>,
    cursor: usize,
    pan: Arc<PanControl>,
    filter: Option<Arc<FilterControl>>,
    states: [BiquadState; 2],
    coefficients: [f32; 5],
    frequency: u32,
    resonance: u32,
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
            filter,
            states: [BiquadState::default(); 2],
            coefficients: [0.0; 5],
            frequency: 0,
            resonance: 0,
        }
    }
}

impl Iterator for SoundSamples {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let channel = self.cursor % 2;
        let mut sample = self.samples.next()?;
        self.cursor += 1;
        if let Some(filter) = &self.filter {
            let frequency = filter.frequency.load(Ordering::Relaxed);
            let resonance = filter.resonance.load(Ordering::Relaxed);
            if frequency != self.frequency || resonance != self.resonance {
                self.frequency = frequency;
                self.resonance = resonance;
                let omega = 2.0 * std::f32::consts::PI * f32::from_bits(frequency)
                    / self.samples.sample_rate() as f32;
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
            sample += (filtered - sample) * filter.wet();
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
    file: PathBuf,
    decoder: MusicDecoder,
    looping: Arc<AtomicBool>,
}

impl MusicStream {
    fn new(file: PathBuf, looping: Arc<AtomicBool>) -> Self {
        let decoder = decode_music(&file).expect("music asset was validated when loaded");
        Self {
            file,
            decoder,
            looping,
        }
    }
}

impl Iterator for MusicStream {
    type Item = i16;
    fn next(&mut self) -> Option<i16> {
        if let Some(sample) = self.decoder.next() {
            return Some(sample);
        }
        if !self.looping.load(Ordering::Relaxed) {
            return None;
        }
        self.decoder = decode_music(&self.file).expect("unchanged validated music asset");
        self.decoder.next()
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
        let file = fs::File::open(&self.file)
            .map_err(|error| rodio::source::SeekError::Other(Box::new(error)))?;
        let mut decoder = Decoder::new(BufReader::new(file)).map_err(|error| {
            rodio::source::SeekError::Other(Box::new(std::io::Error::other(error.to_string())))
        })?;
        let frames = (position.as_secs_f64() * decoder.sample_rate() as f64) as u64;
        let samples = frames * decoder.channels() as u64;
        for _ in 0..samples {
            if decoder.next().is_none() {
                break;
            }
        }
        self.decoder = decoder;
        Ok(())
    }
}

struct Voice {
    sound: SoundId,
    ui_bus: bool,
    playback: Rc<NativeVoicePlayback>,
    pan: Arc<PanControl>,
    started: Instant,
    protected: bool,
}

struct NativeVoicePlayback {
    sink: Sink,
    active: AtomicBool,
}

impl NativeVoicePlayback {
    fn is_playing(&self) -> bool {
        self.active.load(Ordering::Relaxed) && !self.sink.empty()
    }
}

impl std::fmt::Debug for NativeVoicePlayback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeVoicePlayback")
            .field("active", &self.active.load(Ordering::Relaxed)).finish()
    }
}

impl VoiceStop for NativeVoicePlayback {
    fn stop(&self) {
        self.active.store(false, Ordering::Relaxed);
        self.sink.stop();
    }
}

struct FilterFade {
    from: f32,
    target: f32,
    elapsed: f32,
    duration: f32,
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
        let offset = self.offsets.read().unwrap()[&sound];
        let distance = (dx * dx + dy * dy - offset * offset).max(0.0);
        (1.0 / (distance / f32::from_bits(self.falloff.load(Ordering::Relaxed)))).clamp(0.0, 1.0)
    }
}

pub struct NativeAudio {
    // OutputStream owns the device callback and must outlive every sink.
    _stream: OutputStream,
    handle: OutputStreamHandle,
    file_tree: Rc<FileTree>,
    has_ordered_mods: bool,
    sounds: BTreeMap<SoundId, SoundAsset>,
    next_sound: SoundId,
    declared_sounds: mindustry::modding::declared_sounds::DeclaredSounds,
    patch_audio: HashMap<usize, PatchAudio>,
    sound_names: HashMap<String, SoundId>,
    registered_sound_ids: HashMap<SoundId, SoundId>,
    music: BTreeMap<MusicId, MusicAsset>,
    next_music: MusicId,
    music_names: HashMap<String, MusicId>,
    tree_music: HashMap<String, MusicId>,
    voices: BTreeMap<i32, Voice>,
    next_voice: i32,
    filter: Arc<FilterControl>,
    filter_fade: Option<FilterFade>,
    sound_bus_running: bool,
    sound_bus_paused: bool,
    music_bus_running: bool,
    random: Rand,
    pub sfx_volume: f32,
    pub global_pitch: f32,
    pub falloff: f32,
    pub camera_x: f32,
    pub camera_y: f32,
    pub camera_width: f32,
    pub output_device: String,
    pub output_sample_rate: u32,
    pub output_channels: u16,
    ambient_environment: Arc<AmbientCameraSnapshot>,
    ambient_sources: BTreeMap<mindustry::EntityId, Arc<BuildingAmbientSnapshot>>,
    ambient_thread: Option<AmbientThread>,
    ambient_output: Vec<SoundData>,
}

impl NativeAudio {
    /// Audio's synchronous callbacks consume the same random stream as their
    /// caller. No world or entity borrow is retained by the device backend.
    pub fn with_random<R>(&mut self, random: &mut Rand, run: impl FnOnce(&mut Self) -> R) -> R {
        std::mem::swap(&mut self.random, random);
        let result = run(self);
        std::mem::swap(&mut self.random, random);
        result
    }

    pub fn load_content_sounds(
        &mut self,
        declarations: &mindustry::modding::declared_sounds::DeclaredSounds,
    ) -> AudioResult<()> {
        use mindustry::modding::declared_sounds::ContentSoundKind;

        for (name, &id) in &self.sound_names {
            declarations.bind_loaded_name(name, id);
        }
        let requests = declarations.requests().to_vec();
        for request in requests {
            if let ContentSoundKind::Named(name) = &request.kind {
                let sound = request.sound_id;
                self.content_sound(sound, name);
                self.sound_names.insert(request.binding.clone(), sound);
                declarations.bind_loaded_name(&request.binding, sound);
            }
        }
        Ok(())
    }

    fn insert_content_sound(&mut self, id: SoundId, data: SoundAssetData) {
        let loaded = matches!(&data, SoundAssetData::Decoded(_) | SoundAssetData::Lazy(_));
        self.sounds.insert(id, SoundAsset {
            data,
            inspected_duration: None,
            ui: false,
            priority: 0.0,
            max_concurrent: if loaded { 6 } else { 0 },
            concurrent_group: None,
            min_interrupt: 0.0,
            falloff_offset: 0.0,
            last_played: None,
            last_voice: -1,
            last_volume: 0.0,
        });
        self.ambient_environment.offsets.write().unwrap().insert(id, 0.0);
    }

    fn content_sound(&mut self, id: SoundId, name: &str) {
        if self.sounds.contains_key(&id) {
            return;
        }
        // FileTree.loadSound creates and caches an actual empty Sound when no
        // file exists; it does not replace that object with Sounds.none.
        let logical = self.file_tree.audio_path(&format!("sounds/{name}"));
        let data = match &logical {
            Some(logical) => SoundAssetData::Lazy(self.file_tree.resolve(logical)),
            None => {
                eprintln!("Audio file not found: sounds/{name} (.mp3 or .ogg)");
                SoundAssetData::Empty
            }
        };
        self.insert_content_sound(id, data);
        if let Some(logical) = logical {
            self.declared_sounds.bind_loaded_name(&logical, id);
            self.sound_names.insert(logical, id);
        }
    }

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
                match &asset.data {
                    SoundAssetData::Lazy(path) => {
                        let path = path.clone();
                        let (sender, result) = std::sync::mpsc::channel();
                        std::thread::spawn(move || {
                            sender.send(
                                decode_clip(&path)
                                    .map_err(|error| format!("{}: {error}", path.display())),
                            )
                        });
                        asset.data = SoundAssetData::Loading {
                            result,
                            first_play: None,
                        };
                    }
                    SoundAssetData::Stream(path) if asset.inspected_duration.is_none() => {
                        asset.inspected_duration = Some(inspect_audio_duration(path)?);
                    }
                    _ => {}
                }
            }
            MapAudioSource::Music(id) => {
                let asset = self.music.get_mut(&id).unwrap();
                if let Some(file) = &asset.file {
                    if asset.inspected_duration.is_none() {
                        asset.inspected_duration = Some(inspect_audio_duration(file)?);
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn editor_audio_active(&self, source: MapAudioSource) -> bool {
        match source {
            MapAudioSource::Sound(id) => self
                .voices
                .values()
                .any(|voice| voice.sound == id && voice.playback.is_playing()),
            MapAudioSource::Music(id) => {
                let track = &self.music[&id];
                track.sink.iter().chain(&track.previous_voices).any(|sink| !sink.empty())
            }
        }
    }

    pub(crate) fn editor_audio_playable(&self, source: MapAudioSource) -> bool {
        match source {
            MapAudioSource::Sound(id) => !matches!(self.sounds[&id].data, SoundAssetData::Empty),
            MapAudioSource::Music(id) => self.music[&id].file.is_some(),
        }
    }

    /// The caller has prepared a source's real duration before reading this view.
    pub(crate) fn editor_audio_view(&self, source: MapAudioSource) -> MapAudioSourceView {
        let active = self.editor_audio_active(source);
        match source {
            MapAudioSource::Sound(id) => {
                let asset = &self.sounds[&id];
                let (valid, is_lazy, length) = match &asset.data {
                    SoundAssetData::Empty => (false, false, 0.0),
                    SoundAssetData::Lazy(_) => (false, true, 0.0),
                    SoundAssetData::Loading { .. } => (false, true, 0.0),
                    SoundAssetData::Decoded(clip) => (true, false, clip.duration),
                    SoundAssetData::Stream(_) => (true, false, asset.inspected_duration.unwrap()),
                };
                MapAudioSourceView {
                    valid,
                    is_lazy,
                    active,
                    playing: active,
                    length,
                    position: 0.0,
                }
            }
            MapAudioSource::Music(id) => {
                let asset = &self.music[&id];
                MapAudioSourceView {
                    valid: asset.file.is_some(),
                    is_lazy: false,
                    active,
                    playing: self.music_is_playing(id),
                    length: if asset.file.is_some() {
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
                self.play_sound_on_bus(id, self.sfx_volume, 1.0, 0.0, false, true, true);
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
            if let Some(sink) = &self.music[&id].sink {
                sink.try_seek(Duration::from_secs_f32(seconds))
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
        let patch = self.patch_audio.entry(owner).or_default();
        let mut next_sound = 100_001;
        for asset in sounds {
            let name = format!("dp-{}", asset.base.name.replace(' ', "_"));
            if patch.names.contains(&name) {
                eprintln!("Duplicate audio file: {}", asset.base.name);
                continue;
            }
            let file = asset.base.cache_file(cache);
            let data = patch_sound_data(file, headless)?;
            let registered_id = next_sound;
            next_sound += 1;
            // Sound object identity is separate from its network registry ID;
            // a new map may reuse 100001 while old loop objects are disposed.
            let id = self.declared_sounds.allocate_sound_id();
            // Sound.createStream bypasses Sound.load's default concurrency cap.
            let max_concurrent = if matches!(&data, SoundAssetData::Lazy(_)) {
                6
            } else {
                0
            };
            self.sounds.insert(
                id,
                SoundAsset {
                    data,
                    inspected_duration: None,
                    ui: false,
                    priority: 0.0,
                    max_concurrent,
                    concurrent_group: None,
                    min_interrupt: 0.0,
                    falloff_offset: 0.0,
                    last_played: None,
                    last_voice: -1,
                    last_volume: 0.0,
                },
            );
            patch.sounds.push(id);
            self.ambient_environment
                .offsets
                .write()
                .unwrap()
                .insert(id, 0.0);
            patch.sound_ids.push(registered_id);
            self.registered_sound_ids.insert(registered_id, id);
            if headless || file.is_none() {
                continue;
            }
            world.processors.globals.put_number(
                &format!("@sfx-{name}"),
                registered_id as f64,
                false,
            );
            let previous = self.sound_names.insert(name.clone(), id);
            self.declared_sounds.bind_loaded_name(&name, id);
            patch.previous_sound_names.insert(name.clone(), previous);
            patch.names.insert(name.clone());
            patch.files.insert(file.unwrap().to_path_buf(), name);
        }
        for asset in music {
            let name = format!("dp-{}", asset.base.name.replace(' ', "_"));
            if patch.names.contains(&name) {
                eprintln!("Duplicate audio file: {}", asset.base.name);
                continue;
            }
            let file = asset.base.cache_file(cache);
            let music_file = patch_music_file(file, headless);
            let id = self.next_music;
            self.next_music += 1;
            self.music.insert(
                id,
                MusicAsset {
                    file: music_file,
                    inspected_duration: None,
                    volume: 1.0,
                    looping: Arc::new(AtomicBool::new(false)),
                    sink: None,
                    previous_voices: Vec::new(),
                },
            );
            patch.music.push(id);
            if headless || file.is_none() {
                continue;
            }
            let previous = self.music_names.insert(name.clone(), id);
            patch.previous_music_names.insert(name.clone(), previous);
            patch.names.insert(name.clone());
            patch.files.insert(file.unwrap().to_path_buf(), name);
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
        for sound in patch.sounds {
            let voices: Vec<_> = self
                .voices
                .iter()
                .filter_map(|(&id, voice)| (voice.sound == sound).then_some(id))
                .collect();
            for voice in voices {
                self.stop_voice(voice);
            }
            self.sounds.get_mut(&sound).unwrap().data = SoundAssetData::Empty;
        }
        for id in patch.sound_ids {
            self.registered_sound_ids.remove(&id);
        }
        for music in patch.music {
            let track = self.music.get_mut(&music).unwrap();
            track.stop();
            track.file = None;
        }
        for name in patch.names {
            if !headless {
                world
                    .processors
                    .globals
                    .vars
                    .remove(&format!("@sfx-{name}"));
            }
        }
        for (name, previous) in patch.previous_sound_names {
            match previous {
                Some(id) => {
                    self.declared_sounds.bind_loaded_name(&name, id);
                    self.sound_names.insert(name, id);
                }
                None => {
                    self.declared_sounds.remove_loaded_name(&name);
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

    pub fn new(assets: &Path) -> AudioResult<Self> {
        let declarations = mindustry::modding::declared_sounds::DeclaredSounds::default();
        Self::declare_sound_sources(assets, &declarations)?;
        Self::new_with_tree(
            assets,
            Rc::new(FileTree::new(Some(assets.to_path_buf()))),
            false,
            &declarations,
        )
    }

    /// Declare the original generated Sound objects before content constructors
    /// capture them. Opening the audio device later fills these same objects.
    pub fn declare_sound_sources(
        assets: &Path,
        declarations: &mindustry::modding::declared_sounds::DeclaredSounds,
    ) -> AudioResult<()> {
        for path in audio_files(&assets.join("sounds"))? {
            let name = path.file_stem().unwrap().to_string_lossy();
            let logical = path.strip_prefix(assets)?.to_string_lossy().replace(char::from(92), "/");
            let id = declarations.reference(&name);
            declarations.bind_loaded_name(&name, id);
            declarations.bind_loaded_name(&logical, id);
        }
        Ok(())
    }

    /// Generated requests retain their logical path and protocol ID; the same
    /// canonical FileTree resolves enabled mod overrides.
    pub fn new_with_tree(
        assets: &Path,
        file_tree: Rc<FileTree>,
        has_ordered_mods: bool,
        declarations: &mindustry::modding::declared_sounds::DeclaredSounds,
    ) -> AudioResult<Self> {
        let device = rodio::cpal::default_host()
            .default_output_device()
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "No default audio output device",
                )
            })?;
        let configuration = device.default_output_config()?;
        let output_device = device.name()?;
        let output_sample_rate = configuration.sample_rate().0;
        let output_channels = configuration.channels();
        let (stream, handle) = OutputStream::try_from_device_config(&device, configuration)?;
        let seed = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos() as i64;
        let mut audio = Self {
            _stream: stream,
            handle,
            file_tree,
            has_ordered_mods,
            sounds: BTreeMap::new(),
            next_sound: 0,
            declared_sounds: declarations.clone(),
            patch_audio: HashMap::new(),
            sound_names: HashMap::new(),
            registered_sound_ids: HashMap::new(),
            music: BTreeMap::new(),
            next_music: 0,
            music_names: HashMap::new(),
            tree_music: HashMap::new(),
            voices: BTreeMap::new(),
            next_voice: 1,
            filter: Arc::new(FilterControl::new()),
            filter_fade: None,
            sound_bus_running: true,
            sound_bus_paused: false,
            music_bus_running: true,
            random: Rand::new(seed),
            sfx_volume: 1.0,
            global_pitch: 1.0,
            falloff: 16_000.0,
            camera_x: 0.0,
            camera_y: 0.0,
            camera_width: 1.0,
            output_device,
            output_sample_rate,
            output_channels,
            ambient_environment: Arc::new(AmbientCameraSnapshot::new()),
            ambient_sources: BTreeMap::new(),
            ambient_thread: None,
            ambient_output: Vec::new(),
        };
        // AssetsProcess leaves these two unloaded sentinel objects unregistered.
        audio.sound_names.insert("none".into(), -1);
        audio.sound_names.insert("unset".into(), -2);
        for path in audio_files(&assets.join("music"))? {
            let logical = path
                .strip_prefix(assets)?
                .to_string_lossy()
                .replace(char::from(92), "/");
            let id = audio.register_music(&audio.file_tree.resolve(&logical), &logical)?;
            audio
                .music_names
                .insert(path.file_stem().unwrap().to_string_lossy().into_owned(), id);
        }
        for path in audio_files(&assets.join("sounds"))? {
            let logical = path
                .strip_prefix(assets)?
                .to_string_lossy()
                .replace(char::from(92), "/");
            let id = audio.register_sound(&audio.file_tree.resolve(&logical), &logical)?;
            audio
                .sound_names
                .insert(path.file_stem().unwrap().to_string_lossy().into_owned(), id);
        }
        SoundPriority::default().init(&mut audio);
        eprintln!(
            "[Audio] CPAL output: {} / {} Hz / {} channels; {} music, {} sounds",
            audio.output_device,
            audio.output_sample_rate,
            audio.output_channels,
            audio.music.len(),
            audio.sounds.len()
        );
        Ok(audio)
    }

    fn register_music(&mut self, path: &Path, logical: &str) -> AudioResult<MusicId> {
        decode_music(path)?;
        let id = self.next_music;
        self.next_music += 1;
        self.music.insert(
            id,
            MusicAsset {
                file: Some(path.to_path_buf()),
                inspected_duration: None,
                volume: 1.0,
                looping: Arc::new(AtomicBool::new(false)),
                sink: None,
                previous_voices: Vec::new(),
            },
        );
        self.music_names.insert(logical.to_owned(), id);
        Ok(id)
    }

    fn register_sound(&mut self, path: &Path, logical: &str) -> AudioResult<SoundId> {
        let bytes: Arc<[u8]> = fs::read(path)?.into();
        let decoder = Decoder::new(Cursor::new(bytes))?;
        let sample_rate = decoder.sample_rate();
        let samples: Arc<[f32]> =
            UniformSourceIterator::new(decoder.convert_samples::<f32>(), 2, sample_rate)
                .collect::<Vec<_>>()
                .into();
        let duration = samples.len() as f32 / (sample_rate as f32 * 2.0);
        let wire = self.next_sound;
        self.next_sound += 1;
        let name = Path::new(logical).file_stem().unwrap().to_string_lossy();
        let id = self.declared_sounds.reference(&name);
        self.sounds.insert(
            id,
            SoundAsset {
                inspected_duration: Some(duration),
                data: SoundAssetData::Decoded(Clip {
                    samples,
                    sample_rate,
                    duration,
                }),
                ui: Path::new(logical)
                    .parent()
                    .and_then(Path::file_name)
                    .is_some_and(|name| name == "ui"),
                priority: 0.0,
                max_concurrent: 6,
                concurrent_group: None,
                min_interrupt: 0.0,
                falloff_offset: 0.0,
                last_played: None,
                last_voice: -1,
                last_volume: 0.0,
            },
        );
        self.sound_names.insert(logical.to_owned(), id);
        self.declared_sounds.bind_loaded_name(logical, id);
        self.declared_sounds.bind_loaded_name(&name, id);
        self.registered_sound_ids.insert(wire, id);
        Ok(id)
    }

    pub fn music_id(&self, name: &str) -> MusicId {
        self.music_names[name]
    }
    pub fn sound_id(&self, name: &str) -> SoundId {
        self.sound_names.get(name).copied()
            .or_else(|| self.declared_sounds.sound_id(name)).unwrap()
    }
    /// Generated Sounds.getSound uses the registry, not native object identity.
    pub fn sound_from_registry(&self, id: i32) -> SoundId {
        self.registered_sound_ids.get(&id).copied().unwrap_or(-1)
    }
    pub fn registered_sound_id(&self, sound: SoundId) -> i32 {
        self.registered_sound_ids
            .iter()
            .find_map(|(&id, &object)| (object == sound).then_some(id))
            .unwrap_or(-1)
    }
    pub fn music_count(&self) -> usize {
        self.music.len()
    }
    /// Arc Music.getPosition: actual mixer playback position, not elapsed UI time.
    pub fn music_position(&self, music: MusicId) -> f32 {
        self.music[&music]
            .sink
            .as_ref()
            .filter(|sink| !sink.empty())
            .map_or(0.0, |sink| sink.get_pos().as_secs_f32())
    }
    pub fn sound_count(&self) -> usize {
        self.sounds.len()
    }
    pub fn active_voice_count(&self) -> usize {
        self.voices
            .values()
            .filter(|voice| voice.playback.is_playing())
            .count()
    }
    pub fn set_camera(&mut self, x: f32, y: f32, width: f32) {
        self.camera_x = x;
        self.camera_y = y;
        self.camera_width = width;
    }
    pub fn set_sfx_volume(&mut self, percent: i32) {
        self.sfx_volume = percent as f32 / 100.0;
    }

    /// Publishes read-only values, never the !Send World or its entity groups.
    /// Call after SoundControl.update: upstream copies 20 Hz ambient output after
    /// consuming this frame's loop accumulator, preparing the next frame.
    pub fn sync_world_ambient(
        &mut self,
        world: &mindustry::core::World,
        env_attrs: &mindustry::world::blocks::Attributes,
        is_game: bool,
        is_playing: bool,
        sound: &mut SoundControl,
    ) {
        self.ambient_environment
            .menu
            .store(!is_game, Ordering::Release);
        self.ambient_environment
            .playing
            .store(is_playing, Ordering::Release);
        self.ambient_environment
            .x
            .store(self.camera_x.to_bits(), Ordering::Relaxed);
        self.ambient_environment
            .y
            .store(self.camera_y.to_bits(), Ordering::Relaxed);
        self.ambient_environment
            .falloff
            .store(self.falloff.to_bits(), Ordering::Relaxed);
        if !is_game {
            if let Some(mut thread) = self.ambient_thread.take() {
                thread.stop();
            }
            self.ambient_sources.clear();
            self.ambient_output.clear();
            return;
        }
        self.ambient_sources.retain(|id, source| {
            let valid = world.buildings.get(id).is_some_and(|building| {
                !building.dead && world.resolve_block(&building.block).ambient_sound != "none"
            });
            if !valid {
                source.valid.store(false, Ordering::Release);
            }
            valid
        });
        let mut fresh = Vec::new();
        for (&id, building) in &world.buildings {
            let block = world.resolve_block(&building.block);
            if building.dead || block.ambient_sound == "none" {
                continue;
            }
            let sound_id = self.sound_id(&block.ambient_sound);
            let volume = world
                .production
                .ambient_volume(world, building, env_attrs)
                .or_else(|| world.defense.repair_turret_ambient_volume(building, block))
                .or_else(|| mindustry::world::blocks::distribution::runtime::LogisticsRuntime::ambient_volume(world,building))
                .unwrap_or_else(|| {
                    if building.should_consume() {
                        block.ambient_sound_volume * building.efficiency
                    } else {
                        0.0
                    }
                });
            if let Some(source) = self.ambient_sources.get(&id) {
                source.update(building.x, building.y, volume, sound_id);
            } else {
                let source = Arc::new(BuildingAmbientSnapshot::new(
                    building.x, building.y, volume, sound_id,
                ));
                self.ambient_sources.insert(id, Arc::clone(&source));
                fresh.push(source as Arc<dyn AmbientSource + Send + Sync>);
            }
        }
        *self.ambient_environment.offsets.write().unwrap() = self
            .sounds
            .iter()
            .map(|(&id, sound)| (id, sound.falloff_offset))
            .chain(self.declared_sounds.requests().iter().filter_map(|request| {
                match &request.kind {
                    mindustry::modding::declared_sounds::ContentSoundKind::Random(_) => {
                        Some((request.sound_id, 0.0))
                    }
                    mindustry::modding::declared_sounds::ContentSoundKind::Named(_) => None,
                }
            }))
            .collect();
        if !fresh.is_empty() {
            if let Some(thread) = &self.ambient_thread {
                for source in fresh {
                    thread.add_source(source);
                }
            } else {
                self.ambient_thread = Some(AmbientThread::start(
                    Arc::clone(&self.ambient_environment) as Arc<dyn AmbientEnvironment>,
                    fresh,
                ));
            }
        }
        if let Some(thread) = &self.ambient_thread {
            thread.copy_output(&mut self.ambient_output);
            sound.accept_ambient_data(&self.ambient_output);
        }
    }

    /// Advance device-side filter automation and release completed voices.
    pub fn update(&mut self, delta_seconds: f32) {
        let mut completed = Vec::new();
        for (&id, asset) in &mut self.sounds {
            if let SoundAssetData::Loading { result, first_play } = &mut asset.data {
                match result.try_recv() {
                    Ok(Ok(clip)) => {
                        let first = first_play.take();
                        asset.data = SoundAssetData::Decoded(clip);
                        if let Some(first) = first {
                            completed.push((id, first));
                        }
                    }
                    Ok(Err(error)) => {
                        eprintln!("Error loading sound: {error}");
                        asset.data = SoundAssetData::Empty;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        panic!("sound decoder thread terminated without delivering its result")
                    }
                }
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
                first.ui_bus,
            );
        }
        self.voices.retain(|_, voice| voice.playback.is_playing());
        for track in self.music.values_mut() {
            track.previous_voices.retain(|sink| !sink.empty());
        }
        if let Some(fade) = &mut self.filter_fade {
            fade.elapsed += delta_seconds;
            let progress = (fade.elapsed / fade.duration).clamp(0.0, 1.0);
            self.filter.wet.store(
                (fade.from + (fade.target - fade.from) * progress).to_bits(),
                Ordering::Relaxed,
            );
            if progress >= 1.0 {
                self.filter_fade = None;
            }
        }
    }

    pub fn play_ui(&mut self, name: &str) -> i32 {
        self.play_sound(self.sound_id(name), self.sfx_volume, 1.0, 0.0, false, true)
    }

    pub fn play_at(&mut self, sound: SoundId, x: f32, y: f32, pitch: f32, volume: f32) -> i32 {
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
            true,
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
        let pan = self.calc_pan(-1, x, y);
        self.with_random(random, |audio| {
            audio.play_sound_on_bus(sound, volume, pitch, pan, false, true, false)
        })
    }

    pub fn play_sound_choice_at(
        &mut self,
        random: &mut Rand,
        sound: &mindustry::audio::SoundChoice,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    ) -> i32 {
        self.with_random(random, |audio| {
            let object = match sound {
                mindustry::audio::SoundChoice::Named(name) => audio.sound_id(name),
                mindustry::audio::SoundChoice::Random(_) => -1,
            };
            let volume = audio.calc_volume(object, x, y) * volume;
            if volume < 0.005 {
                return -1;
            }
            let pan = audio.calc_pan(object, x, y);
            let ui_bus = object != -1 && object != -2
                && audio.declared_sounds.random(object).is_none()
                && audio.sounds[&object].ui;
            audio.play_sound_choice_on_bus(sound, volume, pitch, pan, ui_bus)
        })
    }

    fn play_sound_choice_on_bus(
        &mut self,
        sound: &mindustry::audio::SoundChoice,
        volume: f32,
        pitch: f32,
        pan: f32,
        ui_bus: bool,
    ) -> i32 {
        match sound {
            mindustry::audio::SoundChoice::Named(name) => {
                let sound = self.sound_id(name);
                if sound == -1 || sound == -2 {
                    return -1;
                }
                self.play_sound_on_bus(sound, volume, pitch, pan, false, true, ui_bus)
            }
            mindustry::audio::SoundChoice::Random(children) => {
                if children.is_empty() {
                    return -1;
                }
                let index = self.random.random_int_max(children.len() as i32 - 1) as usize;
                self.play_sound_choice_on_bus(&children[index], volume, pitch, pan, ui_bus)
            }
        }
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
        let sound = if sound >= 0 {
            self.sound_from_registry(sound)
        } else {
            sound
        };
        if sound == -1 || sound == -2 {
            return -1;
        }
        let ui_bus = self.declared_sounds.random(sound).is_none() && self.sounds[&sound].ui;
        self.play_sound_on_bus(sound, volume, pitch, pan, looping, check_frame, ui_bus)
    }

    fn play_sound_on_bus(
        &mut self,
        sound: SoundId,
        volume: f32,
        pitch: f32,
        pan: f32,
        looping: bool,
        check_frame: bool,
        ui_bus: bool,
    ) -> i32 {
        if sound == -1 || sound == -2 {
            return -1;
        }
        if let Some(request) = self.declared_sounds.random(sound) {
            let mindustry::modding::declared_sounds::ContentSoundKind::Random(children) = &request.kind else {
                unreachable!("random_by_id contains RandomSound declarations")
            };
            let children = children.ids();
            if children.is_empty() {
                return -1;
            }
            let index = self.random.random_int_max(children.len() as i32 - 1) as usize;
            let child = children[index];
            return self.play_sound_on_bus(child, volume, pitch, pan, looping, check_frame, ui_bus);
        }
        let now = Instant::now();
        let asset = self.sounds.get_mut(&sound).unwrap();
        if let SoundAssetData::Lazy(path) = &asset.data {
            let path = path.clone();
            let (sender, result) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                sender.send(
                    decode_clip(&path).map_err(|error| format!("{}: {error}", path.display())),
                )
            });
            asset.data = SoundAssetData::Loading {
                result,
                first_play: (!looping).then_some(PendingPlay {
                    volume,
                    pitch,
                    pan,
                    check_frame,
                    ui_bus,
                }),
            };
            return -1;
        }
        if matches!(
            &asset.data,
            SoundAssetData::Empty | SoundAssetData::Loading { .. }
        ) || matches!(&asset.data, SoundAssetData::Decoded(clip) if clip.samples.is_empty())
        {
            return -1;
        }
        if check_frame
            && asset
                .last_played
                .is_some_and(|time| now.duration_since(time) <= Duration::from_millis(16))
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
        asset.last_played = Some(now);
        let group = asset.concurrent_group;
        let max_concurrent = asset.max_concurrent;
        let priority = asset.priority;
        let matches: Vec<_> = self
            .voices
            .iter()
            .filter(|(_, voice)| {
                voice.playback.is_playing()
                    && match group {
                        Some(group) => self.sounds[&voice.sound].concurrent_group == Some(group),
                        None => voice.sound == sound,
                    }
            })
            .map(|(&id, _)| id)
            .collect();
        if max_concurrent > 0 && matches.len() >= max_concurrent {
            let oldest = matches
                .into_iter()
                .filter(|id| {
                    let voice = &self.voices[id];
                    let source = &self.sounds[&voice.sound];
                    !voice.protected
                        && source.priority <= priority
                        && voice.playback.sink.get_pos().as_secs_f32() >= source.min_interrupt
                })
                .min_by_key(|id| self.voices[id].started);
            match oldest {
                Some(id) => self.stop_voice(id),
                None => return -1,
            }
        }
        let asset = &self.sounds[&sound];
        let sink = Sink::try_new(&self.handle).expect("audio output mixer disconnected");
        sink.set_volume(volume);
        sink.set_speed((pitch * self.global_pitch).clamp(0.0001, 10.0));
        let pan_control = Arc::new(PanControl::new(pan));
        let samples: Box<dyn Source<Item = f32> + Send> = match &asset.data {
            SoundAssetData::Decoded(clip) => Box::new(ClipSamples {
                clip: clip.clone(),
                cursor: 0,
                looping,
            }),
            SoundAssetData::Stream(path) => Box::new(StreamSoundSamples {
                path: path.clone(),
                decoder: decode_stream(path).expect("registered sound stream must decode"),
                looping,
            }),
            SoundAssetData::Empty | SoundAssetData::Lazy(_) | SoundAssetData::Loading { .. } => {
                unreachable!(
                    "sound playback resolves lazy and empty assets before mixer submission"
                )
            }
        };
        sink.append(SoundSamples::new(
            samples,
            Arc::clone(&pan_control),
            if ui_bus {
                None
            } else {
                Some(Arc::clone(&self.filter))
            },
        ));
        if !ui_bus && (!self.sound_bus_running || self.sound_bus_paused) {
            sink.pause();
        }
        let id = self.next_voice;
        self.next_voice += 1;
        self.voices.insert(
            id,
            Voice {
                sound,
                ui_bus,
                playback: Rc::new(NativeVoicePlayback { sink, active: AtomicBool::new(true) }),
                pan: pan_control,
                started: now,
                protected: false,
            },
        );
        self.sounds.get_mut(&sound).unwrap().last_voice = id;
        id
    }
}

impl SoundBackend for NativeAudio {
    fn calc_volume(&self, sound: SoundId, x: f32, y: f32) -> f32 {
        self.calc_falloff(sound, x, y) * self.sfx_volume
    }
    fn calc_pan(&self, _sound: SoundId, x: f32, _y: f32) -> f32 {
        ((x - self.camera_x) / (self.camera_width / 2.0)).clamp(-0.9, 0.9)
    }
    fn calc_falloff(&self, sound: SoundId, x: f32, y: f32) -> f32 {
        let sound = if sound >= 0 {
            self.sound_from_registry(sound)
        } else {
            sound
        };
        let offset = if sound == -1 || sound == -2 || self.declared_sounds.random(sound).is_some() {
            0.0
        } else {
            self.sounds[&sound].falloff_offset
        };
        let dx = x - self.camera_x;
        let dy = y - self.camera_y;
        let distance_squared = (dx * dx + dy * dy - offset * offset).max(0.0);
        (1.0 / (distance_squared / self.falloff)).clamp(0.0, 1.0)
    }
    fn loop_sound(&mut self, sound: SoundId, volume: f32, pitch: f32, pan: f32) -> i32 {
        self.play_sound(sound, volume, pitch, pan, true, true)
    }
    fn stop_voice(&mut self, id: i32) {
        if let Some(voice) = self.voices.remove(&id) {
            voice.playback.stop();
        }
    }
    fn voice_stop(&self, id: i32) -> Rc<dyn VoiceStop> {
        self.voices[&id].playback.clone()
    }
    fn stop_sound(&mut self, sound: SoundId) {
        let sound = if sound >= 0 {
            self.sound_from_registry(sound)
        } else {
            sound
        };
        self.voices.retain(|_, voice| {
            if voice.sound == sound {
                voice.playback.stop();
                false
            } else {
                true
            }
        });
    }
    fn set_voice(&mut self, id: i32, pan: f32, volume: f32) {
        if let Some(voice) = self.voices.get(&id) {
            if pan.is_finite() {
                voice.pan.set(pan);
            }
            if volume.is_finite() {
                voice.playback.sink.set_volume(volume);
            }
        }
    }
    fn set_pitch(&mut self, id: i32, pitch: f32) {
        if pitch.is_finite() {
            if let Some(voice) = self.voices.get(&id) {
                voice.playback.sink.set_speed(pitch.max(0.001));
            }
        }
    }
    fn protect_voice(&mut self, id: i32, protected: bool) {
        if let Some(voice) = self.voices.get_mut(&id) {
            voice.protected = protected;
        }
    }
    fn is_voice_playing(&self, id: i32) -> bool {
        self.voices
            .get(&id)
            .is_some_and(|voice| voice.playback.is_playing())
    }
}

impl MusicBackend for NativeAudio {
    fn music_play(&mut self, music: MusicId) {
        let track = self.music.get_mut(&music).unwrap();
        let Some(file) = &track.file else {
            return;
        };
        if let Some(sink) = &track.sink {
            if sink.is_paused() && !sink.empty() {
                sink.play();
                return;
            }
        }
        let sink = Sink::try_new(&self.handle).expect("audio output mixer disconnected");
        sink.set_volume(track.volume);
        // Music.play opens another voice unless the current one is paused.
        // Each voice keeps the loop flag it received; later setters target only
        // the newly selected voice, not previous playback of this same source.
        track.looping = Arc::new(AtomicBool::new(track.looping.load(Ordering::Relaxed)));
        sink.append(MusicStream::new(file.clone(), Arc::clone(&track.looping)));
        if !self.music_bus_running {
            sink.pause();
        }
        if let Some(previous) = track.sink.replace(sink) {
            track.previous_voices.push(previous);
        }
    }
    fn music_stop(&mut self, music: MusicId) {
        self.music.get_mut(&music).unwrap().stop();
    }
    fn music_is_playing(&self, music: MusicId) -> bool {
        self.music[&music]
            .sink
            .as_ref()
            .is_some_and(|sink| !sink.empty() && !sink.is_paused())
    }
    fn music_set_looping(&mut self, music: MusicId, looping: bool) {
        self.music[&music].looping.store(looping, Ordering::Relaxed);
    }
    fn music_set_volume(&mut self, music: MusicId, volume: f32) {
        let track = self.music.get_mut(&music).unwrap();
        track.volume = volume;
        if let Some(sink) = &track.sink {
            sink.set_volume(volume);
        }
    }
    fn sound_bus_play(&mut self) {
        self.sound_bus_running = true;
        if !self.sound_bus_paused {
            for voice in self.voices.values() {
                if !voice.ui_bus {
                    voice.playback.sink.play();
                }
            }
        }
    }
    fn sound_bus_stop(&mut self) {
        self.sound_bus_running = false;
        self.voices.retain(|_, voice| {
            if voice.ui_bus {
                true
            } else {
                voice.playback.stop();
                false
            }
        });
    }
    fn music_bus_play(&mut self) {
        self.music_bus_running = true;
        for track in self.music.values() {
            for sink in track.sink.iter().chain(&track.previous_voices) {
                sink.play();
            }
        }
    }
    fn sound_bus_set_paused(&mut self, paused: bool) {
        self.sound_bus_paused = paused;
        for voice in self.voices.values() {
            if !voice.ui_bus {
                if paused {
                    voice.playback.sink.pause();
                } else if self.sound_bus_running {
                    voice.playback.sink.play();
                }
            }
        }
    }
    fn setup_lowpass_filter(&mut self, frequency: f32, resonance: f32) {
        self.filter
            .frequency
            .store(frequency.to_bits(), Ordering::Relaxed);
        self.filter
            .resonance
            .store(resonance.to_bits(), Ordering::Relaxed);
        self.filter.wet.store(0, Ordering::Relaxed);
        self.filter_fade = None;
    }
    fn fade_lowpass_wet(&mut self, wet: f32, seconds: f32) {
        self.filter_fade = Some(FilterFade {
            from: self.filter.wet(),
            target: wet,
            elapsed: 0.0,
            duration: seconds,
        });
    }
    fn random_chance(&mut self, chance: f64) -> bool {
        Mathf::chance(&mut self.random, chance)
    }
    fn random_index(&mut self, length: usize) -> usize {
        self.random.next_int_bound(length as i32) as usize
    }
    fn random_range(&mut self, minimum: f32, maximum: f32) -> f32 {
        self.random.random(minimum, maximum)
    }
}

impl MusicAssets for NativeAudio {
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
        let logical = self
            .audio_path(&format!("music/{name}"))
            .expect("music path was resolved before loading");
        let music = self
            .register_music(&self.file_tree.resolve(&logical), &logical)
            .expect("could not decode requested music asset");
        self.tree_music.insert(name.to_owned(), music);
        music
    }
}

impl SoundPriorityBackend for NativeAudio {
    fn set_ui_bus(&mut self, name: &str) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().ui = true;
    }
    fn set_priority(&mut self, name: &str, priority: f32) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().priority = priority;
    }
    fn set_max_concurrent(&mut self, name: &str, max: i32) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().max_concurrent = max as usize;
    }
    fn set_concurrent_group(&mut self, name: &str, group: i32) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().concurrent_group = Some(group);
    }
    fn set_min_concurrent_interrupt_fraction_all(&mut self, min: f32, fraction: f32) {
        for sound in self.sounds.values_mut() {
            let duration = match &sound.data {
                SoundAssetData::Decoded(clip) => clip.duration,
                SoundAssetData::Stream(path) => decode_stream(path)
                    .expect("registered sound stream remains readable")
                    .total_duration()
                    .expect("registered Ogg/MP3 sound stream reports duration")
                    .as_secs_f32(),
                SoundAssetData::Empty
                | SoundAssetData::Lazy(_)
                | SoundAssetData::Loading { .. } => 0.0,
            };
            sound.min_interrupt = min.min(duration * fraction);
        }
    }
    fn set_min_concurrent_interrupt(&mut self, name: &str, value: f32) {
        let id = self.sound_id(name);
        self.sounds.get_mut(&id).unwrap().min_interrupt = value;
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
