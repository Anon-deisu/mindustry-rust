// Source: core/src/mindustry/core/FileTree.java
use std::{collections::HashMap, ffi::OsStr, path::PathBuf};

/// Internal assets with mod file overrides, as resolved by the original FileTree.
pub struct FileTree {
    pub asset_root: Option<PathBuf>,
    files: HashMap<Vec<u16>, PathBuf>,
}
impl FileTree {
    pub fn new(asset_root: Option<PathBuf>) -> Self { Self { asset_root, files: HashMap::new() } }
    pub fn add_file(&mut self, path: &str, file: impl Into<PathBuf>) {
        self.add_file_utf16(&path.encode_utf16().collect::<Vec<_>>(), file);
    }
    pub fn add_file_utf16(&mut self, path: &[u16], file: impl Into<PathBuf>) {
        self.files.insert(path.iter().map(|&unit| if unit == b'\\' as u16 { b'/' as u16 } else { unit }).collect(), file.into());
    }
    pub fn get(&self, path: &str) -> PathBuf {
        self.get_utf16(&path.encode_utf16().collect::<Vec<_>>())
    }
    pub fn get_utf16(&self, path: &[u16]) -> PathBuf {
        let absolute = std::iter::once(b'/' as u16).chain(path.iter().copied()).collect::<Vec<_>>();
        if let Some(file) = self.files.get(path).or_else(|| self.files.get(absolute.as_slice())) {
            file.clone()
        } else if let Some(root) = &self.asset_root {
            root.join(path_from_utf16(path))
        } else {
            path_from_utf16(path)
        }
    }
    pub fn resolve(&self, path: &str) -> PathBuf { self.get(path) }
    pub fn resolve_utf16(&self, path: &[u16]) -> PathBuf { self.get_utf16(path) }
    pub fn clear(&mut self) { self.files.clear(); }
    pub fn audio_path(&self, name: &str) -> Option<String> {
        self.audio_path_utf16(&name.encode_utf16().collect::<Vec<_>>())
            .map(|path| String::from_utf16(&path).unwrap())
    }
    pub fn audio_path_utf16(&self, name: &[u16]) -> Option<Vec<u16>> {
        let ogg = name.iter().copied().chain(".ogg".encode_utf16()).collect::<Vec<_>>();
        let mp3 = name.iter().copied().chain(".mp3".encode_utf16()).collect::<Vec<_>>();
        let ogg_file = self.get_utf16(&ogg);
        let mp3_file = self.get_utf16(&mp3);
        if ogg_file.exists() { return Some(ogg); }
        if mp3_file.exists() { return Some(mp3); }
        eprintln!("Audio file not found: {} (.mp3 or .ogg)", path_from_utf16(name).display());
        None
    }
}

/// Java's Windows File implementation passes its UTF-16 path to the native API.
#[cfg(windows)]
pub fn path_from_utf16(value: &[u16]) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    std::ffi::OsString::from_wide(value).into()
}
#[cfg(windows)]
pub fn os_str_utf16(value: &OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    value.encode_wide().collect()
}

/// OpenJDK 17 JNU_GetStringPlatformChars delegates UTF-16 strings to
/// String.getBytes for the UTF-8 filesystem encoding: each malformed surrogate
/// is the encoder's original '?' byte, not the Unicode replacement character.
#[cfg(unix)]
pub fn path_from_utf16(value: &[u16]) -> PathBuf {
    use std::os::unix::ffi::OsStringExt;
    let mut bytes = Vec::new();
    for codepoint in char::decode_utf16(value.iter().copied()) {
        match codepoint {
            Ok(codepoint) => {
                let mut encoded = [0; 4];
                bytes.extend_from_slice(codepoint.encode_utf8(&mut encoded).as_bytes());
            }
            Err(_) => bytes.push(b'?'),
        }
    }
    std::ffi::OsString::from_vec(bytes).into()
}
#[cfg(unix)]
pub fn os_str_utf16(value: &OsStr) -> Vec<u16> {
    use std::os::unix::ffi::OsStrExt;
    String::from_utf8_lossy(value.as_bytes()).encode_utf16().collect()
}
