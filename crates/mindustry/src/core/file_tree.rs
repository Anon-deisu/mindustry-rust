// Source: core/src/mindustry/core/FileTree.java
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    path::{Component, Path, PathBuf},
    rc::Rc,
};

/// Internal assets with mod file overrides, as resolved by the original FileTree.
#[derive(Clone, Debug)]
pub struct FileTree {
    pub asset_root: Option<PathBuf>,
    files: Rc<RefCell<HashMap<String, PathBuf>>>,
    // Requests made during the content pass are decoded later by the desktop
    // asset manager. Tree handles share the same per-name Sound cache.
    loaded_sounds: Rc<RefCell<BTreeMap<String, String>>>,
}
impl FileTree {
    pub fn new(asset_root: Option<PathBuf>) -> Self {
        Self {
            asset_root,
            files: Rc::default(),
            loaded_sounds: Rc::default(),
        }
    }
    pub fn add_file(&mut self, path: &str, file: impl Into<PathBuf>) {
        self.files
            .borrow_mut()
            .insert(path.replace('\\', "/"), file.into());
    }
    pub fn get(&self, path: &str) -> PathBuf {
        let files = self.files.borrow();
        if let Some(file) = files.get(path).or_else(|| files.get(&format!("/{path}"))) {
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
        self.files.borrow_mut().clear();
    }
    pub fn audio_path(&self, name: &str) -> Option<String> {
        ["ogg", "mp3"]
            .into_iter()
            .map(|extension| format!("{name}.{extension}"))
            .find(|path| self.get(path).exists())
    }

    /// FileTree.loadSound: look up only the requested sound, using OGG before
    /// MP3. The name is relative to sounds/, including any subdirectories.
    pub(crate) fn load_sound(&self, name: &str) -> Option<String> {
        if let Some(path) = self.loaded_sounds.borrow().get(name) {
            return Some(path.clone());
        }
        if !Path::new(name)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return None;
        }
        let path = self.audio_path(&format!("sounds/{name}"))?;
        self.loaded_sounds
            .borrow_mut()
            .insert(name.to_owned(), path.clone());
        Some(path)
    }

    /// ContentParser also looks up asset-manager keys before calling loadSound.
    /// Only generated files and previously requested mod assets are visible.
    pub(crate) fn loaded_sound_path(&self, name: &str) -> Option<String> {
        let relative = name.strip_prefix("sounds/")?;
        if !Path::new(relative)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        {
            return None;
        }
        let loaded = self.loaded_sounds.borrow();
        [format!("{name}.ogg"), format!("{name}.mp3"), name.to_owned()]
            .into_iter()
            .find(|key| {
                loaded.values().any(|path| path == key)
                    || self.asset_root.as_ref().is_some_and(|root| root.join(key).is_file())
            })
    }

    pub fn requested_sounds(&self) -> Vec<(String, String)> {
        self.loaded_sounds
            .borrow()
            .iter()
            .map(|(name, path)| (name.clone(), path.clone()))
            .collect()
    }
}
