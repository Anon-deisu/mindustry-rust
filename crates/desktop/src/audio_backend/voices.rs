// Source: Arc/arc-core/src/arc/audio/{Audio,AudioBus,AudioSource,Sound,Music}.java
use super::*;

/// An AudioBus is itself a playable source. Its handle survives a stop, but
/// replaying it must not make any old voice ID valid again.
pub(super) struct BusState {
    pub(super) id: i32,
    pub(super) valid: bool,
    pub(super) filter: Arc<FilterControl>,
    pub(super) policy: SourcePolicy,
    pub(super) instances: Vec<VoiceInfo>,
    current: i32,
    attached: bool,
    pitch: f32,
    volume: f32,
    pan: f32,
}

impl BusState {
    pub(super) fn new(valid: bool) -> Self {
        Self {
            id: 0,
            valid,
            filter: Arc::new(FilterControl::new()),
            policy: SourcePolicy::default(),
            instances: Vec::new(),
            current: 0,
            attached: false,
            pitch: 1.0,
            volume: 1.0,
            pan: 0.0,
        }
    }

    pub(super) fn current(&self) -> Option<&VoiceInfo> {
        self.instances.last().filter(|v| v.id == self.current)
    }
}

/// Music.play and Audio.play can both create multiple voices of the same
/// track. Only Music.play changes the source's current voice. Stopping by
/// source stops every voice, whereas stopping by ID removes only one.
pub(super) struct Voice {
    pub(super) source: MapAudioSource,
    bus: Option<AudioBus>,
    pub(super) sink: Sink,
    pub(super) looping: Arc<AtomicBool>,
    pan_control: Arc<PanControl>,
    pan: f32,
    volume: f32,
    pitch: f32,
    pub(super) info: VoiceInfo,
}

impl Voice {
    fn apply_mix(&self, buses: &[BusState]) {
        let bus = self.bus.map(|b| &buses[b.0]);
        self.pan_control.set(self.pan, bus.map_or(0.0, |b| b.pan));
        self.sink.set_volume(self.volume * bus.map_or(1.0, |b| b.volume));
        self.sink.set_speed(self.pitch * bus.map_or(1.0, |b| b.pitch));
        if self.info.paused() || bus.is_some_and(|b| b.current().is_none_or(VoiceInfo::paused)) {
            self.sink.pause();
        } else {
            self.sink.play();
        }
    }
}

impl NativeMixer {
    pub(super) fn play_bus(&mut self, bus: AudioBus) {
        let state = &self.buses[bus.0];
        if self.output.is_none() || !state.valid || self.voice_valid(state.id) {
            return;
        }
        let voice = self.start_bus_voice(bus, 1.0, 1.0, 0.0);
        self.buses[bus.0].id = voice;
    }

    // Audio.play(AudioSource, ...) returns a voice without assigning the Java
    // AudioBus.id field. Only AudioBus.init / AudioBus.play assign that field.
    pub(super) fn start_bus_voice(
        &mut self, bus: AudioBus, volume: f32, pitch: f32, pan: f32,
    ) -> i32 {
        let state = &self.buses[bus.0];
        if self.output.is_none() || !state.valid {
            return -1;
        }
        // Bus.createInstance retires its previous instances once a child
        // has established a bus handle. Before that they are still counted.
        if state.attached {
            self.stop_bus(bus);
        }
        let Some(info) = self.allocate_voice(PlaybackSource::Bus(bus)) else {
            return 0;
        };
        let state = &mut self.buses[bus.0];
        state.current = info.id;
        state.instances.push(info);
        // A replay creates a fresh native filter instance. Its default
        // wet value is one until setupFilters explicitly sets it to zero.
        if state.filter.installed() {
            self.output.as_ref().unwrap().wet(&state.filter, 1.0, 0.0);
        }
        state.volume = if volume < 0.0 { 1.0 } else { volume };
        state.pitch = if pitch <= 0.0 { 1.0 } else { pitch };
        state.pan = pan;
        state.current
    }

    pub(super) fn stop_bus(&mut self, bus: AudioBus) {
        let state = &mut self.buses[bus.0];
        state.instances.clear();
        state.attached = false;
        self.stop_bus_children(bus);
    }

    pub(super) fn stop_bus_voice(&mut self, bus: AudioBus, id: i32) {
        let state = &mut self.buses[bus.0];
        state.instances.retain(|v| v.id != id);
        if state.attached {
            self.stop_bus_children(bus);
        }
    }

    fn stop_bus_children(&mut self, bus: AudioBus) {
        self.voices.retain(|_, voice| {
            if voice.bus == Some(bus) {
                voice.sink.stop();
                false
            } else {
                true
            }
        });
    }

    pub(super) fn bus_for_id(&self, id: i32) -> Option<AudioBus> {
        self.buses.iter().position(|state| state.instances.iter().any(|v| v.id == id)).map(AudioBus)
    }

    pub(super) fn voice_valid(&self, id: i32) -> bool {
        self.bus_for_id(id).is_some()
            || self.voices.get(&id).is_some_and(|voice| !voice.sink.empty())
    }

    pub(super) fn protect(&mut self, id: i32, protected: bool) {
        if let Some(voice) = self.voices.get_mut(&id) {
            voice.info.protected = protected;
        } else if let Some(voice) = self.buses.iter_mut().flat_map(|b| &mut b.instances).find(|v| v.id == id) {
            voice.protected = protected;
        }
    }

    fn apply_bus(&self, bus: AudioBus) {
        for voice in self.voices.values().filter(|v| v.bus == Some(bus)) {
            voice.apply_mix(&self.buses);
        }
    }

    pub(super) fn pause_voice(&mut self, id: i32, paused: bool) {
        if let Some(bus) = self.bus_for_id(id) {
            let state = &mut self.buses[bus.0];
            let voice = state.instances.iter_mut().find(|v| v.id == id).unwrap();
            if voice.paused() != paused {
                voice.pause(paused, self.output.as_ref().unwrap().frame());
                self.apply_bus(bus);
            }
        } else if let Some(voice) = self.voices.get_mut(&id) {
            voice.info.pause(paused, self.output.as_ref().unwrap().frame());
            voice.apply_mix(&self.buses);
        }
    }

    /// Audio's application listener applies Soloud.pauseAll on mobile.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn pause_all(&mut self, paused: bool) {
        let Some(output) = &self.output else { return };
        let frame = output.frame();
        for bus in self.buses.iter_mut().flat_map(|b| &mut b.instances) {
            bus.pause(paused, frame);
        }
        for voice in self.voices.values_mut() {
            voice.info.pause(paused, frame);
            voice.apply_mix(&self.buses);
        }
    }

    pub(super) fn mix_voice(&mut self, id: i32, pan: Option<f32>, volume: Option<f32>, pitch: Option<f32>) {
        if let Some(bus) = self.bus_for_id(id) {
            let state = &mut self.buses[bus.0];
            if state.current != id {
                return;
            }
            if let Some(pan) = pan {
                state.pan = pan;
            }
            if let Some(volume) = volume {
                state.volume = volume;
            }
            if let Some(pitch) = pitch {
                state.pitch = pitch;
            }
            self.apply_bus(bus);
        } else if let Some(voice) = self.voices.get_mut(&id) {
            if let Some(pan) = pan {
                voice.pan = pan;
            }
            if let Some(volume) = volume {
                voice.volume = volume;
            }
            if let Some(pitch) = pitch {
                voice.pitch = pitch;
            }
            voice.apply_mix(&self.buses);
        }
    }

    pub(super) fn stop_source(&mut self, source: MapAudioSource) {
        self.voices.retain(|_, voice| {
            if voice.source == source {
                voice.sink.stop();
                false
            } else {
                true
            }
        });
    }

    pub(crate) fn stop_all_music(&mut self) {
        self.voices.retain(|_, voice| {
            if matches!(voice.source, MapAudioSource::Music(_)) {
                voice.sink.stop();
                false
            } else {
                true
            }
        });
        for track in self.music.values_mut() {
            track.voice = 0;
        }
    }

    pub(super) fn start_voice(
        &mut self,
        source: MapAudioSource,
        bus: Option<AudioBus>,
        volume: f32,
        pitch: f32,
        pan: f32,
        looping: bool,
    ) -> i32 {
        if self.output.is_none() {
            return -1;
        }
        if let Some(bus) = bus {
            let state = &mut self.buses[bus.0];
            if state.current().is_none() {
                return 0;
            }
            state.attached = true;
        }
        let looping = Arc::new(AtomicBool::new(looping));
        let pan_control = Arc::new(PanControl::new(pan));
        let filter = bus.map(|bus| Arc::clone(&self.buses[bus.0].filter));
        let samples: Box<dyn Source<Item = f32> + Send> = match source {
            MapAudioSource::Sound(id) => {
                if !self.sounds[&id].valid() {
                    return -1;
                }
                let samples: Box<dyn Source<Item = f32> + Send> = match &self.sounds[&id].data {
                    SoundAssetData::Decoded(clip) => Box::new(ClipSamples {
                        clip: clip.clone(),
                        cursor: 0,
                        looping: Arc::clone(&looping),
                    }),
                    SoundAssetData::Stream(media) => Box::new(StreamSoundSamples {
                        media: media.clone(),
                        decoder: decode_stream(media).expect("registered sound stream must decode"),
                        looping: Arc::clone(&looping),
                    }),
                    _ => unreachable!(),
                };
                Box::new(SoundSamples::new(
                    samples,
                    Arc::clone(&pan_control),
                    filter,
                ))
            }
            MapAudioSource::Music(id) => {
                let track = &self.music[&id];
                let Some(media) = &track.stream else {
                    return -1;
                };
                Box::new(MusicStream::new(
                    media.clone(),
                    Arc::clone(&looping),
                    Arc::clone(&pan_control),
                    filter,
                ))
            }
        };
        let Some(info) = self.allocate_voice(PlaybackSource::Audio(source)) else {
            return 0;
        };
        let id = info.id;
        let voice = Voice {
            info,
            source,
            bus,
            sink: Sink::try_new(&self.output.as_ref().unwrap().handle)
                .expect("audio output mixer disconnected"),
            looping,
            pan_control,
            pan,
            volume: if volume < 0.0 { 1.0 } else { volume },
            pitch: if pitch <= 0.0 { 1.0 } else { pitch },
        };
        voice.apply_mix(&self.buses);
        voice.sink.append(samples);
        self.voices.insert(id, voice);
        id
    }
}
