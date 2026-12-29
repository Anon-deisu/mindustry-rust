// Source: core/src/mindustry/mod/Mods.java (resolveRoot, loadMod)
// Source: Arc/arc-core/src/arc/files/ZipFi.java
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
};

/// A ZIP is materialized by its complete byte hash. FileTree and native streaming
/// audio retain the same persistent files for the lifetime of the loaded mod.
pub fn open_root(source: &Path, cache_directory: &Path) -> io::Result<PathBuf> {
    let source_is_directory = source.is_dir();
    let directory = if source_is_directory {
        source.to_owned()
    } else {
        let bytes = fs::read(source)?;
        let digest = Sha256::digest(&bytes);
        let hash: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let directory = cache_directory.join(hash);
        // Zip archives may be empty (or contain only directory entries). Materialize
        // the cache root before extracting so resolve_root can inspect it and return
        // the same invalid-mod result as a directory source.
        fs::create_dir_all(&directory)?;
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
    resolve_root_with_ds_store_cleanup(&directory, source_is_directory && cfg!(target_os = "macos"))
}

pub fn resolve_root(directory: &Path) -> io::Result<PathBuf> {
    resolve_root_with_ds_store_cleanup(directory, cfg!(target_os = "macos"))
}

fn resolve_root_with_ds_store_cleanup(
    directory: &Path,
    remove_ds_store: bool,
) -> io::Result<PathBuf> {
    if remove_ds_store {
        // Mods.resolveRoot ignores Fi.delete's result and lists the directory as it stands.
        let _ = fs::remove_file(directory.join(".DS_Store"));
    }
    let entries: Vec<_> = fs::read_dir(directory)?.collect::<io::Result<_>>()?;
    if entries.len() == 1 && entries[0].file_type()?.is_dir() {
        Ok(entries[0].path())
    } else {
        Ok(directory.to_owned())
    }
}

pub fn files_recursive(directory: &Path) -> io::Result<Vec<PathBuf>> {
    // Fi.findAll follows Fi.walk. Preserve traversal order for duplicate
    // filenames; Mods.loadContent sorts only by the file's own name.
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            files.extend(files_recursive(&entry.path())?);
        } else if entry.file_type()?.is_file() {
            files.push(entry.path());
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::{fs, resolve_root_with_ds_store_cleanup};

    #[test]
    fn mac_directory_root_ignores_ds_store_before_single_folder_resolution() {
        let directory =
            std::env::temp_dir().join(format!("mindustry-mod-{}", uuid::Uuid::new_v4()));
        let nested = directory.join("mod");
        fs::create_dir_all(&nested).unwrap();
        fs::write(directory.join(".DS_Store"), []).unwrap();

        assert_eq!(
            resolve_root_with_ds_store_cleanup(&directory, false).unwrap(),
            directory
        );
        assert_eq!(
            resolve_root_with_ds_store_cleanup(&directory, true).unwrap(),
            nested
        );
        assert!(!directory.join(".DS_Store").exists());
        fs::remove_dir(nested).unwrap();
        fs::remove_dir(directory).unwrap();
    }
}
