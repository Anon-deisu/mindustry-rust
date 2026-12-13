// Source: core/src/mindustry/mod/Mods.java (resolveRoot, loadMod)
// Source: Arc/arc-core/src/arc/files/ZipFi.java
use super::mods::ModMeta;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
};

/// A ZIP is materialized by its complete byte hash. FileTree and native streaming
/// audio retain the same persistent files for the lifetime of the loaded mod.
pub fn open_root(source: &Path, cache_directory: &Path) -> io::Result<PathBuf> {
    let directory = if source.is_dir() {
        #[cfg(target_os = "macos")]
        if source.join(".DS_Store").is_file() {
            fs::remove_file(source.join(".DS_Store"))?;
        }
        source.to_owned()
    } else {
        let bytes = fs::read(source)?;
        let digest = Sha256::digest(&bytes);
        let hash: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let directory = cache_directory.join(hash);
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)?;
            let relative = entry.enclosed_name().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("ZIP entry escapes mod root: {}", entry.name()),
                )
            })?;
            let target = directory.join(relative);
            if entry.is_dir() {
                fs::create_dir_all(&target)?;
            } else {
                fs::create_dir_all(target.parent().unwrap())?;
                io::copy(&mut entry, &mut fs::File::create(target)?)?;
            }
        }
        directory
    };
    resolve_root(&directory)
}

pub fn resolve_root(directory: &Path) -> io::Result<PathBuf> {
    let entries: Vec<_> = fs::read_dir(directory)?.collect::<io::Result<_>>()?;
    if entries.len() == 1 && entries[0].file_type()?.is_dir() {
        Ok(entries[0].path())
    } else {
        Ok(directory.to_owned())
    }
}

/// Mods.loadMod probes the declared or conventional class. A main name on
/// its own selects the path to probe. Only java=true forces a load attempt.
pub(super) fn java_entrypoint(
    source: &Path,
    root: &Path,
    meta: &ModMeta,
) -> io::Result<Option<String>> {
    let main = meta.main.clone().unwrap_or_else(|| {
        let camel = meta.name.as_ref().unwrap().replace(' ', "");
        format!("{}.{}Mod", camel.to_lowercase(), camel)
    });
    if meta.java {
        return Ok(Some(main));
    }
    let path = if cfg!(target_os = "android") {
        "classes.dex".to_owned()
    } else {
        format!("{}.class", main.replace('.', "/"))
    };
    let mut file = root.to_owned();
    let archive = !source.is_dir();
    for part in path.split('/').filter(|part| !part.is_empty()) {
        // ZipFi.child compares each component exactly, even on Windows.
        if archive {
            if !file.is_dir() {
                return Ok(None);
            }
            let mut found = false;
            for entry in fs::read_dir(&file)? {
                if entry?.file_name() == part {
                    found = true;
                    break;
                }
            }
            if !found {
                return Ok(None);
            }
        }
        file.push(part);
    }
    Ok(file.exists().then_some(main))
}

pub fn files_recursive(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            files.extend(files_recursive(&entry.path())?);
        } else if entry.file_type()?.is_file() {
            files.push(entry.path());
        }
    }
    files.sort();
    Ok(files)
}
