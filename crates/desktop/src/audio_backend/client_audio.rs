// Source: Arc/arc-core/src/arc/audio/{Audio,Sound,Music,AudioSource}.java
// Source: core/src/mindustry/core/FileTree.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
use super::*;
use mindustry::audio::{AudioDevice, AudioSettings, AudioSource, SoundParameter};

impl AudioDevice for NativeMixer {
    fn initialized(&self) -> bool {
        self.output.is_some()
    }

    fn audio_settings(&self) -> AudioSettings {
        AudioSettings {
            sfx_volume: self.sfx_volume,
            global_pitch: self.global_pitch,
            falloff: self.falloff,
            default_sound_max_concurrent: self.default_sound_max_concurrent,
        }
    }

    fn set_audio_settings(&mut self, settings: AudioSettings) {
        self.sfx_volume = settings.sfx_volume;
        self.global_pitch = settings.global_pitch;
        self.falloff = settings.falloff;
        self.default_sound_max_concurrent = settings.default_sound_max_concurrent;
    }

    fn camera_position(&self) -> (f32, f32) {
        (self.camera_x, self.camera_y)
    }

    fn route_ui_sounds(&mut self) {
        for sound in self.sounds.values_mut() {
            if Path::new(&sound.entry_name)
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name == "ui")
            {
                sound.ui = true;
            }
        }
    }

    fn generated_sound(&self, name: &str) -> Option<SoundId> {
        let sound = *self.sound_names.get(name)?;
        (sound >= -2 && !name.contains('/')).then_some(sound)
    }

    fn load_sound(&mut self, name: &str) -> SoundId {
        let logical = self.file_tree.load_sound(name);
        self.request_sound(name, logical.as_deref())
    }

    fn get_sound(&self, id: i32) -> SoundId {
        self.sound_from_registry(id)
    }

    fn get_sound_id(&self, sound: SoundId) -> i32 {
        self.registered_sound_id(sound)
    }

    fn register_sound_id(&mut self, sound: SoundId, id: i32) {
        self.registered_sound_ids.insert(id, sound);
        self.sound_to_id.insert(sound, id);
    }

    fn unregister_sound(&mut self, sound: SoundId) {
        // The generated unregisterSound method leaves sound ID 0 untouched.
        if let Some(&id) = self.sound_to_id.get(&sound) && id != 0 {
            self.sound_to_id.remove(&sound);
            self.registered_sound_ids.remove(&id);
        }
    }

    fn ui_bus(&self, sound: SoundId) -> bool {
        self.sounds[&sound].ui
    }

    fn sound_parameter(&mut self, sound: SoundId, value: SoundParameter) {
        let asset = self.sounds.get_mut(&sound).unwrap();
        match value {
            SoundParameter::UiBus(ui) => asset.ui = ui,
            SoundParameter::FalloffOffset(offset) => {
                asset.falloff_offset = offset;
                self.ambient_environment.offsets.write().unwrap().insert(sound, offset);
            }
            SoundParameter::MinInterval(millis) => asset.min_interval_millis = millis,
            SoundParameter::Priority(priority) => asset.priority = priority,
            SoundParameter::MaxConcurrent(max) => asset.max_concurrent = max.max(0) as usize,
            SoundParameter::ConcurrentGroup(group) => asset.concurrent_group = (group != 0).then_some(group),
            SoundParameter::MinInterrupt { seconds, fraction } => {
                asset.min_interrupt = seconds;
                asset.min_interrupt_fraction = fraction;
                if fraction != 0.0 && let SoundAssetData::Stream(path) = &asset.data {
                    asset.inspected_duration = Some(inspect_audio_duration(path).unwrap());
                }
            }
            SoundParameter::SingleInstance(single) => asset.single_instance = single,
        }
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
        NativeMixer::play_sound_on_bus(self, sound, volume, pitch, pan, looping, check_frame, ui_bus)
    }

    fn source_file(&self, source: AudioSource) -> Option<&Path> {
        match source {
            AudioSource::Sound(id) => self.sounds[&id].file.as_deref(),
            AudioSource::Music(id) => self.music[&id].file.as_deref(),
        }
    }

    fn source_valid(&self, source: AudioSource) -> bool {
        match source {
            AudioSource::Sound(id) => matches!(
                self.sounds[&id].data,
                SoundAssetData::Decoded(_) | SoundAssetData::Stream(_)
            ),
            AudioSource::Music(id) => self.music[&id].valid,
        }
    }

    fn source_is_lazy(&self, source: AudioSource) -> bool {
        match source {
            AudioSource::Sound(id) => matches!(
                self.sounds[&id].data,
                SoundAssetData::Lazy(_) | SoundAssetData::Loading { .. }
            ),
            AudioSource::Music(_) => false,
        }
    }

    fn source_length(&mut self, source: AudioSource) -> std::io::Result<f32> {
        if !self.initialized() || !self.source_valid(source) {
            return Ok(0.0);
        }
        self.prepare_editor_audio(source)?;
        Ok(self.editor_audio_view(source).length)
    }

    fn count_playing(&self, source: AudioSource) -> usize {
        match source {
            AudioSource::Sound(id) => self.voices.values()
                .filter(|voice| voice.sound == id && !voice.sink.empty())
                .count(),
            AudioSource::Music(id) => {
                let track = &self.music[&id];
                track.sink.iter().chain(&track.previous_voices)
                    .filter(|sink| !sink.empty())
                    .count()
            }
        }
    }

    fn dispose_source(&mut self, source: AudioSource) {
        if !self.source_valid(source) {
            return;
        }
        self.stop_editor_audio_source(source);
        match source {
            AudioSource::Sound(id) => self.sounds.get_mut(&id).unwrap().data = SoundAssetData::Empty,
            AudioSource::Music(id) => self.music.get_mut(&id).unwrap().valid = false,
        }
    }

    fn music_volume(&self, music: MusicId) -> f32 {
        self.music[&music].volume
    }

    fn music_set(&mut self, music: MusicId, pan: f32, volume: f32) {
        self.music_set_volume(music, volume);
        let track = self.music.get_mut(&music).unwrap();
        track.pan = pan;
        track.active_pan.set(pan);
    }

    fn music_looping(&self, music: MusicId) -> bool {
        self.music[&music].looping.load(Ordering::Relaxed)
    }

    fn music_pause(&mut self, music: MusicId, paused: bool) {
        if let Some(sink) = &self.music[&music].sink {
            if paused {
                sink.pause();
            } else {
                sink.play();
            }
        }
    }

    fn music_position(&self, music: MusicId) -> f32 {
        NativeMixer::music_position(self, music)
    }

    fn music_seek(&mut self, music: MusicId, seconds: f32) -> std::io::Result<()> {
        self.seek_editor_audio_source(AudioSource::Music(music), seconds)
    }

    fn voice_set_paused(&mut self, id: i32, paused: bool) {
        if let Some(voice) = self.voices.get_mut(&id) {
            voice.paused = paused;
            if paused {
                voice.sink.pause();
            } else if voice.ui_bus || (self.sound_bus_running && !self.sound_bus_paused) {
                voice.sink.play();
            }
        }
    }

    fn voice_set_volume(&mut self, id: i32, volume: f32) {
        if volume.is_finite() && let Some(voice) = self.voices.get(&id) {
            voice.sink.set_volume(volume);
        }
    }

    fn voice_set_looping(&mut self, id: i32, looping: bool) {
        if let Some(voice) = self.voices.get(&id) {
            voice.looping.store(looping, Ordering::Relaxed);
        }
    }

    fn count_total_playing(&self) -> usize {
        self.active_voice_count()
            + self.music.keys().map(|&id| self.count_playing(AudioSource::Music(id))).sum::<usize>()
    }
}
