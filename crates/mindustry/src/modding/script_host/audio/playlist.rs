// Source: Arc/arc-core/src/arc/struct/Seq.java
// Source: core/src/mindustry/audio/SoundControl.java (ambientMusic/darkMusic/bossMusic)
use super::{HostError, HostHandle, HostReference, HostValue, MusicId, MusicPlaylist, music, music_id};
use crate::audio::{AudioDevice, SoundControl};
use std::{cell::RefCell, rc::Rc};

pub(super) fn handle(list: &MusicPlaylist) -> HostValue {
    HostHandle::new("arc.struct.Seq", format!("audio:playlist:{:p}", Rc::as_ptr(list)))
        .retaining(HostReference::Playlist(list.clone()))
}

fn tracks(values: &[HostValue]) -> Result<Vec<MusicId>, HostError> {
    values.iter().map(music_id).collect()
}

pub(super) fn assigned(value: &HostValue) -> Result<MusicPlaylist, HostError> {
    match value {
        HostValue::Array(values) => Ok(Rc::new(RefCell::new(tracks(values)?))),
        HostValue::Object(HostHandle { reference: Some(HostReference::Playlist(list)), .. }) => Ok(list.clone()),
        _ => Err(HostError::new("Expected a music Seq")),
    }
}

pub(super) fn call(
    audio: &mut dyn AudioDevice,
    list: &MusicPlaylist,
    object: &HostHandle,
    method: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    use HostValue::{Array, Bool, Null, Number, Object, Undefined};
    let mut entries = list.borrow_mut();
    let n = entries.len();
    let index = |i: f64, end: usize| {
        let i = i as i32;
        if i < 0 || i as usize >= end {
            Err(HostError::new(format!("Seq index {i} out of bounds")))
        } else {
            Ok(i as usize)
        }
    };
    let empty = || HostError::new("Array is empty.");
    Ok(match (method, args) {
        ("get", [Number(i)]) => music(entries[index(*i, n)?]),
        ("first", []) => music(*entries.first().ok_or_else(empty)?),
        ("peek", []) => music(*entries.last().ok_or_else(empty)?),
        ("pop", []) => music(entries.pop().ok_or_else(empty)?),
        ("isEmpty", []) => Bool(n == 0),
        ("any", []) => Bool(n != 0),
        ("toArray", _) => Array(entries.iter().copied().map(music).collect()),
        ("addUnique", [item]) => {
            let item = music_id(item)?;
            let add = !entries.contains(&item);
            if add {
                entries.push(item);
            }
            Bool(add)
        }
        ("add" | "addAll", [Array(values)]) => {
            entries.extend(tracks(values)?);
            Object(object.clone())
        }
        ("addAll", [Array(values), Number(start), Number(count)]) => {
            let start = index(*start, values.len() + 1)?;
            let count = index(*count, values.len() - start + 1)?;
            entries.extend(tracks(&values[start..start + count])?);
            Object(object.clone())
        }
        ("add" | "addAll", values) => {
            entries.extend(tracks(values)?);
            Object(object.clone())
        }
        ("set", [Array(values)]) => {
            *entries = tracks(values)?;
            Undefined
        }
        ("set", [Number(i), item]) => {
            entries[index(*i, n)?] = music_id(item)?;
            Undefined
        }
        ("insert", [Number(i), item]) => {
            entries.insert(index(*i, n + 1)?, music_id(item)?);
            Undefined
        }
        ("swap", [Number(a), Number(b)]) => {
            entries.swap(index(*a, n)?, index(*b, n)?);
            Undefined
        }
        ("remove", [Number(i)]) => music(entries.remove(index(*i, n)?)),
        ("remove", [item] | [item, Bool(_)]) => {
            let item = music_id(item)?;
            let found = entries.iter().position(|&id| id == item);
            if let Some(i) = found {
                entries.remove(i);
            }
            Bool(found.is_some())
        }
        ("removeRange", [Number(start), Number(end)]) if start <= end => {
            entries.drain(index(*start, n)?..=index(*end, n)?);
            Undefined
        }
        ("truncate", [Number(size)]) if *size >= 0.0 => {
            entries.truncate(*size as usize);
            Undefined
        }
        ("clear", []) => {
            entries.clear();
            Object(object.clone())
        }
        ("reverse", []) => {
            entries.reverse();
            Object(object.clone())
        }
        ("shuffle", []) => {
            for i in (0..n).rev() {
                entries.swap(i, audio.random_index(i + 1));
            }
            Object(object.clone())
        }
        ("random", [] | [Null]) => {
            SoundControl::random_except(audio, &entries, None).map_or(Null, music)
        }
        ("random", [exclude]) => {
            SoundControl::random_except(audio, &entries, Some(music_id(exclude)?)).map_or(Null, music)
        }
        _ => return Err(HostError::new(format!("No matching Seq.{method} overload"))),
    })
}
