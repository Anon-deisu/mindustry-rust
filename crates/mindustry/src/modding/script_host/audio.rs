// Source: core/src/mindustry/{audio/SoundControl,core/FileTree,mod/Scripts}.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
// Source: Arc/arc-core/src/arc/audio/{Audio,Sound,Music,AudioSource}.java
//! Host handles retain audio object identity; playback goes to the client mixer.
mod playlist;
mod source;

use super::{GameHost, HostError, HostEventHub, HostHandle, HostReference, HostValue, number_value};
use crate::audio::{
    AudioDevice, AudioSource, ClientAudio, MusicId, MusicPlaylist, MusicSelection, SoundControl, SoundId,
};
use std::{collections::HashMap, rc::Rc};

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

fn bus(ui: bool) -> HostValue {
    GameHost::handle("arc.audio.AudioBus", if ui { "audio:uiBus" } else { "audio:soundBus" })
}

fn is_ui_bus(value: &HostValue) -> Result<bool, HostError> {
    match value {
        HostValue::Object(handle) if handle.key() == "audio:uiBus" => Ok(true),
        HostValue::Object(handle) if handle.key() == "audio:soundBus" => Ok(false),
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
                    Ok(client.map_or(Null, |audio| bus(audio.device.borrow().ui_bus(id))))
                }
                _ => Err(unknown(object, name)),
            };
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
                    "uiBus" => bus(true),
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
                    "soundBus" => bus(false),
                    _ => return Err(unknown(object, name)),
                }
            }
            _ => return Err(unknown(object, name)),
        })
    }

    pub(super) fn set_audio_field(
        &self, object: &HostHandle, name: &str, value: HostValue,
    ) -> Result<(), HostError> {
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
                    crate::audio::SoundParameter::UiBus(is_ui_bus(&value)?),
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
        if let Some(HostReference::AudioFile(path)) = &object.reference {
            return source::file_call(path, name);
        }
        let Some(client) = self.event_hub.audio.get().cloned() else {
            return self.headless_audio_call(object, name, args);
        };
        let device = &mut *client.device.borrow_mut();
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
            (_, "valid" | "isLazy" | "isPlaying", []) => Bool(false),
            (_, "getLength" | "getPosition" | "countPlaying", []) => number(0),
            (_, "calcPan" | "calcVolume", _) => number(0),
            (_, "calcFalloff", _) => number(1),
            (_, "play" | "loop" | "at", _) if object.class() == "arc.audio.Sound" => number(-1),
            (_, "play" | "stop" | "dispose", []) if object.class() == "arc.audio.Music" || object.class() == "arc.audio.Sound" => Undefined,
            _ => return Err(unknown(object, name)),
        })
    }
}
