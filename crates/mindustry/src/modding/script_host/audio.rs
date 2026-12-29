// Source: core/src/mindustry/{audio/SoundControl,core/FileTree,mod/Scripts}.java
// Source: core/src/mindustry/audio/{MusicContainer,SoundLoop}.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
// Source: Arc/arc-core/src/arc/audio/{Audio,AudioBus,Sound,Music,AudioSource}.java
//! Host handles retain audio object identity; playback goes to the client mixer.
mod playlist;
mod source;

use super::{GameHost, HostError, HostEventHub, HostHandle, HostReference, HostValue, number_value};
use crate::audio::{
    AudioBus, AudioDevice, AudioSource, ClientAudio, MusicId, MusicPlaylist, MusicSelection, SoundControl, SoundId,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

const TRACKS: &[&str] = &[
    "boss1", "boss2", "editor", "fine", "game1", "game2", "game3", "game4", "game5",
    "game6", "game7", "game8", "game9", "land", "launch", "menu",
];

/// Generated Sounds has a static soundToId map before Sounds.load runs.
/// Headless hosts do not load the client assets or populate idToSound.
#[derive(Default)]
pub(super) struct Headless {
    by_id: HashMap<i32, SoundId>,
    registered: HashMap<SoundId, i32>,
    next_music: i32,
}

fn headless_sound(name: &str) -> Option<SoundId> {
    match name {
        "none" => Some(-1),
        "unset" => Some(-2),
        _ => crate::modding::patch_assets::VANILLA_SOUNDS
            .iter()
            .copied()
            .filter(|&n| !matches!(n, "none" | "unset"))
            .position(|n| n == name)
            .map(|i| i as i32),
    }
}

impl HostEventHub {
    pub fn bind_audio(&self, audio: &Rc<ClientAudio>) {
        self.audio.set(audio.clone()).ok().unwrap();
    }
}

fn number(value: impl Into<f64>) -> HostValue {
    HostValue::Number(value.into())
}

fn music(id: MusicId) -> HostValue {
    HostHandle::new("arc.audio.Music", format!("audio:music:{id}"))
        .retaining(HostReference::Audio(AudioSource::Music(id)))
}

fn sound(id: SoundId) -> HostValue {
    HostHandle::new("arc.audio.Sound", format!("audio:sound:{id}"))
        .retaining(HostReference::Audio(AudioSource::Sound(id)))
}

pub(super) fn content_sound(client: Option<&Rc<ClientAudio>>, name: &str) -> Result<HostValue, String> {
    let id = match client {
        Some(client) => client.device.borrow_mut().content_sound(name),
        None => headless_sound(name),
    };
    id.map(sound).ok_or_else(|| format!("Unknown Sound '{name}'"))
}

pub(super) fn content_choices(
    client: Option<&Rc<ClientAudio>>,
    owner: &str,
    names: &[String],
) -> Result<HostValue, String> {
    let Some(client) = client else {
        return Ok(sound(-1));
    };
    let id = client.device.borrow_mut().content_choices(owner, names);
    Ok(sound(id))
}

pub(super) fn content_name(
    client: Option<&Rc<ClientAudio>>,
    value: &HostValue,
) -> Result<String, HostError> {
    let id = sound_id(value)?;
    if let Some(client) = client {
        return Ok(client.device.borrow_mut().content_sound_name(id));
    }
    Ok(match id {
        -1 => "none",
        -2 => "unset",
        _ => crate::modding::patch_assets::VANILLA_SOUNDS
            .iter()
            .copied()
            .filter(|&n| !matches!(n, "none" | "unset"))
            .nth(id as usize)
            .ok_or_else(|| HostError::new("Unknown generated Sound"))?,
    }.to_owned())
}

fn music_id(value: &HostValue) -> Result<MusicId, HostError> {
    if let HostValue::Object(object) = value
        && let Some(HostReference::Audio(AudioSource::Music(id))) = object.reference
    {
        return Ok(id);
    }
    Err(HostError::new("Expected Music"))
}

fn sound_id(value: &HostValue) -> Result<SoundId, HostError> {
    if let HostValue::Object(object) = value
        && let Some(HostReference::Audio(AudioSource::Sound(id))) = object.reference
    {
        return Ok(id);
    }
    Err(HostError::new("Expected Sound"))
}

fn bus(bus: AudioBus) -> HostValue {
    GameHost::handle("arc.audio.AudioBus", match bus {
        AudioBus::Ui => "audio:uiBus",
        AudioBus::Sound => "audio:soundBus",
        AudioBus::Music => "audio:musicBus",
    })
}

fn bus_handle(handle: &HostHandle) -> Option<AudioBus> {
    match handle.key() {
        "audio:uiBus" => Some(AudioBus::Ui),
        "audio:soundBus" => Some(AudioBus::Sound),
        "audio:musicBus" => Some(AudioBus::Music),
        _ => None,
    }
}

fn bus_value(value: &HostValue) -> Result<Option<AudioBus>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Object(handle) => bus_handle(handle)
            .map(Some)
            .ok_or_else(|| HostError::new("Expected an AudioBus")),
        _ => Err(HostError::new("Expected an AudioBus")),
    }
}

fn unknown(object: &HostHandle, name: &str) -> HostError {
    HostError::new(format!("Unknown {} field or overload '{name}'", object.class()))
}

impl GameHost<'_> {
    pub(super) fn audio_field(&self, object: &HostHandle, name: &str) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null};
        if let Some(HostReference::Playlist(list)) = &object.reference {
            return match name {
                "size" => Ok(number(list.borrow().len() as i32)),
                "ordered" => Ok(Bool(true)),
                _ => Err(unknown(object, name)),
            };
        }
        if let Some(HostReference::MusicContainer(container)) = &object.reference {
            return match name {
                "name" => Ok(container.borrow().name.clone().map_or(Null, HostValue::String)),
                _ => Err(unknown(object, name)),
            };
        }
        let client = self.event_hub.audio.get();
        if object.key() == "audio:Sounds" {
            let id = match client {
                Some(audio) => audio.device.borrow().generated_sound(name),
                None => headless_sound(name),
            };
            return id.map(sound).ok_or_else(|| unknown(object, name));
        }
        if object.key() == "audio:Musics" {
            let index = TRACKS.iter().position(|&n| n == name).ok_or_else(|| unknown(object, name))?;
            return Ok(music(match client {
                Some(audio) => audio.device.borrow().loaded_music(name).unwrap(),
                None => index as MusicId,
            }));
        }
        if let Some(HostReference::Audio(source)) = object.reference {
            return match (name, source) {
                ("file", _) => Ok(client.and_then(|audio| {
                    audio.device.borrow().source_file(source).map(source::file)
                }).unwrap_or(Null)),
                ("bus", AudioSource::Sound(id)) => {
                    Ok(client.and_then(|audio| audio.device.borrow().sound_bus(id)).map_or(Null, bus))
                }
                ("sounds", AudioSource::Sound(id)) => {
                    let children = client.and_then(|audio| audio.device.borrow().sound_children(id))
                        .ok_or_else(|| unknown(object, name))?;
                    Ok(HostValue::Array(children.into_iter().map(sound).collect()))
                }
                _ => Err(unknown(object, name)),
            };
        }
        if name == "id" && let Some(bus) = bus_handle(object) {
            return Ok(number(client.map_or(0, |c| c.device.borrow().bus_id(bus))));
        }
        if object.key() == "audio:Audio" {
            match name {
                "soundBus" => return Ok(bus(AudioBus::Sound)),
                "musicBus" => return Ok(bus(AudioBus::Music)),
                _ => {}
            }
        }
        let client = client.ok_or_else(|| unknown(object, name))?;
        Ok(match object.key() {
            "audio:Control" if name == "sound" => Self::handle("mindustry.audio.SoundControl", "audio:control"),
            "audio:control" => {
                let control = client.control.borrow();
                match name {
                    "ambientMusic" => playlist::handle(&control.ambient_music),
                    "bossMusic" => playlist::handle(&control.boss_music),
                    "darkMusic" => playlist::handle(&control.dark_music),
                    "finTime" => number(control.fin_time),
                    "foutTime" => number(control.fout_time),
                    "musicInterval" => number(control.music_interval),
                    "musicChance" => number(control.music_chance),
                    "musicWaveChance" => number(control.music_wave_chance),
                    "uiBus" => bus(AudioBus::Ui),
                    _ => return Err(unknown(object, name)),
                }
            }
            "audio:Audio" => {
                let settings = client.device.borrow().audio_settings();
                match name {
                    "sfxVolume" => number(settings.sfx_volume),
                    "globalPitch" => number(settings.global_pitch),
                    "falloff" => number(settings.falloff),
                    "defaultSoundMaxConcurrent" => number(settings.default_sound_max_concurrent),
                    _ => return Err(unknown(object, name)),
                }
            }
            _ => return Err(unknown(object, name)),
        })
    }

    pub(super) fn set_audio_field(
        &self, object: &HostHandle, name: &str, value: HostValue,
    ) -> Result<(), HostError> {
        if let Some(HostReference::MusicContainer(container)) = &object.reference
            && name == "name"
        {
            container.borrow_mut().name = match value {
                HostValue::String(name) => Some(name),
                HostValue::Null => None,
                _ => return Err(HostError::new("Expected music asset name")),
            };
            return Ok(());
        }
        let client = self.event_hub.audio.get().ok_or_else(|| unknown(object, name))?;
        match object.key() {
            "audio:control" => {
                let mut control = client.control.borrow_mut();
                match name {
                    "ambientMusic" => control.ambient_music = playlist::assigned(&value)?,
                    "bossMusic" => control.boss_music = playlist::assigned(&value)?,
                    "darkMusic" => control.dark_music = playlist::assigned(&value)?,
                    "finTime" => control.fin_time = number_value(value)? as f32,
                    "foutTime" => control.fout_time = number_value(value)? as f32,
                    "musicInterval" => control.music_interval = number_value(value)? as f32,
                    "musicChance" => control.music_chance = number_value(value)? as f32,
                    "musicWaveChance" => control.music_wave_chance = number_value(value)? as f32,
                    _ => return Err(unknown(object, name)),
                }
            }
            "audio:Audio" => {
                let mut device = client.device.borrow_mut();
                let mut settings = device.audio_settings();
                match name {
                    "sfxVolume" => settings.sfx_volume = number_value(value)? as f32,
                    "globalPitch" => settings.global_pitch = number_value(value)? as f32,
                    "falloff" => settings.falloff = number_value(value)? as f32,
                    "defaultSoundMaxConcurrent" => settings.default_sound_max_concurrent = number_value(value)? as i32,
                    _ => return Err(unknown(object, name)),
                }
                device.set_audio_settings(settings);
            }
            _ if name == "bus" => {
                client.device.borrow_mut().sound_parameter(
                    sound_id(&HostValue::Object(object.clone()))?,
                    crate::audio::SoundParameter::Bus(bus_value(&value)?),
                );
            }
            _ => return Err(unknown(object, name)),
        }
        Ok(())
    }

    pub(super) fn audio_call(
        &mut self, object: &HostHandle, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, String, Undefined};
        if let Some(HostReference::AudioFile { path, file }) = &object.reference {
            return source::file_call(path, file, name);
        }
        if object.key() == "audio:Audio" {
            match (name, args) {
                ("__newSoundLoop", [value, Number(volume)]) => {
                    let instance = Rc::new(RefCell::new(crate::audio::SoundLoop::new(
                        sound_id(value)?, *volume as f32,
                    )));
                    return Ok(HostHandle::new(
                        "mindustry.audio.SoundLoop", format!("audio:loop:{:p}", Rc::as_ptr(&instance)),
                    ).retaining(HostReference::SoundLoop(instance)));
                }
                ("__newMusicContainer", args) => {
                    let name = match args {
                        [] => Some(std::string::String::new()),
                        [String(name)] => Some(name.clone()),
                        [Null] => None,
                        _ => return Err(unknown(object, name)),
                    };
                    let instance = Rc::new(RefCell::new(crate::audio::MusicContainer::from_nullable(name)));
                    return Ok(HostHandle::new(
                        "mindustry.audio.MusicContainer", format!("audio:container:{:p}", Rc::as_ptr(&instance)),
                    ).retaining(HostReference::MusicContainer(instance)));
                }
                _ => {}
            }
        }
        let client = self.event_hub.audio.get().cloned();
        if let Some(HostReference::MusicContainer(container)) = &object.reference {
            return match (name, args) {
                ("get", []) => Ok(container.borrow_mut().get(|name| {
                    SoundControl::find_music(Some(name), &mut *client.as_ref()?.device.borrow_mut())
                }).map_or(Null, music)),
                ("toString", []) => Ok(container.borrow().name.clone().map_or(Null, String)),
                _ => Err(unknown(object, name)),
            };
        }
        if let Some(HostReference::SoundLoop(instance)) = &object.reference {
            let mut instance = instance.borrow_mut();
            match (name, args) {
                ("update", [Number(x), Number(y), Bool(playing), scale @ ..]) => {
                    let scale = match scale {
                        [] => 1.0,
                        [Number(volume)] => *volume as f32,
                        _ => return Err(unknown(object, name)),
                    };
                    if let Some(client) = &client {
                        instance.update(
                            &mut *client.device.borrow_mut(), *x as f32, *y as f32, *playing, scale,
                            self.logic.time.delta,
                        );
                    }
                }
                ("stop", []) => {
                    if let Some(client) = &client {
                        instance.stop(&mut *client.device.borrow_mut());
                    }
                }
                _ => return Err(unknown(object, name)),
            }
            return Ok(Undefined);
        }
        let Some(client) = client else {
            return self.headless_audio_call(object, name, args);
        };
        let device = &mut *client.device.borrow_mut();
        if let Some(bus) = bus_handle(object) {
            return source::bus_call(device, bus, name, args);
        }
        if let Some(HostReference::Audio(source)) = object.reference {
            return self.audio_source(device, source, name, args);
        }
        if let Some(HostReference::Playlist(list)) = &object.reference {
            return playlist::call(device, list, object, name, args);
        }
        match (object.key(), name, args) {
            ("audio:Sounds", "getSoundId", [value]) => return Ok(number(device.get_sound_id(sound_id(value)?))),
            ("audio:Sounds", "getSound", [Number(id)]) => return Ok(sound(device.get_sound(*id as i32))),
            ("audio:Sounds", "registerSound", [value, Number(id)]) => device.register_sound_id(sound_id(value)?, *id as i32),
            ("audio:Sounds", "unregisterSound", [value]) => device.unregister_sound(sound_id(value)?),
            ("audio:tree", "loadMusic", [String(name)]) => return Ok(music(device.load_music(name))),
            ("audio:tree", "loadSound", [String(name)]) => return Ok(sound(device.load_sound(name))),
            ("audio:tree", "getAudioPath", [String(name)]) => return Ok(device.audio_path(name).map_or(Null, String)),
            ("audio:control" | "audio:SoundControl", "findMusic", [Null]) => return Ok(Null),
            ("audio:control" | "audio:SoundControl", "findMusic", [String(name)]) => {
                return Ok(SoundControl::find_music(Some(name), device).map_or(Null, music));
            }
            ("audio:control", "getCurrent", []) => {
                return Ok(client.control.borrow().current().map_or(Null, music));
            }
            ("audio:control", "isPlaying", []) => return Ok(Bool(client.control.borrow().is_playing(device))),
            ("audio:control", "stop", []) => client.control.borrow_mut().stop(device),
            ("audio:control", "keepSilent", []) => client.control.borrow_mut().keep_silent(),
            ("audio:control", "playMusic", [value, Bool(interrupt)]) => {
                let track = if matches!(value, Null) { None } else { Some(music_id(value)?) };
                let volume = MusicSelection::volume(&self.logic.state, self.settings.get_int("musicvol"));
                client.control.borrow_mut().play_music(device, track, *interrupt, volume);
            }
            ("audio:control", "playRandom", []) => {
                let mut selection = MusicSelection::new(
                    self.logic, self.local_player, self.settings.get_int("musicvol"),
                );
                client.control.borrow_mut().play_random(device, &mut selection);
            }
            ("audio:control", "loop", [value, rest @ ..]) => {
                let (x, y, volume, pitch) = match rest {
                    [Number(volume)] => {
                        let (x, y) = device.camera_position();
                        (x, y, *volume as f32, 1.0)
                    }
                    [position, Number(volume), pitch @ ..] => {
                        let point = self.fx_position(position)?;
                        let pitch = match pitch {
                            [] => 1.0,
                            [Number(pitch)] => *pitch as f32,
                            _ => return Err(unknown(object, name)),
                        };
                        (point.x, point.y, *volume as f32, pitch)
                    }
                    _ => return Err(unknown(object, name)),
                };
                client.control.borrow_mut().add_loop(device, sound_id(value)?, x, y, volume, pitch);
            }
            ("audio:Audio", _, _) => return source::audio_call(device, name, args),
            _ => return Err(unknown(object, name)),
        };
        Ok(Undefined)
    }

    fn headless_audio_call(
        &self, object: &HostHandle, name: &str, args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, Undefined};
        let mut registry = self.event_hub.headless_audio.borrow_mut();
        Ok(match (object.key(), name, args) {
            ("audio:tree", "loadMusic", [_]) => {
                registry.next_music -= 1;
                music(registry.next_music)
            }
            ("audio:tree", "loadSound", [_]) => sound(-1),
            ("audio:tree", "getAudioPath", [HostValue::String(name)]) => {
                self.registry.mod_sound_tree.audio_path(name).map_or(Null, HostValue::String)
            }
            ("audio:SoundControl", "findMusic", [_]) => Null,
            ("audio:Sounds", "getSound", [Number(id)]) => sound(*registry.by_id.get(&(*id as i32)).unwrap_or(&-1)),
            ("audio:Sounds", "getSoundId", [value]) => {
                let id = sound_id(value)?;
                number(registry.registered.get(&id).copied().unwrap_or(id.max(-1)))
            }
            ("audio:Sounds", "registerSound", [value, Number(id)]) => {
                let value = sound_id(value)?;
                registry.by_id.insert(*id as i32, value);
                registry.registered.insert(value, *id as i32);
                Undefined
            }
            ("audio:Sounds", "unregisterSound", [value]) => {
                let value = sound_id(value)?;
                if let Some(&id) = registry.registered.get(&value) && id != 0 {
                    registry.registered.insert(value, -1);
                    registry.by_id.remove(&id);
                }
                Undefined
            }
            ("audio:Audio", "initialized", []) => Bool(false),
            (_, "playing" | "valid" | "isLazy" | "isPlaying", []) => Bool(false),
            (_, "play" | "stop" | "dispose", []) if bus_handle(object).is_some() => Undefined,
            (_, "setVolume", [_]) if bus_handle(object).is_some() => Undefined,
            (_, "getLength" | "getPosition" | "countPlaying", []) => number(0),
            (_, "calcPan" | "calcVolume", _) => number(0),
            (_, "calcFalloff", _) => number(1),
            (_, "play" | "loop" | "at", _) if object.class() == "arc.audio.Sound" => number(-1),
            (_, "play" | "stop" | "dispose", []) if object.class() == "arc.audio.Music" || object.class() == "arc.audio.Sound" => Undefined,
            _ => return Err(unknown(object, name)),
        })
    }
}
