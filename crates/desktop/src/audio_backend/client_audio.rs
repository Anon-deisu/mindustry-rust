// Source: Arc/arc-core/src/arc/audio/{Audio,AudioBus,Sound,Music,AudioSource}.java
// Source: core/src/mindustry/core/FileTree.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
use super::*;
use mindustry::audio::{AudioDevice, AudioLoad, AudioSettings, AudioSource, SoundParameter, SourceParameter};
use std::io;

impl AudioDevice for NativeMixer {
    fn initialized(&self) -> bool {
        self.output.is_some()
    }

    fn dispose_audio(&mut self) {
        for (_, voice) in std::mem::take(&mut self.voices) {
            voice.sink.stop();
        }
        for bus in &mut self.buses {
            bus.instances.clear();
        }
        self.output = None;
    }

    fn audio_settings(&self) -> AudioSettings {
        AudioSettings {
            routes: self.routes,
            sfx_volume: self.sfx_volume,
            global_pitch: self.global_pitch,
            falloff: self.falloff,
            default_sound_max_concurrent: self.default_sound_max_concurrent,
        }
    }

    fn set_audio_settings(&mut self, settings: AudioSettings) {
        self.routes = settings.routes;
        self.sfx_volume = settings.sfx_volume;
        self.global_pitch = settings.global_pitch;
        self.falloff = settings.falloff;
        self.default_sound_max_concurrent = settings.default_sound_max_concurrent;
    }

    fn camera_position(&self) -> (f32, f32) {
        (self.camera_x, self.camera_y)
    }

    fn file_tree(&self) -> &FileTree {
        &self.file_tree
    }

    fn create_sound(&mut self, file: Option<&Path>, mode: AudioLoad) -> io::Result<SoundId> {
        let mut sound = SoundAsset::empty(self.routes.sound);
        if let Some(path) = file
            && (mode != AudioLoad::Factory || self.initialized())
        {
            if mode == AudioLoad::Stream {
                sound.file = Some(path.to_owned());
                sound.data = stream_data(path);
            } else if let Err(error) = sound.load_file(
                path, mode == AudioLoad::Lazy, self.default_sound_max_concurrent,
            ) {
                if mode != AudioLoad::Factory {
                    return Err(error);
                }
                crate::native_log::error!("Error loading sound: {}: {error}", path.display());
                sound.file = None;
            }
        }
        let id = self.file_tree.allocate_sound_object();
        self.sounds.insert(id, sound);
        Ok(id)
    }

    fn create_music(&mut self, file: Option<&Path>, mode: AudioLoad) -> io::Result<MusicId> {
        let path = file.filter(|_| mode != AudioLoad::Factory || self.initialized());
        let mut track = MusicAsset::new(path.map(Path::to_owned));
        if let Some(path) = path && track.stream.is_none() {
            match mode {
                AudioLoad::Constructor => return Err(io::Error::other(format!(
                    "Error loading music: {}", path.display()
                ))),
                AudioLoad::Factory => track.file = None,
                AudioLoad::Stream => {}
                AudioLoad::Lazy => unreachable!(),
            }
        }
        Ok(self.insert_music(track))
    }

    fn load_audio_file(&mut self, source: AudioSource, path: &Path, lazy: bool) -> io::Result<()> {
        match source {
            AudioSource::Sound(id) => {
                // RandomSound only overrides load(Fi), not loadLazy or load(byte[], boolean).
                if lazy || !self.file_tree.is_random_sound(id) {
                    self.sounds.get_mut(&id).unwrap()
                        .load_file(path, lazy, self.default_sound_max_concurrent)?;
                }
            }
            AudioSource::Music(id) => {
                let track = self.music.get_mut(&id).unwrap();
                track.file = Some(path.to_owned());
                let media = Media::File(path.to_owned());
                media.decode()?;
                track.stream = Some(media);
                track.policy = SourcePolicy::default();
                track.inspected_duration = None;
            }
        }
        Ok(())
    }

    fn load_audio_bytes(&mut self, source: AudioSource, bytes: Vec<u8>, stream: bool) -> io::Result<()> {
        let media = Media::Bytes(bytes.into());
        match source {
            AudioSource::Sound(id) => {
                let sound = self.sounds.get_mut(&id).unwrap();
                if stream {
                    media.decode()?;
                    sound.inspected_duration = None;
                    sound.pending_interrupt_fraction = None;
                    sound.data = SoundAssetData::Stream(media);
                    sound.policy = SourcePolicy::default();
                    if self.default_sound_max_concurrent > 0 {
                        sound.policy.max_concurrent = self.default_sound_max_concurrent;
                    }
                } else {
                    sound.load_clip(decode_clip(&media)?, self.default_sound_max_concurrent, false);
                }
            }
            AudioSource::Music(id) => {
                media.decode()?;
                let track = self.music.get_mut(&id).unwrap();
                track.stream = Some(media);
                track.policy = SourcePolicy::default();
                track.inspected_duration = None;
            }
        }
        Ok(())
    }

    fn set_source_file(&mut self, source: AudioSource, file: Option<&Path>) {
        let file = file.map(Path::to_owned);
        match source {
            AudioSource::Sound(id) => self.sounds.get_mut(&id).unwrap().file = file,
            AudioSource::Music(id) => self.music.get_mut(&id).unwrap().file = file,
        }
    }

    fn check_lazy_load(&mut self, sound: SoundId, complete: Box<dyn FnOnce(bool)>) -> bool {
        let asset = self.sounds.get_mut(&sound).unwrap();
        if self.file_tree.is_random_sound(sound) && !asset.valid() && asset.lazy && asset.file.is_some() {
            // checkLazyLoad invokes RandomSound.load(Fi), which has an empty body.
            asset.lazy = false;
            complete(true);
            return true;
        }
        asset.start_loading(None, Some(complete))
    }

    fn create_random_sound(&mut self, children: Vec<SoundId>) -> SoundId {
        let id = self.file_tree.random_sound_objects(children);
        self.sounds.insert(id, SoundAsset::empty(self.routes.sound));
        id
    }

    fn set_sound_children(&mut self, sound: SoundId, children: Vec<SoundId>) {
        self.file_tree.set_random_sound_children(sound, children);
    }

    /// GlobalVars.update resolves patch files against this map's DataManager,
    /// otherwise it uses the actual Music.file without its extension.
    fn logic_music_name(
        &self,
        owner: &mindustry::modding::data_manager::DataManagerHandle,
        music: MusicId,
    ) -> Option<String> {
        let file = self.music[&music].file.as_deref()?;
        let owner = crate::asset_runtime::NativeAssetState::owner_key(owner);
        Some(match self.patch_audio_name(owner, file) {
            Some(name) => name.to_owned(),
            None => file.file_stem().unwrap().to_string_lossy().into_owned(),
        })
    }

    fn reset_ambient(&mut self) {
        NativeMixer::reset_ambient(self);
    }

    fn route_ui_sounds(&mut self) {
        for sound in self.sounds.values_mut() {
            if Path::new(&sound.entry_name)
                .parent()
                .and_then(Path::file_name)
                .is_some_and(|name| name == "ui")
            {
                sound.bus = Some(self.routes.ui);
            }
        }
    }

    fn generated_sound(&self, name: &str) -> Option<SoundId> {
        let sound = *self.sound_names.get(name)?;
        (sound >= -2 && !name.contains('/')).then_some(sound)
    }

    fn content_sound(&mut self, name: &str) -> Option<SoundId> {
        if let Some(&id) = self.sound_names.get(name) {
            return Some(id);
        }
        if let Some(id) = self.file_tree.random_sound_id(name) {
            self.file_tree.bind_random_sounds(&self.sound_names);
            self.sounds.entry(id).or_insert_with(|| SoundAsset::empty(self.routes.sound));
            return Some(id);
        }
        let logical = self.file_tree.load_sound(name)?;
        Some(self.request_sound(name, Some(&logical)))
    }

    fn content_sound_name(&mut self, sound: SoundId) -> String {
        match sound {
            -1 => "none".into(),
            -2 => "unset".into(),
            id if id >= 0 => Path::new(&self.sounds[&id].entry_name)
                .file_stem().unwrap().to_string_lossy().into_owned(),
            id if self.file_tree.is_random_sound(id) => format!("/random-sound/{id}"),
            id => {
                // A script can retain the old Sound when a later data patch
                // registers another object under exactly the same asset key.
                let key = format!("/sound-object/{id}");
                self.sound_names.insert(key.clone(), id);
                key
            }
        }
    }

    fn content_choices(&mut self, owner: &str, names: &[String]) -> SoundId {
        let children: Vec<_> = names.iter().map(|name| self.sound_id(name)).collect();
        if let Some(&id) = self.content_groups.get(owner)
            && self.file_tree.random_sound_children(id).as_ref() == Some(&children)
        {
            return id;
        }
        let id = self.create_random_sound(children);
        self.content_groups.insert(owner.to_owned(), id);
        id
    }

    fn sound_children(&self, sound: SoundId) -> Option<Vec<SoundId>> {
        self.file_tree.random_sound_children(sound)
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

    fn create_bus(&mut self) -> AudioBus {
        let bus = AudioBus(self.buses.len());
        self.buses.push(BusState::new(self.initialized()));
        self.play_bus(bus);
        bus
    }

    fn bus_id(&self, bus: AudioBus) -> i32 {
        self.buses[bus.0].id
    }

    fn set_bus_id(&mut self, bus: AudioBus, id: i32) {
        self.buses[bus.0].id = id;
    }

    fn bus_voice_count(&self, bus: AudioBus) -> usize {
        self.buses[bus.0].instances.len()
    }

    fn stop_bus_source(&mut self, bus: AudioBus) {
        self.stop_bus(bus);
    }

    fn play_bus_source(&mut self, bus: AudioBus, volume: f32, pitch: f32, pan: f32) -> i32 {
        self.start_bus_voice(bus, volume, pitch, pan)
    }

    fn bus_valid(&self, bus: AudioBus) -> bool {
        self.buses[bus.0].valid
    }

    fn bus_play(&mut self, bus: AudioBus) {
        self.play_bus(bus);
    }

    fn bus_stop(&mut self, bus: AudioBus) {
        self.stop_voice(self.buses[bus.0].id);
        self.buses[bus.0].id = 0;
    }

    fn bus_dispose(&mut self, bus: AudioBus) {
        self.stop_bus(bus);
        self.buses[bus.0].valid = false;
    }

    fn sound_bus(&self, sound: SoundId) -> Option<AudioBus> {
        self.sounds[&sound].bus
    }

    fn sound_parameter(&mut self, sound: SoundId, value: SoundParameter) {
        let asset = self.sounds.get_mut(&sound).unwrap();
        match value {
            SoundParameter::Bus(bus) => asset.bus = bus,
            SoundParameter::FalloffOffset(offset) => {
                asset.falloff_offset = offset;
                self.ambient_environment.offsets.write().unwrap().insert(sound, offset);
            }
            SoundParameter::MinInterval(millis) => asset.min_interval_millis = millis,
        }
    }

    fn source_parameter(&mut self, source: PlaybackSource, value: SourceParameter) {
        match value {
            SourceParameter::Priority(priority) => self.policy_mut(source).priority = priority,
            SourceParameter::MaxConcurrent(max) => self.policy_mut(source).max_concurrent = max,
            SourceParameter::ConcurrentGroup(group) => self.policy_mut(source).group = group,
            SourceParameter::SingleInstance(single) => {
                let valid = match source {
                    PlaybackSource::Audio(audio) => self.source_valid(audio),
                    PlaybackSource::Bus(bus) => self.bus_valid(bus),
                };
                if self.initialized() && valid {
                    self.policy_mut(source).single_instance = single;
                }
            }
            SourceParameter::MinInterrupt { seconds, fraction } => {
                if let PlaybackSource::Audio(AudioSource::Sound(id)) = source {
                    self.sounds.get_mut(&id).unwrap().min_interrupt(seconds, fraction).unwrap();
                } else {
                    let minimum = fraction.map_or(seconds, |fraction| {
                        let length = match source {
                            PlaybackSource::Audio(audio) => self.source_length(audio).unwrap(),
                            PlaybackSource::Bus(_) => 0.0,
                        };
                        seconds.min(length * fraction)
                    });
                    self.policy_mut(source).min_interrupt = minimum;
                }
            }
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
        bus: Option<AudioBus>,
    ) -> i32 {
        NativeMixer::play_sound_on_bus(self, sound, volume, pitch, pan, looping, check_frame, bus)
    }

    fn play_source(
        &mut self,
        source: AudioSource,
        volume: f32,
        pitch: f32,
        pan: f32,
        looping: bool,
    ) -> i32 {
        self.start_voice(source, None, volume, pitch, pan, looping)
    }

    fn source_file(&self, source: AudioSource) -> Option<(&Path, &Path)> {
        let file = match source {
            AudioSource::Sound(id) => self.sounds[&id].file.as_deref(),
            AudioSource::Music(id) => self.music[&id].file.as_deref(),
        }?;
        let path = self.file_tree.asset_root.as_deref()
            .and_then(|root| file.strip_prefix(root).ok())
            .unwrap_or(file);
        Some((path, file))
    }

    fn source_valid(&self, source: AudioSource) -> bool {
        match source {
            AudioSource::Sound(id) => self.sounds[&id].valid(),
            AudioSource::Music(id) => self.music[&id].stream.is_some(),
        }
    }

    fn source_is_lazy(&self, source: AudioSource) -> bool {
        match source {
            AudioSource::Sound(id) => self.sounds[&id].is_lazy(),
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
        self.voices.values()
            .filter(|voice| voice.source == source && !voice.sink.empty())
            .count()
    }

    fn dispose_source(&mut self, source: AudioSource) {
        if !self.source_valid(source) {
            return;
        }
        self.stop_editor_audio_source(source);
        match source {
            AudioSource::Sound(id) => self.sounds.get_mut(&id).unwrap().data = SoundAssetData::Empty,
            AudioSource::Music(id) => self.music.get_mut(&id).unwrap().stream = None,
        }
    }

    fn music_volume(&self, music: MusicId) -> f32 {
        self.music[&music].volume
    }

    fn music_set(&mut self, music: MusicId, pan: f32, volume: f32) {
        let track = self.music.get_mut(&music).unwrap();
        track.pan = pan;
        track.volume = volume;
        let voice = track.voice;
        self.mix_voice(voice, Some(pan), Some(volume), None);
    }

    fn music_looping(&self, music: MusicId) -> bool {
        self.music[&music].looping
    }

    fn music_pause(&mut self, music: MusicId, paused: bool) {
        self.pause_voice(self.music[&music].voice, paused);
    }

    fn music_position(&self, music: MusicId) -> f32 {
        NativeMixer::music_position(self, music)
    }

    fn music_seek(&mut self, music: MusicId, seconds: f32) -> std::io::Result<()> {
        self.seek_editor_audio_source(AudioSource::Music(music), seconds)
    }

    fn voice_set_paused(&mut self, id: i32, paused: bool) {
        self.pause_voice(id, paused);
    }

    fn voice_set_volume(&mut self, id: i32, volume: f32) {
        if volume.is_finite() {
            self.mix_voice(id, None, Some(volume), None);
        }
    }

    fn voice_set_looping(&mut self, id: i32, looping: bool) {
        if let Some(voice) = self.voices.get(&id) {
            voice.looping.store(looping, Ordering::Relaxed);
        }
    }

    fn count_total_playing(&self) -> usize {
        // Bus instances carry the native INAUDIBLE_TICK flag, including while paused.
        self.active_voice_count() + self.buses.iter().map(|bus| bus.instances.len()).sum::<usize>()
    }
}
