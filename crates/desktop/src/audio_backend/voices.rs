// Source: Arc/arc-core/src/arc/audio/{Audio,AudioBus,AudioSource,Sound,Music}.java
use super::*;

/// An AudioBus is itself a playable source. Its handle survives a stop, but
/// replaying it must not make any old voice ID valid again.
pub(super) struct BusState {
    pub(super) id: i32,
    pub(super) voice: i32,
    pub(super) valid: bool,
    pub(super) playing: bool,
    paused: bool,
    pitch: f32,
    volume: f32,
    pan: f32,
}

impl BusState {
    pub(super) fn new(valid: bool) -> Self {
        Self {
            id: 0,
            voice: 0,
            valid,
            playing: false,
            paused: false,
            pitch: 1.0,
            volume: 1.0,
            pan: 0.0,
        }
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
    pub(super) paused: bool,
    started: Instant,
    pub(super) protected: bool,
}

impl Voice {
    fn apply_mix(&self, buses: &[BusState]) {
        let bus = self.bus.map(|b| &buses[b.0]);
        self.pan_control.set(self.pan, bus.map_or(0.0, |b| b.pan));
        self.sink.set_volume(self.volume * bus.map_or(1.0, |b| b.volume));
        self.sink.set_speed(self.pitch * bus.map_or(1.0, |b| b.pitch));
        if self.paused || bus.is_some_and(|b| !b.playing || b.paused) {
            self.sink.pause();
        } else {
            self.sink.play();
        }
    }
}

impl NativeMixer {
    pub(super) fn play_bus(&mut self, bus: AudioBus) {
        let state = &self.buses[bus.0];
        if self.output.is_none() || !state.valid || self.is_voice_playing(state.id) {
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
        let state = &mut self.buses[bus.0];
        if self.output.is_none() || !state.valid {
            return -1;
        }
        let voice = self.next_voice;
        self.next_voice += 1;
        state.playing = true;
        state.paused = false;
        state.voice = voice;
        state.volume = volume;
        state.pitch = pitch;
        state.pan = pan;
        self.apply_bus(bus);
        voice
    }

    pub(super) fn stop_bus(&mut self, bus: AudioBus) {
        let state = &mut self.buses[bus.0];
        state.playing = false;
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
        self.buses.iter().position(|state| state.playing && state.voice == id).map(AudioBus)
    }

    fn apply_bus(&self, bus: AudioBus) {
        for voice in self.voices.values().filter(|v| v.bus == Some(bus)) {
            voice.apply_mix(&self.buses);
        }
    }

    pub(super) fn pause_voice(&mut self, id: i32, paused: bool) {
        if let Some(bus) = self.bus_for_id(id) {
            let state = &mut self.buses[bus.0];
            if state.paused != paused {
                state.paused = paused;
                self.apply_bus(bus);
            }
        } else if let Some(voice) = self.voices.get_mut(&id) {
            voice.paused = paused;
            voice.apply_mix(&self.buses);
        }
    }

    /// Audio's application listener applies Soloud.pauseAll on mobile.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn pause_all(&mut self, paused: bool) {
        for bus in &mut self.buses {
            bus.paused = paused;
        }
        for voice in self.voices.values_mut() {
            voice.paused = paused;
            voice.apply_mix(&self.buses);
        }
    }

    pub(super) fn mix_voice(&mut self, id: i32, pan: Option<f32>, volume: Option<f32>, pitch: Option<f32>) {
        if let Some(bus) = self.bus_for_id(id) {
            let state = &mut self.buses[bus.0];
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

    fn admit_sound(&mut self, sound: SoundId) -> bool {
        let asset = &self.sounds[&sound];
        let group = asset.concurrent_group;
        let max_concurrent = asset.max_concurrent;
        let priority = asset.priority;
        if asset.single_instance {
            self.stop_sound(sound);
        }
        if max_concurrent == 0 {
            return true;
        }
        let mut count = 0;
        let mut oldest = None;
        for (&id, voice) in &self.voices {
            let MapAudioSource::Sound(other) = voice.source else {
                continue;
            };
            let source = &self.sounds[&other];
            let in_group = match group {
                Some(group) => source.concurrent_group == Some(group),
                None => other == sound,
            };
            if !in_group || voice.sink.empty() {
                continue;
            }
            count += 1;
            if !voice.protected
                && source.priority <= priority
                && voice.sink.get_pos().as_secs_f32() >= source.min_playtime()
                && oldest.is_none_or(|(_, started)| voice.started < started)
            {
                oldest = Some((id, voice.started));
            }
        }
        if count < max_concurrent {
            true
        } else if let Some((id, _)) = oldest {
            self.stop_voice(id);
            true
        } else {
            false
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
        let looping = Arc::new(AtomicBool::new(looping));
        let pan_control = Arc::new(PanControl::new(pan));
        let samples: Box<dyn Source<Item = f32> + Send> = match source {
            MapAudioSource::Sound(id) => {
                if !self.sounds[&id].valid() || !self.admit_sound(id) {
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
                    (bus == Some(self.routes.sound)).then(|| Arc::clone(&self.filter)),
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
                ))
            }
        };
        let voice = Voice {
            source,
            bus,
            sink: Sink::try_new(&self.output.as_ref().unwrap().1)
                .expect("audio output mixer disconnected"),
            looping,
            pan_control,
            pan,
            volume,
            pitch,
            paused: false,
            started: Instant::now(),
            protected: false,
        };
        voice.apply_mix(&self.buses);
        voice.sink.append(samples);
        let id = self.next_voice;
        self.next_voice += 1;
        self.voices.insert(id, voice);
        id
    }
}
