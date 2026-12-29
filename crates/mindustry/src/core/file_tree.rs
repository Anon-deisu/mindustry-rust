// Source: core/src/mindustry/core/FileTree.java
// Source: Arc/arc-core/src/arc/audio/RandomSound.java
use crate::{arc::math::Mathf, audio::SoundId};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
};

/// Resolve the default asset root from the executable location when a release
/// package contains the documented `assets/` sibling directory. Development
/// builds use the repository's `target/assets` staging directory.
pub fn default_assets_path() -> PathBuf {
    if let Ok(executable) = std::env::current_exe() {
        if let Some(directory) = executable.parent() {
            let bundled = directory.join("assets");
            if bundled.is_dir() {
                return bundled;
            }
            let development = directory.join("../assets");
            if development.is_dir() {
                return development;
            }
        }
    }
    PathBuf::from("target/assets")
}

#[derive(Debug)]
struct Sounds {
    paths: BTreeMap<String, String>,
    next_object: SoundId,
    random_names: HashMap<String, SoundId>,
    pending_groups: HashMap<SoundId, Vec<String>>,
    random_children: HashMap<SoundId, Vec<SoundId>>,
}

/// Internal assets with mod file overrides, as resolved by the original FileTree.
#[derive(Clone, Debug)]
pub struct FileTree {
    pub asset_root: Option<PathBuf>,
    files: Rc<RefCell<HashMap<String, PathBuf>>>,
    // Requests made during the content pass are decoded later by the desktop
    // asset manager. Tree handles share the same per-name Sound cache.
    sounds: Rc<RefCell<Sounds>>,
}
impl FileTree {
    pub fn new(asset_root: Option<PathBuf>) -> Self {
        Self {
            asset_root,
            files: Rc::default(),
            sounds: Rc::new(RefCell::new(Sounds {
                paths: BTreeMap::new(),
                // -1 and -2 are Sounds.none and Sounds.unset. Object IDs are
                // independent of the non-negative generated/network registry.
                next_object: -3,
                random_names: HashMap::new(),
                pending_groups: HashMap::new(),
                random_children: HashMap::new(),
            })),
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
    /// Audio Fi handles supplied to the script host remain inside the
    /// sound/music namespace, just like paths returned by getAudioPath.
    pub(crate) fn audio_file(&self, name: &str) -> Option<PathBuf> {
        let path = name.strip_prefix("sounds/").or_else(|| name.strip_prefix("music/"))?;
        if !sound_name(path) || !matches!(
            Path::new(path).extension().and_then(|s| s.to_str()),
            Some("ogg" | "mp3" | "wav" | "flac")
        ) {
            return None;
        }
        Some(self.resolve(name))
    }

    pub fn audio_path(&self, name: &str) -> Option<String> {
        if !sound_name(name) {
            return None;
        }
        ["ogg", "mp3"]
            .into_iter()
            .map(|extension| format!("{name}.{extension}"))
            .find(|path| self.get(path).exists())
    }

    /// FileTree.loadSound: look up only the requested sound, using OGG before
    /// MP3. The name is relative to sounds/, including any subdirectories.
    pub fn load_sound(&self, name: &str) -> Option<String> {
        if let Some(path) = self.sounds.borrow().paths.get(name) {
            return Some(path.clone());
        }
        if !sound_name(name) {
            return None;
        }
        let path = self.audio_path(&format!("sounds/{name}"))?;
        self.sounds
            .borrow_mut()
            .paths
            .insert(name.to_owned(), path.clone());
        Some(path)
    }

    /// ContentParser also looks up asset-manager keys before calling loadSound.
    /// Only generated files and previously requested mod assets are visible.
    pub(crate) fn loaded_sound_path(&self, name: &str) -> Option<String> {
        let relative = name.strip_prefix("sounds/")?;
        if !sound_name(relative) {
            return None;
        }
        let loaded = self.sounds.borrow();
        [
            format!("{name}.ogg"),
            format!("{name}.mp3"),
            name.to_owned(),
        ]
        .into_iter()
        .find(|key| {
            matches!(
                Path::new(key)
                    .extension()
                    .and_then(|extension| extension.to_str()),
                Some("ogg" | "mp3" | "wav" | "flac")
            ) && (loaded.paths.values().any(|path| path == key)
                || self
                    .asset_root
                    .as_ref()
                    .is_some_and(|root| root.join(key).is_file()))
        })
    }

    pub fn requested_sounds(&self) -> Vec<(String, String)> {
        self.sounds
            .borrow()
            .paths
            .iter()
            .map(|(name, path)| (name.clone(), path.clone()))
            .collect()
    }

    pub fn allocate_sound_object(&self) -> SoundId {
        let mut sounds = self.sounds.borrow_mut();
        let id = sounds.next_object;
        sounds.next_object -= 1;
        id
    }

    /// Each Sound[] declaration creates its own parent. The leading slash
    /// distinguishes its internal key from every relative FileTree asset.
    pub(crate) fn random_sound(&self, children: Vec<String>) -> String {
        let id = self.allocate_sound_object();
        let key = format!("/random-sound/{id}");
        let mut sounds = self.sounds.borrow_mut();
        sounds.random_names.insert(key.clone(), id);
        sounds.pending_groups.insert(id, children);
        key
    }

    pub fn random_sound_objects(&self, children: Vec<SoundId>) -> SoundId {
        let id = self.allocate_sound_object();
        let mut sounds = self.sounds.borrow_mut();
        sounds.random_names.insert(format!("/random-sound/{id}"), id);
        sounds.random_children.insert(id, children);
        id
    }

    pub fn random_sound_id(&self, name: &str) -> Option<SoundId> {
        self.sounds.borrow().random_names.get(name).copied()
    }

    pub fn is_random_sound(&self, sound: SoundId) -> bool {
        if sound >= -2 {
            return false;
        }
        let sounds = self.sounds.borrow();
        sounds.random_children.contains_key(&sound) || sounds.pending_groups.contains_key(&sound)
    }

    pub fn set_random_sound_children(&self, sound: SoundId, children: Vec<SoundId>) {
        *self.sounds.borrow_mut().random_children.get_mut(&sound).unwrap() = children;
    }

    pub fn random_sound_children(&self, sound: SoundId) -> Option<Vec<SoundId>> {
        self.sounds.borrow().random_children.get(&sound).cloned()
    }

    /// Freeze the original child object references before a map can replace
    /// their names. A later patch may reuse a name or protocol ID, never the
    /// Sound object that an already scheduled group points to.
    pub fn bind_random_sounds(&self, assets: &HashMap<String, SoundId>) {
        let mut sounds = self.sounds.borrow_mut();
        for (id, choices) in std::mem::take(&mut sounds.pending_groups) {
            let children = choices
                .iter()
                .map(|name| {
                    sounds
                        .random_names
                        .get(name)
                        .copied()
                        .unwrap_or_else(|| assets[name])
                })
                .collect();
            sounds.random_children.insert(id, children);
        }
    }

    /// RandomSound.play runs after Sound.at checks the parent's volume. The
    /// final child owns its own minInterval / lastVoice and playback state.
    pub fn sound_for_playback(
        &self,
        mut sound: SoundId,
        assets: &HashMap<String, SoundId>,
    ) -> SoundId {
        if sound >= -2 {
            return sound;
        }
        if self.sounds.borrow().pending_groups.contains_key(&sound) {
            self.bind_random_sounds(assets);
        }
        let sounds = self.sounds.borrow();
        while let Some(children) = sounds.random_children.get(&sound) {
            if children.is_empty() {
                return -1;
            }
            let index = Mathf::random_int_max(children.len() as i32 - 1) as usize;
            sound = children[index];
        }
        sound
    }
}

// Asset keys are slash-separated names below sounds/, not host paths.
fn sound_name(value: &str) -> bool {
    !value.contains(['\\', ':'])
        && value
            .split('/')
            .all(|part| !matches!(part, "" | "." | ".."))
}
