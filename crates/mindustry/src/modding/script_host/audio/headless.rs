// Source: Arc/arc-core/src/arc/mock/MockAudio.java
// Source: Arc/arc-core/src/arc/audio/{Audio,Sound,Music}.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
use super::{
    AudioBus, AudioSource, GameHost, HostError, HostHandle, HostReference, HostValue, MusicId,
    SoundId, bus_handle, bus_value, music, number, random_sound, sound, sound_id, unknown,
};
use crate::audio::AudioSettings;
use std::collections::{HashMap, HashSet};

/// MockAudio never initializes the device. The Java source objects still own
/// their fields, and generated soundToId exists before Sounds.load runs.
#[derive(Default)]
pub struct Headless {
    by_id: HashMap<i32, SoundId>,
    registered: HashMap<SoundId, Option<i32>>,
    sound_count: SoundId,
    bus_count: usize,
    pub(super) bus_ids: HashMap<AudioBus, i32>,
    pub(super) next_music: MusicId,
    pub(super) files: HashMap<AudioSource, HostHandle>,
    pub(super) children: HashMap<SoundId, Vec<SoundId>>,
    pub(super) lazy: HashSet<SoundId>,
    pub(super) buses: HashMap<SoundId, Option<AudioBus>>,
    pub(super) settings: AudioSettings,
    volume: HashMap<MusicId, f32>,
    looping: HashSet<MusicId>,
}

impl Headless {
    pub(super) fn allocate_sound(&mut self) -> SoundId {
        self.sound_count += 1;
        let id = -2 - self.sound_count;
        self.buses.insert(id, Some(self.settings.routes.sound));
        id
    }

    pub(super) fn create_bus(&mut self) -> AudioBus {
        let bus = AudioBus(3 + self.bus_count);
        self.bus_count += 1;
        bus
    }

    pub(super) fn sound_bus(&self, id: SoundId) -> Option<AudioBus> {
        self.buses.get(&id).copied().unwrap_or(Some(AudioBus::SOUND))
    }

    pub(super) fn sound(&self, id: SoundId) -> HostValue {
        if self.children.contains_key(&id) { random_sound(id) } else { sound(id) }
    }

    fn registered_id(&self, id: SoundId) -> Option<i32> {
        self.registered.get(&id).copied().unwrap_or_else(|| (id >= 0).then_some(id))
    }
}

impl GameHost<'_> {
    pub(super) fn headless_audio_call(
        &self, object: &HostHandle, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, String, Undefined};
        let mut registry = self.event_hub.headless_audio.borrow_mut();
        if let Some(HostReference::Audio(source)) = object.reference {
            match (name, args) {
                ("valid" | "isPlaying", []) => return Ok(Bool(false)),
                ("isLazy", []) => return Ok(Bool(matches!(source,
                    AudioSource::Sound(id) if registry.lazy.contains(&id)
                ))),
                ("getLength" | "countPlaying", []) => return Ok(number(0)),
                ("dispose" | "stop", []) => return Ok(Undefined),
                ("toString", []) => {
                    let name = registry.files.get(&source).and_then(|handle| {
                        let HostReference::AudioFile { path, .. } = handle.reference.as_ref()? else {
                            return None;
                        };
                        Some(path.to_string_lossy().replace('\\', "/"))
                    });
                    return Ok(String(match source {
                        AudioSource::Sound(_) => format!("Sound: {}", name.as_deref().unwrap_or("(uninitialized)")),
                        AudioSource::Music(_) => format!("SoloudMusic: {}", name.as_deref().unwrap_or("null")),
                    }));
                }
                _ => {}
            }
            return Ok(match (source, name, args) {
                (AudioSource::Sound(id), "setBus", [value]) => {
                    registry.buses.insert(id, bus_value(value)?);
                    Undefined
                }
                (AudioSource::Sound(_), "calcPan", [_, _]) => number(0),
                (AudioSource::Sound(_), "calcVolume", [_, _]) => number(registry.settings.sfx_volume),
                (AudioSource::Sound(_), "calcFalloff", [_, _]) => number(1),
                (AudioSource::Sound(_), "play" | "loop" | "at", _) => number(-1),
                (AudioSource::Sound(_), "setPriority" | "setMinConcurrentInterrupt"
                    | "setMaxConcurrent" | "setConcurrentGroup" | "setFalloffOffset" | "setMinInterval", [Number(_)])
                | (AudioSource::Sound(_), "setSingleInstance", [Bool(_)])
                | (AudioSource::Sound(_), "setMinConcurrentInterruptFraction", [Number(_), Number(_)]) => Undefined,
                (AudioSource::Music(id), "getVolume", []) => number(registry.volume.get(&id).copied().unwrap_or(1.0)),
                (AudioSource::Music(id), "setVolume", [Number(volume)])
                | (AudioSource::Music(id), "set", [Number(_), Number(volume)]) => {
                    registry.volume.insert(id, *volume as f32);
                    Undefined
                }
                (AudioSource::Music(id), "isLooping", []) => Bool(registry.looping.contains(&id)),
                (AudioSource::Music(id), "setLooping", [Bool(value)]) => {
                    if *value { registry.looping.insert(id); } else { registry.looping.remove(&id); }
                    Undefined
                }
                (AudioSource::Music(_), "getPosition", []) => number(0),
                (AudioSource::Music(_), "play", [])
                | (AudioSource::Music(_), "pause", [Bool(_)])
                | (AudioSource::Music(_), "setPosition", [Number(_)]) => Undefined,
                _ => return Err(unknown(object, name)),
            });
        }
        if let Some(bus) = bus_handle(object) {
            return Ok(match (name, args) {
                ("stop", []) => {
                    registry.bus_ids.insert(bus, 0);
                    Undefined
                }
                ("playing" | "valid" | "isLazy", []) => Bool(false),
                ("play" | "dispose", []) | ("setVolume", [_]) => Undefined,
                ("getLength" | "countPlaying", []) => number(0),
                _ => return Err(unknown(object, name)),
            });
        }
        Ok(match (object.key(), name, args) {
            ("audio:tree", "loadMusic", [_]) => {
                registry.next_music -= 1;
                music(registry.next_music)
            }
            ("audio:tree", "loadSound", [_]) => sound(-1),
            ("audio:tree", "getAudioPath", [String(name)]) => {
                self.registry.mod_sound_tree.audio_path(name).map_or(Null, String)
            }
            ("audio:SoundControl", "findMusic", [_]) => Null,
            ("audio:Sounds", "getSound", [Number(id)]) => {
                registry.sound(registry.by_id.get(&(*id as i32)).copied().unwrap_or(-1))
            }
            ("audio:Sounds", "getSoundId", [value]) => number(registry.registered_id(sound_id(value)?).unwrap_or(-1)),
            ("audio:Sounds", "registerSound", [value, Number(id)]) => {
                let value = sound_id(value)?;
                registry.by_id.insert(*id as i32, value);
                registry.registered.insert(value, Some(*id as i32));
                Undefined
            }
            ("audio:Sounds", "unregisterSound", [value]) => {
                let value = sound_id(value)?;
                if let Some(id) = registry.registered_id(value) && id != 0 {
                    registry.registered.insert(value, None);
                    registry.by_id.remove(&id);
                }
                Undefined
            }
            ("audio:Audio", "dispose", []) => Undefined,
            ("audio:Audio", "initialized", []) | ("audio:Audio", "isPlaying", [_]) => Bool(false),
            ("audio:Audio", "play", [_, _, _, _, _]) => number(-1),
            ("audio:Audio", "countPlaying", [_]) | ("audio:Audio", "countTotalPlaying", []) => number(0),
            ("audio:Audio", "protect" | "setPaused" | "setLooping" | "setPitch" | "setVolume", [_, _])
            | ("audio:Audio", "set", [_, _, _]) | ("audio:Audio", "stop", [_]) => Undefined,
            _ => return Err(unknown(object, name)),
        })
    }
}

