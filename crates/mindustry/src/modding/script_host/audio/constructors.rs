// Source: Arc/arc-core/src/arc/audio/{Audio,Sound,RandomSound,Music}.java
// Source: core/src/mindustry/core/FileTree.java
use super::{AudioSource, GameHost, HostError, HostEventHub, HostReference, HostValue, music, random_sound, sound, sound_id};
use super::super::{call_global, packets};
use boa_engine::{Context, JsResult, JsValue};
use crate::audio::{AudioLoad, SoundId};
use std::path::Path;

pub(super) fn children(values: &[HostValue]) -> Result<Vec<SoundId>, HostError> {
    values.iter().map(sound_id).collect()
}

fn file(value: &HostValue) -> Result<&Path, HostError> {
    if let HostValue::Object(object) = value
        && let Some(HostReference::AudioFile { file, .. }) = &object.reference
    {
        return Ok(file);
    }
    Err(HostError::new("Expected an audio Fi"))
}

impl HostEventHub {
    /// The decoder thread only sends decoded samples. Run and release a
    /// one-shot Runnable on the owning Boa realm, outside the mixer borrow.
    pub(in crate::modding) fn dispatch_audio_callbacks(&self, context: &mut Context) -> JsResult<()> {
        for (id, success) in self.audio_callbacks.take() {
            let id = JsValue::from(id as f64);
            if success && let Err(error) = call_global(
                context, "__dispatchHostEvent", std::slice::from_ref(&id),
            ) {
                crate::arc::util::log::error!("Error in Sound.checkLazyLoad: {error}");
            }
            call_global(context, "__releaseHostCallback", &[id])?;
        }
        Ok(())
    }
}

impl GameHost<'_> {
    pub(super) fn set_audio_file(
        &self, source: AudioSource, value: &HostValue,
    ) -> Result<(), HostError> {
        let path = if matches!(value, HostValue::Null) { None } else { Some(file(value)?) };
        if let Some(client) = self.event_hub.audio.get() {
            client.device.borrow_mut().set_source_file(source, path);
        } else {
            let mut registry = self.event_hub.headless_audio.borrow_mut();
            if let HostValue::Object(handle) = value {
                registry.files.insert(source, handle.clone());
            } else {
                registry.files.remove(&source);
            }
        }
        Ok(())
    }

    pub(super) fn load_audio(
        &self, source: AudioSource, method: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Array, Bool, Number, Object, Undefined};
        let client = self.event_hub.audio.get();
        match (source, method, args) {
            (AudioSource::Sound(id), "checkLazyLoad", [Number(callback)]) => {
                let callback = *callback as u64;
                let Some(client) = client else {
                    self.event_hub.headless_audio.borrow_mut().lazy.remove(&id);
                    return Ok(Bool(false));
                };
                let queue = self.event_hub.audio_callbacks.clone();
                let started = client.device.borrow_mut().check_lazy_load(id, Box::new(move |ok| {
                    queue.borrow_mut().push((callback, ok));
                }));
                return Ok(Bool(started));
            }
            (AudioSource::Sound(_), "load" | "loadLazy", [file_arg @ Object(_)])
            | (AudioSource::Music(_), "load", [file_arg @ Object(_)]) => {
                let path = file(file_arg)?;
                let lazy = method == "loadLazy";
                if let Some(client) = client {
                    client.device.borrow_mut().load_audio_file(source, path, lazy)
                        .map_err(|error| HostError::new(error.to_string()))?;
                } else {
                    if let AudioSource::Sound(id) = source {
                        let mut registry = self.event_hub.headless_audio.borrow_mut();
                        if lazy {
                            registry.lazy.insert(id);
                        } else if registry.children.contains_key(&id) {
                            return Ok(Undefined);
                        }
                    }
                    self.set_audio_file(source, file_arg)?;
                }
            }
            (AudioSource::Sound(_), "load", [Array(values), Bool(_)])
            | (AudioSource::Music(_), "load", [Array(values)]) => {
                let stream = !matches!(args.get(1), Some(Bool(false)));
                let bytes = packets::bytes(values)?;
                if let Some(client) = client {
                    client.device.borrow_mut().load_audio_bytes(source, bytes, stream)
                        .map_err(|error| HostError::new(error.to_string()))?;
                }
            }
            _ => return Err(HostError::new(format!("No matching audio overload '{method}'"))),
        }
        Ok(Undefined)
    }

    pub(super) fn audio_file(&self, name: &str) -> Result<HostValue, HostError> {
        let file = match self.event_hub.audio.get() {
            Some(client) => client.device.borrow().file_tree().audio_file(name),
            None => self.registry.mod_sound_tree.audio_file(name),
        }.ok_or_else(|| HostError::new("Expected a sound or music asset path"))?;
        Ok(super::source::file((Path::new(name), &file)))
    }

    pub(super) fn construct_audio(
        &self,
        method: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let client = self.event_hub.audio.get();
        if method == "__newRandomSound" {
            let values = match args {
                [HostValue::Array(values)] => values.as_slice(),
                _ => args,
            };
            let children = children(values)?;
            let id = if let Some(client) = client {
                client.device.borrow_mut().create_random_sound(children)
            } else {
                let mut registry = self.event_hub.headless_audio.borrow_mut();
                let id = registry.allocate_sound();
                registry.children.insert(id, children);
                id
            };
            return Ok(random_sound(id));
        }
        let (is_music, path, mode) = match (method, args) {
            ("__newSound" | "__newMusic", []) => (method == "__newMusic", None, AudioLoad::Constructor),
            ("__newSound" | "__newMusic", [value]) => {
                (method == "__newMusic", Some(file(value)?), AudioLoad::Constructor)
            }
            ("newSound" | "newMusic", [value]) => {
                (method == "newMusic", Some(file(value)?), AudioLoad::Factory)
            }
            ("__createStream" | "__createMusic", [value]) => {
                (method == "__createMusic", Some(file(value)?), AudioLoad::Stream)
            }
            ("__createLazy", [value]) => (false, Some(file(value)?), AudioLoad::Lazy),
            _ => return Err(HostError::new(format!("No matching audio constructor '{method}'"))),
        };
        if let Some(client) = client {
            let device = &mut *client.device.borrow_mut();
            let result = if is_music {
                device.create_music(path, mode).map(music)
            } else {
                device.create_sound(path, mode).map(sound)
            };
            return result.map_err(|error| HostError::new(error.to_string()));
        }

        let mut registry = self.event_hub.headless_audio.borrow_mut();
        let source = if is_music {
            registry.next_music -= 1;
            AudioSource::Music(registry.next_music)
        } else {
            AudioSource::Sound(registry.allocate_sound())
        };
        if mode != AudioLoad::Factory && let Some(HostValue::Object(handle)) = args.first() {
            registry.files.insert(source, handle.clone());
        }
        if mode == AudioLoad::Lazy && let AudioSource::Sound(id) = source {
            registry.lazy.insert(id);
        }
        Ok(match source {
            AudioSource::Sound(id) => sound(id),
            AudioSource::Music(id) => music(id),
        })
    }
}

