// Source: Arc/arc-core/src/arc/files/Fi.java
use std::path::{Path, is_separator};

/// Fi.nameWithoutExtension uses File.getName(), then removes the last dot
/// and its suffix. A leading dot counts, and "." and ".." are literal names.
pub fn name_without_extension(file: &Path) -> String {
    let path = file.as_os_str().to_string_lossy();
    #[cfg(windows)]
    let path = match path.as_bytes() {
        [b'a'..=b'z' | b'A'..=b'Z', b':', ..] => &path[2..],
        _ => path.as_ref(),
    };
    let name = path
        .trim_end_matches(is_separator)
        .rsplit(is_separator)
        .next()
        .unwrap();
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_owned()
}
