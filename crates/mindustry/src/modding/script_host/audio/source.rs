// Source: Arc/arc-core/src/arc/audio/{Audio,AudioBus,Sound,Music,AudioSource}.java
use super::{
    AudioBus, AudioDevice, AudioSource, GameHost, HostError, HostHandle, HostReference, HostValue,
    MusicId, SoundId, bus_handle, bus_value, number,
};
use crate::audio::{PlaybackSource, SoundParameter, SourceParameter};
use std::path::Path;

pub(super) fn file((path, file): (&Path, &Path)) -> HostValue {
    HostHandle::new("arc.files.Fi", format!("audio:file:{}", file.display()))
        .retaining(HostReference::AudioFile { path: path.to_owned(), file: file.to_owned() })
}

pub(super) fn file_call(path: &Path, file: &Path, name: &str) -> Result<HostValue, HostError> {
    let text = match name {
        "name" => path.file_name().unwrap().to_string_lossy(),
        "nameWithoutExtension" => path.file_stem().unwrap().to_string_lossy(),
        "extension" => path.extension().unwrap_or_default().to_string_lossy(),
        "path" | "toString" => path.to_string_lossy(),
        "pathWithoutExtension" => return Ok(HostValue::String(
            path.with_extension("").to_string_lossy().replace('\\', "/"),
        )),
        "exists" => return Ok(HostValue::Bool(file.exists())),
        "readBytes" => return Ok(HostValue::Array(
            std::fs::read(file).map_err(io_error)?.into_iter().map(|v| number(v as i8)).collect(),
        )),
        "length" => return match file.metadata() {
            Ok(metadata) => Ok(number(metadata.len() as f64)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(number(0)),
            Err(error) => Err(io_error(error)),
        },
        _ => return Err(HostError::new(format!("Unknown Fi method '{name}'"))),
    };
    Ok(HostValue::String(text.replace('\\', "/")))
}

fn io_error(error: std::io::Error) -> HostError {
    HostError::new(error.to_string())
}

fn source(value: &HostValue) -> Result<AudioSource, HostError> {
    if let HostValue::Object(object) = value
        && let Some(HostReference::Audio(source)) = object.reference
    {
        return Ok(source);
    }
    Err(HostError::new("Expected AudioSource"))
}

fn stop(device: &mut dyn AudioDevice, source: AudioSource) {
    match source {
        AudioSource::Sound(id) => device.stop_sound(id),
        AudioSource::Music(id) => device.music_stop(id),
    }
}

pub(super) fn parameter(method: &str, args: &[HostValue]) -> Option<SourceParameter> {
    use HostValue::{Bool, Number};
    Some(match (method, args) {
        ("setPriority", [Number(v)]) => SourceParameter::Priority(*v as f32),
        ("setMaxConcurrent", [Number(v)]) => SourceParameter::MaxConcurrent(*v as i32),
        ("setConcurrentGroup", [Number(v)]) => SourceParameter::ConcurrentGroup(*v as i32),
        ("setSingleInstance", [Bool(enabled)]) => SourceParameter::SingleInstance(*enabled),
        ("setMinConcurrentInterrupt", [Number(v)]) => {
            SourceParameter::MinInterrupt { seconds: *v as f32, fraction: None }
        }
        ("setMinConcurrentInterruptFraction", [Number(v), Number(fraction)]) => {
            SourceParameter::MinInterrupt { seconds: *v as f32, fraction: Some(*fraction as f32) }
        }
        _ => return None,
    })
}

pub(super) fn bus_call(
    device: &mut dyn AudioDevice,
    bus: AudioBus,
    method: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    use HostValue::{Bool, Number, Undefined};
    if let Some(param) = parameter(method, args) {
        device.source_parameter(PlaybackSource::Bus(bus), param);
        return Ok(Undefined);
    }
    let id = device.bus_id(bus);
    match (method, args) {
        ("playing", []) => return Ok(Bool(device.bus_valid(bus) && device.is_voice_playing(id))),
        ("valid", []) => return Ok(Bool(device.bus_valid(bus))),
        ("isLazy", []) => return Ok(Bool(false)),
        ("getLength", []) => return Ok(number(0)),
        ("countPlaying", []) => return Ok(number(device.bus_voice_count(bus) as i32)),
        ("play", []) => device.bus_play(bus),
        ("stop", []) => device.bus_stop(bus),
        ("dispose", []) => device.bus_dispose(bus),
        ("setVolume", [Number(volume)]) => device.voice_set_volume(id, *volume as f32),
        _ => return Err(HostError::new(format!("No matching AudioBus.{method} overload"))),
    }
    Ok(Undefined)
}

pub(super) fn audio_call(
    device: &mut dyn AudioDevice,
    method: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    use HostValue::{Bool, Number, Undefined};
    match (method, args) {
        ("initialized", []) => return Ok(Bool(device.initialized())),
        ("dispose", []) => device.dispose_audio(),
        ("isPlaying", [Number(id)]) => return Ok(Bool(device.is_voice_playing(*id as i32))),
        ("play", [HostValue::Object(handle), Number(v), Number(p), Number(pan), Bool(_)])
            if bus_handle(handle).is_some() => {
                return Ok(number(device.play_bus_source(
                    bus_handle(handle).unwrap(), *v as f32, *p as f32, *pan as f32,
                )));
            }
        ("play", [value, Number(v), Number(p), Number(pan), Bool(looping)]) => {
            return Ok(number(device.play_source(source(value)?, *v as f32, *p as f32, *pan as f32, *looping)));
        }
        ("countPlaying", [HostValue::Object(handle)]) if handle.class() == "arc.audio.AudioBus" => {
            return bus_call(device, bus_handle(handle).unwrap(), method, &[]);
        }
        ("countPlaying", [value]) => return Ok(number(device.count_playing(source(value)?) as i32)),
        ("countTotalPlaying", []) => return Ok(number(device.count_total_playing() as i32)),
        ("protect", [Number(id), Bool(protect)]) => device.protect_voice(*id as i32, *protect),
        ("stop", [Number(id)]) => device.stop_voice(*id as i32),
        ("stop", [HostValue::Object(handle)]) if handle.class() == "arc.audio.AudioBus" => {
            device.stop_bus_source(bus_handle(handle).unwrap());
        }
        ("stop", [value]) => stop(device, source(value)?),
        ("setPaused", [Number(id), Bool(paused)]) => device.voice_set_paused(*id as i32, *paused),
        ("setLooping", [Number(id), Bool(looping)]) => device.voice_set_looping(*id as i32, *looping),
        ("setPitch", [Number(id), Number(pitch)]) => device.set_pitch(*id as i32, *pitch as f32),
        ("setVolume", [Number(id), Number(volume)]) => device.voice_set_volume(*id as i32, *volume as f32),
        ("set", [Number(id), Number(pan), Number(volume)]) => {
            device.set_voice(*id as i32, *pan as f32, *volume as f32);
        }
        _ => return Err(HostError::new(format!("No matching Audio.{method} overload"))),
    }
    Ok(Undefined)
}

impl GameHost<'_> {
    pub(super) fn audio_source(
        &self,
        device: &mut dyn AudioDevice,
        source: AudioSource,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Undefined};
        if let Some(param) = parameter(name, args) {
            device.source_parameter(PlaybackSource::Audio(source), param);
            return Ok(Undefined);
        }
        match (name, args) {
            ("valid", []) => return Ok(Bool(device.source_valid(source))),
            ("isLazy", []) => return Ok(Bool(device.source_is_lazy(source))),
            ("getLength", []) => return Ok(number(device.source_length(source).map_err(io_error)?)),
            ("countPlaying", []) => return Ok(number(device.count_playing(source) as i32)),
            ("stop", []) => stop(device, source),
            ("dispose", []) => device.dispose_source(source),
            ("toString", []) => {
                let file = device.source_file(source).map(|(path, _)| path.to_string_lossy().replace('\\', "/"));
                return Ok(HostValue::String(match source {
                    AudioSource::Sound(_) => format!("Sound: {}", file.as_deref().unwrap_or("(uninitialized)")),
                    AudioSource::Music(_) => format!("SoloudMusic: {}", file.as_deref().unwrap_or("null")),
                }));
            }
            _ => return match source {
                AudioSource::Music(id) => music_call(device, id, name, args),
                AudioSource::Sound(id) => self.sound_call(device, id, name, args),
            },
        }
        Ok(Undefined)
    }

    fn sound_call(
        &self,
        device: &mut dyn AudioDevice,
        sound: SoundId,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, Object, Undefined};
        let assigned = device.sound_bus(sound);
        let invalid = || HostError::new(format!("No matching Sound.{name} overload"));
        let param = match (name, args) {
            ("calcPan", [Number(x), Number(y)]) => return Ok(number(device.calc_pan(sound, *x as f32, *y as f32))),
            ("calcVolume", [Number(x), Number(y)]) => return Ok(number(device.calc_volume(sound, *x as f32, *y as f32))),
            ("calcFalloff", [Number(x), Number(y)]) => return Ok(number(device.calc_falloff(sound, *x as f32, *y as f32))),
            ("at", _) => {
                let (x, y, rest) = match args {
                    [Number(x), Number(y), values @ ..] => (*x as f32, *y as f32, values),
                    [position, values @ ..] => {
                        let point = self.fx_position(position)?;
                        (point.x, point.y, values)
                    }
                    [] => return Err(invalid()),
                };
                let (pitch, volume, check, bus) = match rest {
                    [] => (1.0, 1.0, true, assigned),
                    [Number(p)] => (*p as f32, 1.0, true, assigned),
                    [Number(p), Number(v)] => (*p as f32, *v as f32, true, assigned),
                    [Number(p), Number(v), Bool(check)] => (*p as f32, *v as f32, *check, assigned),
                    [Number(p), Number(v), bus] => (*p as f32, *v as f32, true, bus_value(bus)?),
                    _ => return Err(invalid()),
                };
                let volume = volume * device.calc_volume(sound, x, y);
                if volume < 0.005 {
                    return Ok(number(-1));
                }
                let pan = device.calc_pan(sound, x, y);
                return Ok(number(device.play_sound_on_bus(sound, volume, pitch, pan, false, check, bus)));
            }
            ("play" | "loop", _) => {
                let looping = name == "loop";
                let (volume, pitch, pan, looping, check, bus) = match args {
                    [] => (if looping { 1.0 } else { device.audio_settings().sfx_volume }, 1.0, 0.0, looping, true, assigned),
                    [Number(v)] => (*v as f32, 1.0, 0.0, looping, true, assigned),
                    [bus @ (Object(_) | Null)] if !looping => (device.audio_settings().sfx_volume, 1.0, 0.0, false, true, bus_value(bus)?),
                    [Number(v), Number(p), Number(pan), extra @ ..] => {
                        let (looping, check, bus) = match extra {
                            [] => (looping, true, assigned),
                            [Bool(repeat)] if !looping => (*repeat, true, assigned),
                            [Bool(repeat), Bool(check)] if !looping => (*repeat, *check, assigned),
                            [Bool(repeat), Bool(check), bus] if !looping => (*repeat, *check, bus_value(bus)?),
                            _ => return Err(invalid()),
                        };
                        (*v as f32, *p as f32, *pan as f32, looping, check, bus)
                    }
                    _ => return Err(invalid()),
                };
                return Ok(number(device.play_sound_on_bus(sound, volume, pitch, pan, looping, check, bus)));
            }
            ("setBus", [bus]) => SoundParameter::Bus(bus_value(bus)?),
            ("setFalloffOffset", [Number(v)]) => SoundParameter::FalloffOffset(*v as f32),
            ("setMinInterval", [Number(v)]) => SoundParameter::MinInterval(*v as i64),
            _ => return Err(invalid()),
        };
        device.sound_parameter(sound, param);
        Ok(Undefined)
    }
}

fn music_call(
    device: &mut dyn AudioDevice,
    music: MusicId,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    use HostValue::{Bool, Number, Undefined};
    match (name, args) {
        ("play", []) => device.music_play(music),
        ("pause", [Bool(paused)]) => device.music_pause(music, *paused),
        ("isPlaying", []) => return Ok(Bool(device.music_is_playing(music))),
        ("isLooping", []) => return Ok(Bool(device.music_looping(music))),
        ("setLooping", [Bool(looping)]) => device.music_set_looping(music, *looping),
        ("getVolume", []) => return Ok(number(device.music_volume(music))),
        ("setVolume", [Number(volume)]) => device.music_set_volume(music, *volume as f32),
        ("set", [Number(pan), Number(volume)]) => device.music_set(music, *pan as f32, *volume as f32),
        ("getPosition", []) => return Ok(number(device.music_position(music))),
        ("setPosition", [Number(position)]) => device.music_seek(music, *position as f32).map_err(io_error)?,
        _ => return Err(HostError::new(format!("No matching Music.{name} overload"))),
    }
    Ok(Undefined)
}
