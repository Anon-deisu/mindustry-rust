// Source: Arc/arc-core/src/arc/audio/Audio.java
// Source: Arc/arc-core/src/arc/audio/Music.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
// Source: core/src/mindustry/core/FileTree.java
//! The original empty Music objects when Audio.initialize was not called.
//! These objects remain owned by the application; only their playback handles
//! are absent. Music selection still consumes the caller's original Rand.
use mindustry::{
    arc::math::{Mathf, Rand},
    audio::{
        MusicAssets, MusicBackend, MusicId, SoundBackend, SoundId,
        playback::{SilentSoundBackend, SilentSoundPlayback, SoundListener},
        sound_loop::VoiceStop,
    },
    core::file_tree::{FileTree, os_str_utf16},
};
use std::{collections::HashMap, fs, io, path::{Path, PathBuf}, rc::Rc};

struct EmptyMusic {
    // Music() starts with no handle, voice = -1, looping = false, volume = 1.
    voice: i32,
    looping: bool,
    volume: f32,
}
impl EmptyMusic {
    fn new() -> Self { Self { voice: -1, looping: false, volume: 1.0 } }
}

/// The no-device counterpart of NativeAudio's persistent music/source maps.
/// It is not reconstructed for each frame or SoundPlayback host.
pub(crate) struct DisabledMusic {
    file_tree: Rc<FileTree>,
    has_ordered_mods: bool,
    music: Vec<EmptyMusic>,
    generated: HashMap<Vec<u16>, MusicId>,
    names: HashMap<Vec<u16>, MusicId>,
    pending: Vec<(MusicId, Vec<u16>)>,
    tree_music: HashMap<Vec<u16>, MusicId>,
}

impl DisabledMusic {
    pub(crate) fn new(
        assets: &Path,
        file_tree: Rc<FileTree>,
        has_ordered_mods: bool,
    ) -> io::Result<Self> {
        let mut result = Self {
            file_tree,
            has_ordered_mods,
            music: Vec::new(),
            generated: HashMap::new(),
            names: HashMap::new(),
            pending: Vec::new(),
            tree_music: HashMap::new(),
        };
        // AssetsProcess creates every generated Music field even with disabled
        // audio. Its load callback binds the empty Music returned by Audio.
        for path in music_files(&assets.join("music"))? {
            let logical = os_str_utf16(path.strip_prefix(assets).unwrap().as_os_str())
                .into_iter().map(|unit| if unit == b'\\' as u16 { b'/' as u16 } else { unit })
                .collect();
            let music = result.allocate();
            result.names.insert(logical, music);
            result.generated.insert(os_str_utf16(path.file_stem().unwrap()), music);
        }
        Ok(result)
    }

    fn allocate(&mut self) -> MusicId {
        let id = self.music.len() as MusicId;
        self.music.push(EmptyMusic::new());
        id
    }

    pub(crate) fn music_id(&self, name: &str) -> MusicId {
        self.loaded_music(name).unwrap()
    }

    fn request_file(&mut self, name: &[u16]) -> MusicId {
        if let Some(&music) = self.tree_music.get(name) { return music; }
        let requested = "music/".encode_utf16().chain(name.iter().copied()).collect::<Vec<_>>();
        let music = self.allocate();
        if let Some(path) = self.audio_path_utf16(&requested) {
            self.pending.push((music, path));
        }
        self.tree_music.insert(name.to_vec(), music);
        music
    }

    pub(crate) fn finish_content_music(&mut self) {
        for (id, path) in self.pending.drain(..) {
            self.names.entry(path).or_insert(id);
        }
    }

    pub(crate) fn play_landing(&mut self, id: MusicId, volume: f32, restart: bool) {
        let music = &mut self.music[id as usize];
        if restart { music.voice = 0; }
        // Arc Music.play returns for an empty handle. setVolume still stores the value.
        music.volume = volume;
    }

    /// Event/timer music paths have no positional listener or sound-loop work.
    pub(crate) fn with_music<R>(
        &mut self,
        random: &mut Rand,
        run: impl FnOnce(&mut DisabledMusicOnly<'_, '_>) -> R,
    ) -> R {
        run(&mut DisabledMusicScope { music: self, source: random })
    }

    pub(crate) fn with_random<R>(
        &mut self,
        random: &mut Rand,
        sounds: &SilentSoundPlayback,
        listener: SoundListener,
        run: impl FnOnce(&mut DisabledMusicBackend<'_, '_, '_>) -> R,
    ) -> R {
        sounds.with_backend(random, listener, |sound| {
            run(&mut DisabledMusicScope { music: self, source: sound })
        })
    }
}

impl mindustry::modding::declared_sounds::ContentMusic for DisabledMusic {
    fn generated(&self, name: &str) -> Option<MusicId> {
        self.generated.get(&name.encode_utf16().collect::<Vec<_>>()).copied()
    }
    fn loaded(&self, name: &str) -> Option<MusicId> {
        self.names.get(&name.encode_utf16().collect::<Vec<_>>()).copied()
    }
    fn request(&mut self, name: &str) -> MusicId {
        self.request_file(&name.encode_utf16().collect::<Vec<_>>())
    }
    fn empty(&mut self) -> MusicId { self.allocate() }
}

impl MusicAssets for DisabledMusic {
    fn loaded_music_utf16(&self, name: &[u16]) -> Option<MusicId> { self.names.get(name).or_else(|| self.generated.get(name)).copied() }
    fn has_ordered_mods(&self) -> bool { self.has_ordered_mods }
    fn audio_path_utf16(&self, name: &[u16]) -> Option<Vec<u16>> {
        self.file_tree.audio_path_utf16(name)
    }
    fn load_music_utf16(&mut self, name: &[u16]) -> MusicId {
        let music = self.request_file(name);
        self.finish_content_music();
        music
    }
}

/// Both scopes borrow the same application-owned Music catalog. Only the
/// sound-bearing scope below implements SoundBackend.
pub(crate) struct DisabledMusicScope<'music, R> {
    music: &'music mut DisabledMusic,
    source: R,
}
pub(crate) type DisabledMusicOnly<'music, 'random> =
    DisabledMusicScope<'music, &'random mut Rand>;
pub(crate) type DisabledMusicBackend<'music, 'sound, 'random> =
    DisabledMusicScope<'music, &'sound mut SilentSoundBackend<'random>>;

pub(crate) trait DisabledRandom {
    fn random(&mut self) -> &mut Rand;
}
impl DisabledRandom for &mut Rand {
    fn random(&mut self) -> &mut Rand { self }
}
impl DisabledRandom for &mut SilentSoundBackend<'_> {
    fn random(&mut self) -> &mut Rand { (*self).random() }
}

impl<R> DisabledMusicScope<'_, R> {
    pub(crate) fn music_id(&self, name: &str) -> MusicId { self.music.music_id(name) }
}

impl<R> MusicAssets for DisabledMusicScope<'_, R> {
    fn loaded_music_utf16(&self, name: &[u16]) -> Option<MusicId> { self.music.loaded_music_utf16(name) }
    fn has_ordered_mods(&self) -> bool { self.music.has_ordered_mods() }
    fn audio_path_utf16(&self, name: &[u16]) -> Option<Vec<u16>> { self.music.audio_path_utf16(name) }
    fn load_music_utf16(&mut self, name: &[u16]) -> MusicId { self.music.load_music_utf16(name) }
}

impl<R: DisabledRandom> MusicBackend for DisabledMusicScope<'_, R> {
    // Music.play checks its zero handle before submitting a device voice.
    fn music_play(&mut self, _music: MusicId) {}
    fn music_stop(&mut self, music: MusicId) { self.music.music[music as usize].voice = 0; }
    fn music_is_playing(&self, _music: MusicId) -> bool { false }
    fn music_set_looping(&mut self, music: MusicId, looping: bool) {
        self.music.music[music as usize].looping = looping;
    }
    fn music_set_volume(&mut self, music: MusicId, volume: f32) {
        self.music.music[music as usize].volume = volume;
    }
    // AudioBus/AudioSource methods return for their original zero handles.
    fn sound_bus_play(&mut self) {}
    fn sound_bus_stop(&mut self) {}
    fn music_bus_play(&mut self) {}
    fn sound_bus_set_paused(&mut self, _paused: bool) {}
    fn setup_lowpass_filter(&mut self, _frequency: f32, _resonance: f32) {}
    fn fade_lowpass_wet(&mut self, _wet: f32, _seconds: f32) {}
    fn random_chance(&mut self, chance: f64) -> bool { Mathf::chance(self.source.random(), chance) }
    fn random_index(&mut self, length: usize) -> usize {
        self.source.random().next_int_bound(length as i32) as usize
    }
    fn random_range(&mut self, minimum: f32, maximum: f32) -> f32 {
        self.source.random().random(minimum, maximum)
    }
}

// Reuse the existing no-device Sound implementation, including RandomSound
// selection before Audio.play observes its uninitialized device.
impl SoundBackend for DisabledMusicScope<'_, &mut SilentSoundBackend<'_>> {
    fn calc_volume(&self, sound: SoundId, x: f32, y: f32) -> f32 { self.source.calc_volume(sound, x, y) }
    fn calc_pan(&self, sound: SoundId, x: f32, y: f32) -> f32 { self.source.calc_pan(sound, x, y) }
    fn calc_falloff(&self, sound: SoundId, x: f32, y: f32) -> f32 { self.source.calc_falloff(sound, x, y) }
    fn loop_sound(&mut self, sound: SoundId, volume: f32, pitch: f32, pan: f32) -> i32 {
        self.source.loop_sound(sound, volume, pitch, pan)
    }
    fn stop_voice(&mut self, id: i32) { self.source.stop_voice(id); }
    fn voice_stop(&self, id: i32) -> Rc<dyn VoiceStop> { self.source.voice_stop(id) }
    fn stop_sound(&mut self, sound: SoundId) { self.source.stop_sound(sound); }
    fn set_voice(&mut self, id: i32, pan: f32, volume: f32) { self.source.set_voice(id, pan, volume); }
    fn set_pitch(&mut self, id: i32, pitch: f32) { self.source.set_pitch(id, pitch); }
    fn protect_voice(&mut self, id: i32, protected: bool) { self.source.protect_voice(id, protected); }
    fn is_voice_playing(&self, id: i32) -> bool { self.source.is_voice_playing(id) }
}

fn music_files(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            files.extend(music_files(&entry.path())?);
        } else if matches!(entry.path().extension().and_then(|extension| extension.to_str()),
            Some("ogg" | "mp3" | "wav" | "flac")) {
            files.push(entry.path());
        }
    }
    files.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
    Ok(files)
}
