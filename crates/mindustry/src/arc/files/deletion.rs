// Source: Arc/arc-core/src/arc/files/Fi.java (deleteDirectory, emptyDirectory)
use super::Fi;
use std::{fs, io, path::Path};

impl Fi {
    /// Deletes this directory and its descendants, returning whether the directory was removed.
    pub fn delete_directory(&self) -> io::Result<bool> {
        Ok(delete_directory(self.writable_path()?))
    }

    /// Deletes this directory's descendants, optionally retaining nested directories.
    pub fn empty_directory(&self, preserve_tree: bool) -> io::Result<()> {
        empty_directory(self.writable_path()?, preserve_tree);
        Ok(())
    }
}

fn delete_directory(path: &Path) -> bool {
    empty_directory(path, false);
    fs::remove_dir(path).is_ok()
}

fn empty_directory(path: &Path, preserve_tree: bool) {
    let Ok(children) = fs::read_dir(path) else {
        return;
    };

    for child in children.flatten() {
        let child = child.path();
        if child.is_dir() {
            if preserve_tree {
                empty_directory(&child, true);
            } else {
                delete_directory(&child);
            }
        } else {
            let _ = fs::remove_file(child);
        }
    }
}
