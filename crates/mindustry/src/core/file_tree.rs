// Source: core/src/mindustry/core/FileTree.java
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

/// Internal assets with mod file overrides, as resolved by the original FileTree.
pub struct FileTree {
    pub asset_root: Option<PathBuf>,
    files: HashMap<String, PathBuf>,
}
impl FileTree {
    pub fn new(asset_root: Option<PathBuf>) -> Self {
        Self {
            asset_root,
            files: HashMap::new(),
        }
    }
    pub fn add_file(&mut self, path: &str, file: impl Into<PathBuf>) {
        self.files.insert(path.replace('\\', "/"), file.into());
    }
    pub fn get(&self, path: &str) -> PathBuf {
        if let Some(file) = self
            .files
            .get(path)
            .or_else(|| self.files.get(&format!("/{path}")))
        {
            file.clone()
        } else if let Some(root) = &self.asset_root {
            root.join(path)
        } else {
            Path::new(path).to_owned()
        }
    }
    pub fn resolve(&self, path: &str) -> PathBuf {
        self.get(path)
    }
    pub fn clear(&mut self) {
        self.files.clear();
    }
    pub fn audio_path(&self, name: &str) -> Option<String> {
        ["ogg", "mp3"]
            .into_iter()
            .map(|extension| format!("{name}.{extension}"))
            .find(|path| self.get(path).exists())
    }
}
