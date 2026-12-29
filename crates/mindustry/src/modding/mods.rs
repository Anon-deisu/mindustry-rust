// Source: core/src/mindustry/mod/Mods.java
use crate::{
    arc::settings::{SettingValue, Settings},
    arc::structs::ObjectMap,
    core::{FileTree, Version},
    ctype::{ContentKey, ContentType},
    entities::{CombatWorld, UnitWorld},
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Arc Json converts scalar values when the destination field is a String.
pub(super) fn optional_string<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        None => Ok(None),
        Some(serde_json::Value::String(value)) => Ok(Some(value)),
        Some(serde_json::Value::Number(value)) => Ok(Some(value.to_string())),
        Some(serde_json::Value::Bool(value)) => Ok(Some(value.to_string())),
        Some(_) => Err(serde::de::Error::custom("expected a scalar string value")),
    }
}

pub const META_FILES: [&str; 4] = ["mod.json", "mod.hjson", "plugin.json", "plugin.hjson"];
pub const MAX_MOD_SUBTITLE_LENGTH: usize = 40;
pub const BLACKLISTED_MODS: &[&str] = &[
    "ui-lib",
    "braindustry",
    "schema",
    "scheme-size:1.0.5",
    "scheme-size:1.0.4",
    "scheme-size:1.0.3",
    "scheme-size:1.0.1",
    "scheme-size:1.0.0",
    "scheme-size:1.1.0",
    "scheme-size:1.0.4.1",
    "patch-editor:1.10.1",
    "patch-editor:1.10.0",
    "patch-editor:1.9.5",
    "patch-editor:1.9.4",
    "patch-editor:1.9.3",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModMeta {
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub name: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub internal_name: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub min_game_version: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub display_name: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub author: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub description: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub subtitle: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub version: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub main: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub repo: Option<String>,
    pub dependencies: Vec<String>,
    pub soft_dependencies: Vec<String>,
    pub hidden: bool,
    pub java: bool,
    pub ios_compatible: bool,
    pub texturescale: f32,
    pub pregenerated: bool,
    pub content_order: Option<Vec<String>>,
    pub legacy_compatible: bool,
}

impl Default for ModMeta {
    fn default() -> Self {
        Self {
            name: None,
            internal_name: None,
            min_game_version: Some("0".into()),
            display_name: None,
            author: None,
            description: None,
            subtitle: None,
            version: None,
            main: None,
            repo: None,
            dependencies: Vec::new(),
            soft_dependencies: Vec::new(),
            hidden: false,
            java: false,
            ios_compatible: false,
            texturescale: 1.0,
            pregenerated: false,
            content_order: None,
            legacy_compatible: false,
        }
    }
}

impl ModMeta {
    pub fn is_blacklisted(&self) -> bool {
        let name = self.name.as_deref().unwrap_or("null");
        BLACKLISTED_MODS.contains(&name)
            || BLACKLISTED_MODS
                .contains(&format!("{name}:{}", self.version.as_deref().unwrap_or("null")).as_str())
    }

    pub fn short_description(&self) -> String {
        let text = match self.subtitle.as_deref() {
            Some(subtitle) => subtitle,
            None => match self.description.as_deref() {
                Some(description)
                    if description.encode_utf16().count() <= MAX_MOD_SUBTITLE_LENGTH =>
                {
                    description
                }
                _ => "",
            },
        };
        let utf16: Vec<u16> = text.encode_utf16().collect();
        if utf16.len() <= MAX_MOD_SUBTITLE_LENGTH {
            text.to_owned()
        } else {
            format!(
                "{}...",
                String::from_utf16_lossy(&utf16[..MAX_MOD_SUBTITLE_LENGTH])
            )
        }
    }

    pub fn cleanup(&mut self) {
        self.cleanup_with(crate::arc::util::strings::strip_colors);
    }

    /// Allows a registry-specific Arc color-markup operation.
    pub fn cleanup_with(&mut self, strip_colors: impl Fn(&str) -> String) {
        self.name = self.name.as_deref().map(&strip_colors);
        self.display_name = self.display_name.as_deref().map(&strip_colors);
        if self.display_name.is_none() {
            self.display_name = self.name.clone();
        }
        if self.version.is_none() {
            self.version = Some("0".into());
        }
        self.author = self.author.as_deref().map(&strip_colors);
        self.description = self.description.as_deref().map(&strip_colors);
        self.subtitle = self
            .subtitle
            .as_deref()
            .map(|text| strip_colors(text).replace('\n', ""));
        self.internal_name = self
            .name
            .as_deref()
            .map(|name| name.to_lowercase().replace(' ', "-"));
    }

    pub fn min_major(&self) -> i32 {
        let version = self.min_game_version.as_deref().unwrap_or("0");
        version
            .split('.')
            .next()
            .unwrap()
            .parse::<i32>()
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ModState {
    Enabled,
    ContentErrors,
    MissingDependencies,
    IncompleteDependencies,
    CircularDependencies,
    Unsupported,
    Disabled,
}

#[derive(Debug, Clone)]
pub struct ModDependency {
    pub name: String,
    pub required: bool,
}

#[derive(Default)]
struct ModResolutionContext {
    visited: HashSet<String>,
    ordered: Vec<String>,
    invalid: ObjectMap<String, ModState>,
}

impl ModResolutionContext {
    fn resolve(
        &mut self,
        element: &String,
        dependencies: &ObjectMap<String, Vec<ModDependency>>,
        enabled: &impl Fn(&str) -> bool,
    ) -> bool {
        self.visited.insert(element.clone());
        for dependency in dependencies.get(element).unwrap() {
            if self.visited.contains(&dependency.name) && !self.ordered.contains(&dependency.name) {
                self.invalid
                    .put(dependency.name.clone(), ModState::CircularDependencies);
                return false;
            } else if dependencies.contains_key(&dependency.name) {
                if ((!self.ordered.contains(&dependency.name)
                    && !self.resolve(&dependency.name, dependencies, enabled))
                    || !enabled(&dependency.name))
                    && dependency.required
                {
                    self.invalid
                        .put(element.clone(), ModState::IncompleteDependencies);
                    return false;
                }
            } else if dependency.required {
                self.invalid
                    .put(element.clone(), ModState::MissingDependencies);
                return false;
            }
        }
        if !self.ordered.contains(element) {
            self.ordered.push(element.clone());
        }
        true
    }
}

/// Dependencies precede their dependants. `enabled` reads `mod-{name}-enabled`.
pub fn resolve_dependencies(
    metas: &[ModMeta],
    enabled: impl Fn(&str) -> bool,
) -> Vec<(String, ModState)> {
    let mut context = ModResolutionContext::default();
    // Independent mods receive content IDs in Arc's backing-table order,
    // not in the order in which their files were discovered.
    let mut graph = ObjectMap::new();
    for meta in metas {
        let name = meta
            .internal_name
            .as_ref()
            .expect("ModMeta.cleanup must run before dependency resolution");
        let dependencies = meta
            .dependencies
            .iter()
            .map(|name| ModDependency {
                name: name.clone(),
                required: true,
            })
            .chain(meta.soft_dependencies.iter().map(|name| ModDependency {
                name: name.clone(),
                required: false,
            }))
            .collect();
        graph.put(name.clone(), dependencies);
    }
    for name in graph.keys() {
        if context.ordered.contains(name) {
            continue;
        }
        context.resolve(name, &graph, &enabled);
        context.visited.clear();
    }
    let mut result: Vec<_> = context
        .ordered
        .into_iter()
        .map(|name| (name, ModState::Enabled))
        .collect();
    // context.invalid is declared as ObjectMap, so putAll(ObjectMap) also
    // visits backing slots even though the instance is an OrderedMap.
    for (name, state) in &context.invalid {
        let state = *state.unwrap();
        if let Some(entry) = result.iter_mut().find(|entry| entry.0 == *name) {
            entry.1 = state;
        } else {
            result.push((name.clone(), state));
        }
    }
    result
}

#[derive(Debug, Clone)]
pub struct ModContentError {
    pub file: PathBuf,
    pub content: Option<ContentKey>,
    pub message: String,
}

/// `root` is the resolved directory, including persistent ZIP materialization.
#[derive(Debug, Clone)]
pub struct LoadedMod {
    pub file: PathBuf,
    pub root: PathBuf,
    pub name: String,
    pub meta: ModMeta,
    pub state: ModState,
    /// The original mapped Seq retains null slots for unavailable dependencies.
    pub dependencies: Vec<Option<String>>,
    pub soft_dependencies: Vec<Option<String>>,
    pub missing_dependencies: Vec<String>,
    pub missing_soft_dependencies: Vec<String>,
    pub errored_content: Vec<ModContentError>,
    pub java_entrypoint: Option<String>,
    pub workshop_id: Option<String>,
}

impl LoadedMod {
    pub fn enabled(&self) -> bool {
        matches!(self.state, ModState::Enabled | ModState::ContentErrors)
    }
    pub fn is_java(&self) -> bool {
        self.meta.java || self.meta.main.is_some() || self.java_entrypoint.is_some()
    }
    pub fn should_be_enabled(&self, settings: &Settings) -> bool {
        settings.get_bool_or(&format!("mod-{}-enabled", self.name), true)
    }
    pub fn failed(&self, settings: &Settings) -> bool {
        settings.get_bool_or(&format!("mod-{}-failed", self.name), false)
    }
    pub fn is_outdated(&self) -> bool {
        self.meta.min_major() < if self.is_java() { 154 } else { 136 }
            && !self.meta.legacy_compatible
    }
    pub fn is_supported(&self, version: &Version, headless: bool) -> bool {
        headless
            || (!self.is_outdated()
                && !self.meta.is_blacklisted()
                && version.is_at_least(self.meta.min_game_version.as_deref()))
    }
    pub fn has_content_errors(&self) -> bool {
        !self.errored_content.is_empty()
    }
    pub fn has_unmet_dependencies(&self) -> bool {
        !self.missing_dependencies.is_empty()
    }
    pub fn repo<'a>(&'a self, settings: &'a Settings) -> Option<&'a str> {
        match settings.get(&format!("mod-{}-repo", self.name)) {
            Some(SettingValue::String(repo)) => Some(repo),
            _ => self.meta.repo.as_deref(),
        }
    }
    pub fn set_repo(&self, settings: &mut Settings, repo: String) {
        settings.put(
            format!("mod-{}-repo", self.name),
            SettingValue::String(repo),
        );
    }
    pub fn main_script(&self) -> io::Result<Option<PathBuf>> {
        let directory = self.root.join("scripts");
        if !directory.is_dir() {
            return Ok(None);
        }
        let mut scripts: Vec<_> = super::mod_source::files_recursive(&directory)?
            .into_iter()
            .filter(|path| extension(path, "js"))
            .collect();
        let main = if scripts.len() == 1 {
            scripts.remove(0)
        } else {
            directory.join("main.js")
        };
        if main.is_file() {
            Ok(Some(main))
        } else {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("No main.js found for mod {}", self.name),
            ))
        }
    }
}

#[derive(Debug)]
pub struct ModLoadFailure {
    pub file: PathBuf,
    pub message: String,
}

#[derive(Default, Debug)]
pub struct ModLoadReport {
    pub failures: Vec<ModLoadFailure>,
    pub warnings: Vec<String>,
}

pub struct ModLoadOptions<'a> {
    pub version: &'a Version,
    pub headless: bool,
    pub failed_to_launch: bool,
    pub skip_mod_code: bool,
    pub workshop_files: &'a [PathBuf],
}

#[derive(Debug, Clone)]
pub struct ContentLoadRun {
    pub mod_name: String,
    pub content_type: ContentType,
    pub file: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModDependencyEntry {
    pub name: String,
    pub display_name: String,
    pub missing_required: Vec<String>,
    pub missing_soft: Vec<String>,
}

impl ModDependencyEntry {
    fn from_loaded(loaded: &LoadedMod) -> Self {
        Self {
            name: loaded.name.clone(),
            display_name: loaded.meta.display_name.as_ref().unwrap().clone(),
            missing_required: loaded.missing_dependencies.clone(),
            missing_soft: loaded.missing_soft_dependencies.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModReloadPlan {
    Exit,
    Dependencies {
        entries: Vec<ModDependencyEntry>,
        soft: bool,
    },
}

pub struct Mods {
    pub directory: PathBuf,
    pub cache_directory: PathBuf,
    pub mods: Vec<LoadedMod>,
    pub(super) java: super::java_mod::JavaMods,
    pub bundles: HashMap<String, Vec<PathBuf>>,
    research: Vec<super::content_research::PendingResearch>,
    pending_initialization: Vec<(ContentLoadRun, super::data_patcher::PatchTarget)>,
    // A name identifies the currently installed LoadedMod in this owner. Reinstall
    // removes the previous entry before appending the replacement, preserving the
    // original newImports order rather than the separately sorted mods list.
    new_imports: Vec<String>,
    requires_reload: bool,
    /// Mirrors Vars.skipModCode for script loading.
    skip_mod_code: bool,
    headless: bool,
    file_tree: FileTree,
}

impl Mods {
    pub fn new(directory: PathBuf, cache_directory: PathBuf) -> Self {
        Self {
            directory,
            cache_directory,
            mods: Vec::new(),
            java: super::java_mod::JavaMods::new(),
            bundles: HashMap::new(),
            research: Vec::new(),
            pending_initialization: Vec::new(),
            new_imports: Vec::new(),
            requires_reload: false,
            skip_mod_code: false,
            headless: false,
            file_tree: FileTree::new(None),
        }
    }
    pub fn get_mod(&self, name: &str) -> Option<&LoadedMod> {
        self.mods.iter().find(|loaded| loaded.name == name)
    }
    pub fn locate_mod(&self, name: &str) -> Option<&LoadedMod> {
        self.mods
            .iter()
            .find(|loaded| loaded.enabled() && loaded.name == name)
    }
    pub fn config_folder(&self, name: &str) -> io::Result<PathBuf> {
        let loaded = self.get_mod(name).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "Mod is not loaded yet (or missing)!",
            )
        })?;
        let folder = self.directory.join(loaded.meta.name.as_ref().unwrap());
        fs::create_dir_all(&folder)?;
        Ok(folder)
    }
    pub fn config(&self, name: &str) -> io::Result<PathBuf> {
        Ok(self.config_folder(name)?.join("config.json"))
    }
    pub fn requires_reload(&self) -> bool {
        self.requires_reload
    }
    pub fn skip_mod_code(&self) -> bool {
        self.skip_mod_code
    }
    /// Mods.reload: refresh precisely the newly imported objects, retain the
    /// original softDependencies predicate, then hand the actual prompt to UI.
    pub fn prepare_reload(&mut self) -> ModReloadPlan {
        let available: HashSet<_> = self
            .mods
            .iter()
            .filter(|loaded| loaded.enabled())
            .map(|loaded| loaded.name.clone())
            .collect();
        for name in &self.new_imports {
            let loaded = self
                .mods
                .iter_mut()
                .find(|loaded| loaded.name == *name)
                .unwrap();
            Self::update_loaded_dependencies(loaded, &available);
        }
        let mods = &self.mods;
        self.new_imports.retain(|name| {
            let loaded = mods.iter().find(|loaded| loaded.name == *name).unwrap();
            !(loaded.missing_dependencies.is_empty() && loaded.soft_dependencies.is_empty())
        });
        if self.new_imports.is_empty() {
            ModReloadPlan::Exit
        } else {
            let loaded: Vec<_> = self
                .new_imports
                .iter()
                .map(|name| self.get_mod(name).unwrap())
                .collect();
            ModReloadPlan::Dependencies {
                soft: loaded
                    .iter()
                    .any(|loaded| !loaded.soft_dependencies.is_empty()),
                entries: loaded
                    .into_iter()
                    .map(ModDependencyEntry::from_loaded)
                    .collect(),
            }
        }
    }
    /// Mods.checkWarnings uses the stored enable preference, not the current
    /// dependency-resolved ModState. Missing dependencies may have disabled it.
    pub fn missing_dependency_prompt(&self, settings: &Settings) -> Option<ModReloadPlan> {
        let entries: Vec<_> = self
            .mods
            .iter()
            .filter(|loaded| loaded.should_be_enabled(settings) && loaded.has_unmet_dependencies())
            .map(ModDependencyEntry::from_loaded)
            .collect();
        if entries.is_empty() {
            None
        } else {
            Some(ModReloadPlan::Dependencies {
                entries,
                soft: false,
            })
        }
    }
    /// Browser dependency callbacks report matching catalog entries scheduled
    /// for import, not invented successful downloads.
    pub fn dependency_import_scheduled(&mut self, any: bool) {
        self.requires_reload |= any;
    }
    pub fn has_content_errors(&self) -> bool {
        self.mods.iter().any(LoadedMod::has_content_errors)
    }
    pub fn has_scripts(&self) -> bool {
        self.mods
            .iter()
            .any(|loaded| loaded.enabled() && loaded.root.join("scripts").is_dir())
    }
    pub fn mod_strings(&self) -> Vec<String> {
        // Mods.getModStrings projects the current list; the ':' in a formatted
        // entry would change the order of prefix names such as "a" and "a-b".
        self.mods
            .iter()
            .filter(|loaded| loaded.enabled() && !loaded.meta.hidden)
            .map(|loaded| {
                format!(
                    "{}:{}",
                    loaded.name,
                    loaded.meta.version.as_deref().unwrap_or("0")
                )
            })
            .collect()
    }
    fn sort_mods(&mut self) {
        self.mods.sort_by(|a, b| {
            a.state
                .cmp(&b.state)
                .then_with(|| a.name.encode_utf16().cmp(b.name.encode_utf16()))
        });
    }
    pub fn set_enabled(
        &mut self,
        name: &str,
        enabled: bool,
        settings: &mut Settings,
    ) -> Result<(), String> {
        let loaded = self
            .mods
            .iter_mut()
            .find(|loaded| loaded.name == name)
            .ok_or_else(|| format!("Unknown mod '{name}'"))?;
        if loaded.enabled() == enabled {
            return Ok(());
        }
        settings.put(format!("mod-{name}-enabled"), SettingValue::Bool(enabled));
        settings.put(format!("mod-{name}-failed"), SettingValue::Bool(false));
        loaded.state = if enabled {
            ModState::Enabled
        } else {
            ModState::Disabled
        };
        self.requires_reload = true;
        self.update_dependencies();
        self.sort_mods();
        Ok(())
    }
    fn update_dependencies(&mut self) {
        let available: HashSet<_> = self
            .mods
            .iter()
            .filter(|loaded| loaded.enabled())
            .map(|loaded| loaded.name.clone())
            .collect();
        for loaded in &mut self.mods {
            Self::update_loaded_dependencies(loaded, &available);
        }
    }
    fn update_loaded_dependencies(loaded: &mut LoadedMod, available: &HashSet<String>) {
        loaded.dependencies = loaded
            .meta
            .dependencies
            .iter()
            .map(|name| available.contains(name).then(|| name.clone()))
            .collect();
        loaded.soft_dependencies = loaded
            .meta
            .soft_dependencies
            .iter()
            .map(|name| available.contains(name).then(|| name.clone()))
            .collect();
        loaded.missing_dependencies = loaded
            .meta
            .dependencies
            .iter()
            .zip(&loaded.dependencies)
            .filter(|(_, resolved)| resolved.is_none())
            .map(|(name, _)| name.clone())
            .collect();
        loaded.missing_soft_dependencies = loaded
            .meta
            .soft_dependencies
            .iter()
            .zip(&loaded.soft_dependencies)
            .filter(|(_, resolved)| resolved.is_none())
            .map(|(name, _)| name.clone())
            .collect();
    }
    pub fn incompatibility(&self, remote: &mut Vec<String>) -> Vec<String> {
        let mut local = self.mod_strings();
        local.retain(|name| {
            if let Some(index) = remote.iter().position(|other| other == name) {
                remote.remove(index);
                false
            } else {
                true
            }
        });
        local
    }
    /// External imports are archives; directory mods are discovered by load().
    pub fn import_mod(
        &mut self,
        file: &Path,
        force_enable: bool,
        settings: &mut Settings,
    ) -> Result<String, String> {
        if file.is_dir() {
            return Err("Importing mod folders is not supported".into());
        }
        fs::create_dir_all(&self.directory).map_err(|e| e.to_string())?;
        let base = file
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .replace([':', ' '], "_");
        let mut destination = self.directory.join(format!("{base}.zip"));
        let mut count = 1;
        while destination.exists() {
            destination = self.directory.join(format!("{base}{count}.zip"));
            count += 1;
        }
        let mut source = fs::File::open(file).map_err(|e| e.to_string())?;
        let mut archive = fs::File::create_new(&destination).map_err(|e| e.to_string())?;
        let loaded = (|| -> Result<LoadedMod, String> {
            io::copy(&mut source, &mut archive).map_err(|e| e.to_string())?;
            drop(archive);
            drop(source);
            let mut loaded = self
                .read_mod(&destination)?
                .ok_or("Invalid file: No mod.json found.")?;
            if let Some(other) = self.get_mod(&loaded.name) {
                if other.workshop_id.is_some() {
                    return Err(format!(
                        "A Workshop mod with the name '{}' is already imported.",
                        loaded.name
                    ));
                }
                self.remove_mod(&loaded.name)?;
            }
            self.java
                .load(
                    &mut loaded,
                    &self.directory,
                    settings,
                    self.headless,
                    self.skip_mod_code,
                )
                .map_err(|error| error.to_string())?;
            Ok(loaded)
        })()
        .inspect_err(|_| {
            // As in Mods.importMod, only remove the newly copied archive.
            let _ = fs::remove_file(&destination);
        })?;
        let name = loaded.name.clone();
        settings.put(format!("mod-{name}-failed"), SettingValue::Bool(false));
        if force_enable {
            settings.put(format!("mod-{name}-enabled"), SettingValue::Bool(true));
        }
        self.mods.push(loaded);
        self.new_imports.push(name.clone());
        self.requires_reload = true;
        self.sort_mods();
        Ok(name)
    }
    pub fn remove_mod(&mut self, name: &str) -> Result<(), String> {
        let index = self
            .mods
            .iter()
            .position(|loaded| loaded.name == name)
            .ok_or_else(|| format!("Unknown mod '{name}'"))?;
        let loaded = &self.mods[index];
        if loaded.workshop_id.is_some() {
            return Err("Workshop mods must be unsubscribed through the Workshop provider".into());
        }
        let directory = fs::canonicalize(&self.directory).map_err(|e| e.to_string())?;
        let file = fs::canonicalize(&loaded.file).map_err(|e| e.to_string())?;
        if !file.starts_with(&directory) || file == directory {
            return Err("Mod source is not inside the mod directory".into());
        }
        self.java.unload(name).map_err(|error| error.to_string())?;
        if file.is_dir() {
            fs::remove_dir_all(file).map_err(|e| e.to_string())?;
        } else {
            fs::remove_file(file).map_err(|e| e.to_string())?;
        }
        if loaded.state != ModState::Disabled {
            self.requires_reload = true;
        }
        self.mods.remove(index);
        self.new_imports.retain(|imported| imported != name);
        Ok(())
    }
    pub fn find_meta(root: &Path) -> Result<Option<ModMeta>, String> {
        for name in META_FILES {
            let file = root.join(name);
            if file.is_file() {
                let json = crate::io::json_reader::parse_hjson(
                    &fs::read_to_string(&file).map_err(|e| e.to_string())?,
                )
                .map_err(|e| format!("{}: {e}", file.display()))?;
                let mut meta: ModMeta =
                    serde_json::from_value(json).map_err(|e| format!("{}: {e}", file.display()))?;
                meta.cleanup();
                return Ok(Some(meta));
            }
        }
        Ok(None)
    }
    fn read_mod(&self, file: &Path) -> Result<Option<LoadedMod>, String> {
        let root =
            super::mod_source::open_root(file, &self.cache_directory).map_err(|e| e.to_string())?;
        let Some(mut meta) = Self::find_meta(&root)? else {
            return Ok(None);
        };
        let name = meta
            .internal_name
            .clone()
            .ok_or("Mod metadata has no name")?;
        let camel = meta.name.as_ref().unwrap().replace(' ', "");
        let main = meta
            .main
            .clone()
            .unwrap_or_else(|| format!("{}.{}Mod", camel.to_lowercase(), camel));
        let java_entrypoint = (meta.java
            || root
                .join(format!("{}.class", main.replace('.', "/")))
                .is_file())
        .then_some(main);
        if let Some(version) = &mut meta.version
            && let Some(line) = version.find('\n')
        {
            version.truncate(line);
        }
        Ok(Some(LoadedMod {
            file: file.to_owned(),
            root,
            name,
            meta,
            state: ModState::Enabled,
            dependencies: Vec::new(),
            soft_dependencies: Vec::new(),
            missing_dependencies: Vec::new(),
            missing_soft_dependencies: Vec::new(),
            errored_content: Vec::new(),
            java_entrypoint,
            workshop_id: None,
        }))
    }
    /// Discovery reports individual malformed mods; none of their errors are discarded.
    pub fn load(
        &mut self,
        settings: &mut Settings,
        options: &ModLoadOptions<'_>,
    ) -> io::Result<ModLoadReport> {
        self.skip_mod_code = options.skip_mod_code;
        self.headless = options.headless;
        self.file_tree = FileTree::new(None);
        fs::create_dir_all(&self.directory)?;
        let mut report = ModLoadReport::default();
        let mut candidates = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let file = entry?.path();
            if extension(&file, "jar") || extension(&file, "zip") || file.is_dir() {
                candidates.push(file);
            }
        }
        // Mods.load visits Fi.list() in filesystem order, then Workshop subscriptions.
        candidates.extend_from_slice(options.workshop_files);
        let skip_loading =
            options.failed_to_launch && settings.get_bool_or("modcrashdisable", true);
        self.java.begin_load(options.version, options.failed_to_launch)?;
        self.mods.clear();
        self.new_imports.clear();
        self.research.clear();
        self.pending_initialization.clear();
        let mut metas = Vec::new();
        let mut by_name = HashMap::new();
        for file in candidates {
            match self.read_mod(&file) {
                Ok(Some(mut loaded)) => {
                    if options.workshop_files.contains(&file) {
                        loaded.workshop_id =
                            Some(file.file_name().unwrap().to_string_lossy().into_owned());
                    }
                    // Both the dependency table and the source mapping use the
                    // last candidate with this internal name.
                    metas.push(loaded.meta.clone());
                    by_name.insert(loaded.name.clone(), loaded);
                }
                Ok(None) if file.is_dir() => {}
                Ok(None) => report.failures.push(ModLoadFailure {
                    file,
                    message: "Invalid file: No mod.json found.".into(),
                }),
                Err(message) => report.failures.push(ModLoadFailure { file, message }),
            }
        }
        let states = resolve_dependencies(&metas, |name| {
            settings.get_bool_or(&format!("mod-{name}-enabled"), true)
        });
        for (name, state) in states {
            let mut loaded = by_name.remove(&name).unwrap();
            loaded.state = state;
            if let Err(error) = self.java.load(
                &mut loaded,
                &self.directory,
                settings,
                options.headless,
                options.skip_mod_code,
            ) {
                report.failures.push(ModLoadFailure {
                    file: loaded.file,
                    message: format!("Error loading mod {name}: {error}"),
                });
                continue;
            }
            if skip_loading {
                let enabled = loaded.should_be_enabled(settings);
                settings.put(format!("mod-{name}-enabled"), SettingValue::Bool(false));
                settings.put(format!("mod-{name}-failed"), SettingValue::Bool(enabled));
            }
            if let Some(id) = &loaded.workshop_id {
                settings.put(format!("{name}-steamid"), SettingValue::String(id.clone()));
            }
            self.mods.push(loaded);
        }
        // Mods.load resolves the dependency slots before applying the version
        // and user enablement filters to each still-enabled mod.
        self.update_dependencies();
        for loaded in &mut self.mods {
            if loaded.state == ModState::Enabled {
                if !loaded.is_supported(options.version, options.headless) {
                    loaded.state = ModState::Unsupported;
                } else if !loaded.should_be_enabled(settings) {
                    loaded.state = ModState::Disabled;
                }
            }
        }
        self.sort_mods();
        self.requires_reload = false;
        Ok(report)
    }
    pub fn ordered_mods(&self) -> Vec<&LoadedMod> {
        let metas: Vec<_> = self
            .mods
            .iter()
            .filter(|loaded| loaded.enabled())
            .map(|loaded| loaded.meta.clone())
            .collect();
        resolve_dependencies(&metas, |_| true)
            .into_iter()
            .map(|(name, _)| self.get_mod(&name).unwrap())
            .collect()
    }
    pub fn build_files(&mut self, tree: &mut FileTree) -> io::Result<()> {
        let mut bundles: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for loaded in self.ordered_mods() {
            for entry in fs::read_dir(&loaded.root)? {
                let entry = entry?;
                let name = entry.file_name();
                if entry.file_type()?.is_dir()
                    && !["bundles", "sprites", "sprites-override", ".git"]
                        .contains(&name.to_string_lossy().as_ref())
                {
                    for file in super::mod_source::files_recursive(&entry.path())? {
                        let relative = file
                            .strip_prefix(&loaded.root)
                            .unwrap()
                            .to_string_lossy()
                            .replace('\\', "/");
                        tree.add_file(&relative, file);
                    }
                }
            }
            let directory = loaded.root.join("bundles");
            if directory.is_dir() {
                for entry in fs::read_dir(directory)? {
                    let file = entry?.path();
                    if file.extension().is_some_and(|ext| ext == "properties")
                        && file
                            .file_name()
                            .unwrap()
                            .to_string_lossy()
                            .starts_with("bundle")
                    {
                        bundles
                            .entry(file.file_stem().unwrap().to_string_lossy().into_owned())
                            .or_default()
                            .push(file);
                    }
                }
            }
        }
        self.bundles = bundles;
        self.file_tree = tree.clone();
        self.fire_java_load_event("FileTreeInitEvent")?;
        Ok(())
    }
    pub fn content_load_runs(&self) -> io::Result<(Vec<ContentLoadRun>, Vec<String>)> {
        let mut runs = Vec::new();
        let mut warnings = Vec::new();
        for loaded in self.ordered_mods() {
            let mut unordered = Vec::new();
            let mut ordered = HashMap::new();
            for content_type in ContentType::ALL {
                let lower = content_type.name().to_lowercase();
                let old = if lower.ends_with('s') {
                    lower
                } else {
                    format!("{lower}s")
                };
                let mut folders = vec![content_type.folder_name()];
                if old != content_type.folder_name() {
                    folders.insert(0, &old);
                }
                for folder in folders {
                    let directory = loaded.root.join("content").join(folder);
                    if !directory.is_dir() {
                        continue;
                    }
                    for file in super::mod_source::files_recursive(&directory)? {
                        if !extension(&file, "json") && !extension(&file, "hjson") {
                            continue;
                        }
                        let name = file.file_stem().unwrap().to_string_lossy().into_owned();
                        let run = ContentLoadRun {
                            mod_name: loaded.name.clone(),
                            content_type,
                            file,
                        };
                        if loaded
                            .meta
                            .content_order
                            .as_ref()
                            .is_some_and(|order| order.contains(&name))
                        {
                            ordered.insert(name, run);
                        } else {
                            unordered.push(run);
                        }
                    }
                }
            }
            if let Some(order) = &loaded.meta.content_order {
                for name in order {
                    if let Some(run) = ordered.get(name) {
                        runs.push(run.clone());
                    } else {
                        warnings.push(format!(
                            "Cannot find content defined in contentOrder: {name}"
                        ));
                    }
                }
            }
            unordered.sort_by(|a, b| {
                let a = a.file.file_name().unwrap().to_string_lossy();
                let b = b.file.file_name().unwrap().to_string_lossy();
                a.encode_utf16().cmp(b.encode_utf16())
            });
            runs.extend(unordered);
        }
        Ok((runs, warnings))
    }
    pub fn load_content(
        &mut self,
        world: &mut crate::core::World,
        units: Option<&mut UnitWorld>,
        registry: &mut crate::content::ContentRegistry,
        combat: Option<&mut CombatWorld>,
        weather: &mut crate::entities::WeatherWorld,
    ) -> io::Result<ModLoadReport> {
        self.load_content_with_bundle(world, units, registry, None, combat, weather)
    }
    pub fn load_content_with_bundle(
        &mut self,
        world: &mut crate::core::World,
        units: Option<&mut UnitWorld>,
        registry: &mut crate::content::ContentRegistry,
        bundle: Option<&mut crate::ui::Bundle>,
        combat: Option<&mut CombatWorld>,
        weather: &mut crate::entities::WeatherWorld,
    ) -> io::Result<ModLoadReport> {
        self.load_content_with_bundle_and_campaign(
            world, units, registry, bundle, None, combat, weather,
        )
    }

    pub fn load_content_with_bundle_and_campaign(
        &mut self,
        world: &mut crate::core::World,
        mut units: Option<&mut UnitWorld>,
        registry: &mut crate::content::ContentRegistry,
        bundle: Option<&mut crate::ui::Bundle>,
        campaign: Option<&mut super::content_parser::CampaignContentOwners<'_>>,
        mut combat: Option<&mut CombatWorld>,
        weather: &mut crate::entities::WeatherWorld,
    ) -> io::Result<ModLoadReport> {
        let mut report = self.prepare_content_with_bundle_and_campaign(
            world,
            units.as_deref_mut(),
            registry,
            bundle,
            campaign,
            combat.as_deref_mut(),
            weather,
        )?;
        let initialized = self.initialize_content(world, units, registry, combat.as_deref())?;
        report.failures.extend(initialized.failures);
        report.warnings.extend(initialized.warnings);
        Ok(report)
    }
    /// Declare and resolve mod fields before schematics and the content init pass.
    pub fn prepare_content_with_bundle(
        &mut self,
        world: &mut crate::core::World,
        units: Option<&mut UnitWorld>,
        registry: &mut crate::content::ContentRegistry,
        bundle: Option<&mut crate::ui::Bundle>,
        combat: Option<&mut CombatWorld>,
        weather: &mut crate::entities::WeatherWorld,
    ) -> io::Result<ModLoadReport> {
        self.prepare_content_with_bundle_and_campaign(
            world, units, registry, bundle, None, combat, weather,
        )
    }

    pub fn prepare_content_with_bundle_and_campaign(
        &mut self,
        world: &mut crate::core::World,
        mut units: Option<&mut UnitWorld>,
        registry: &mut crate::content::ContentRegistry,
        mut bundle: Option<&mut crate::ui::Bundle>,
        mut campaign: Option<&mut super::content_parser::CampaignContentOwners<'_>>,
        mut combat: Option<&mut CombatWorld>,
        weather: &mut crate::entities::WeatherWorld,
    ) -> io::Result<ModLoadReport> {
        use super::content_parser::{ContentParser, unlockable_mut};
        // Java loadContent follows the scripts stage, ahead of the first
        // JSON declaration, and is skipped for hidden mods/plugins.
        self.load_java_content(
            world,
            units.as_deref_mut(),
            registry,
            bundle.as_deref(),
            campaign.as_deref().map(|owners| owners.settings),
        )?;
        let (runs, warnings) = self.content_load_runs()?;
        registry.mod_headless = self.headless;
        registry.mod_sound_tree = self.file_tree.clone();
        let mut report = ModLoadReport {
            warnings,
            failures: Vec::new(),
        };
        let mut pending = Vec::new();
        for run in runs {
            let result = fs::read_to_string(&run.file)
                .map_err(|e| e.to_string())
                .and_then(|json| {
                    registry.set_current_mod(Some(run.mod_name.clone()));
                    let declared = ContentParser::declare_mod_with_bundle(
                        self.get_mod(&run.mod_name).unwrap(),
                        &run.file,
                        run.content_type,
                        json,
                        world,
                        units.as_deref_mut(),
                        registry,
                        bundle.as_deref_mut(),
                        campaign.as_deref_mut(),
                        combat.as_deref_mut(),
                    );
                    registry.set_current_mod(None);
                    declared
                });
            match result {
                Ok(content) => {
                    report.warnings.extend(
                        content
                            .warnings
                            .iter()
                            .map(|warning| format!("{}: {warning}", run.file.display())),
                    );
                    pending.push((run, content));
                }
                Err(message) => {
                    self.content_error(&run, None, message.clone());
                    report.failures.push(ModLoadFailure {
                        file: run.file,
                        message,
                    });
                }
            }
        }
        let mut initialized = Vec::new();
        for (run, mut content) in pending {
            let research = content
                .fields
                .iter()
                .position(|(key, _)| key == "research")
                .map(|index| content.fields.remove(index).1);
            match ContentParser::finish_mod_content(
                &content,
                self.get_mod(&run.mod_name).unwrap(),
                bundle.as_deref(),
                world,
                units.as_deref_mut(),
                registry,
                campaign.as_deref_mut(),
                combat.as_deref_mut(),
            ) {
                Ok((warnings, inline_research)) => {
                    report.warnings.extend(
                        warnings
                            .into_iter()
                            .map(|warning| format!("{}: {warning}", run.file.display())),
                    );
                    for (target, value) in inline_research {
                        self.research.push(super::content_research::PendingResearch {
                            run: run.clone(),
                            content: target,
                            value,
                        });
                    }
                    if let Some(value) = research {
                        self.research
                            .push(super::content_research::PendingResearch {
                                run: run.clone(),
                                content: content.target.clone(),
                                value,
                            });
                    }
                    initialized.push((run, content));
                }
                Err(message) => {
                    let error_text = format!("{}: {message}", run.file.display());
                    let marked = match &content.target {
                        super::data_patcher::PatchTarget::Other(key)
                            if key.content_type == crate::ctype::ContentType::Planet =>
                        {
                            campaign
                                .as_deref_mut()
                                .and_then(|owners| owners.planets.all.get_mut(key.id as usize))
                                .map(|planet| {
                                    planet.minfo.error = Some(error_text.clone());
                                    planet.minfo.base_error = Some(message.clone());
                                })
                                .is_some()
                        }
                        super::data_patcher::PatchTarget::Other(key)
                            if key.content_type == crate::ctype::ContentType::Sector =>
                        {
                            campaign
                                .as_deref_mut()
                                .and_then(|owners| owners.presets.all.get_mut(key.id as usize))
                                .map(|preset| {
                                    preset.minfo.error = Some(error_text.clone());
                                    preset.minfo.base_error = Some(message.clone());
                                })
                                .is_some()
                        }
                        super::data_patcher::PatchTarget::Other(key)
                            if key.content_type == crate::ctype::ContentType::Weather =>
                        {
                            registry
                                .with_weather_mut(key.id, |weather| {
                                    weather.minfo.error = Some(error_text.clone());
                                    weather.minfo.base_error = Some(message.clone());
                                })
                                .is_some()
                        }
                        super::data_patcher::PatchTarget::Other(key)
                            if key.content_type == crate::ctype::ContentType::Team =>
                        {
                            registry
                                .with_team_entry_mut(key.id, |entry| {
                                    entry.minfo.error = Some(error_text.clone());
                                    entry.minfo.base_error = Some(message.clone());
                                })
                                .is_some()
                        }
                        _ => {
                            let value = unlockable_mut(world, units.as_deref_mut(), &content.target)
                                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
                            value.minfo.error = Some(error_text);
                            value.minfo.base_error = Some(message.clone());
                            true
                        }
                    };
                    if !marked {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Missing {} owner", content.key.content_type),
                        ));
                    }
                    self.content_error(&run, Some(content.key), message.clone());
                    report.failures.push(ModLoadFailure {
                        file: run.file,
                        message,
                    });
                }
            }
        }
        for (run, content) in initialized {
            if let Some(entry) = self
                .pending_initialization
                .iter_mut()
                .find(|entry| entry.1 == content.target)
            {
                entry.0 = run;
            } else {
                self.pending_initialization.push((run, content.target));
            }
        }
        // Content is loaded before live buildings exist. Their fixed-size
        // modules and the consumer filters must see the final item/liquid set.
        world.item_count = world.items.len();
        world.liquid_count = world.liquids.len();
        // Mods.loadContent publishes a mining stance for every mod item before
        // ModContentLoadEvent. The current mod namespace has already been reset.
        world
            .unit_stances
            .load_after_mods(registry, &world.items)
            .map_err(io::Error::other)?;
        self.fire_java_load_event("ModContentLoadEvent")?;
        let mut pending_blocks = self.pending_block_ids();
        pending_blocks.extend(
            world
                .logistics
                .pending_content_initialization
                .iter()
                .map(|reference| reference.object_id()),
        );
        world.blocks.for_each_active_mut(|block| {
            if !pending_blocks.contains(&block.object_id()) {
                super::data_patcher::check_content_array_capacity(
                    block,
                    &world.logistics,
                    &world.payloads,
                    world.item_count,
                    world.liquid_count,
                );
            }
        });
        world
            .processors
            .register_blocks(&world.blocks, registry, units.as_deref());
        weather
            .reconcile_definitions(registry.weather_definitions())
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        Ok(report)
    }
    fn pending_block_ids(&self) -> HashSet<u64> {
        self.pending_initialization
            .iter()
            .filter_map(|(_, target)| match target {
                super::data_patcher::PatchTarget::Block(reference) => Some(reference.object_id()),
                super::data_patcher::PatchTarget::Other(_) => None,
            })
            .collect()
    }

    /// The original init pass is separate from ContentLoader's global postInit pass.
    pub fn initialize_content(
        &mut self,
        world: &mut crate::core::World,
        mut units: Option<&mut UnitWorld>,
        registry: &mut crate::content::ContentRegistry,
        combat: Option<&CombatWorld>,
    ) -> io::Result<ModLoadReport> {
        let mut pending_blocks = self.pending_block_ids();
        let mut pending: Vec<_> = std::mem::take(&mut self.pending_initialization)
            .into_iter()
            .map(|(run, target)| (Some(run), target))
            .collect();
        // A no-type override edits the same built-in object. Run Block.init once
        // per object after all declarations and deferred field assignments.
        for reference in std::mem::take(&mut world.logistics.pending_content_initialization) {
            if pending_blocks.insert(reference.object_id()) {
                pending.push((None, super::data_patcher::PatchTarget::Block(reference)));
            }
        }
        // Include untouched definitions in the same ID-ordered pass. An earlier
        // status's init block can populate the opposite/affinity sets of a
        // later JSON override before its own init block runs.
        let scheduled: HashSet<_> = pending.iter().map(|(_, target)| target.key()).collect();
        let liquids = world.liquids.iter().map(|liquid| liquid.key());
        let statuses = units
            .as_deref()
            .into_iter()
            .flat_map(|units| units.status_effects.iter().map(|status| status.key()));
        for key in liquids.chain(statuses) {
            if !scheduled.contains(&key) {
                pending.push((None, super::data_patcher::PatchTarget::Other(key)));
            }
        }
        pending.sort_by_key(|(_, target)| {
            let key = target.key();
            (key.content_type as u8, key.id)
        });
        let mut report = ModLoadReport::default();
        for (run, target) in pending {
            if let Err(message) = super::content_parser::initialize_init(
                world,
                units.as_deref_mut(),
                &target,
                registry,
                combat,
            ) {
                if let Some(run) = run {
                    self.content_error(&run, Some(target.key()), message.clone());
                    report.failures.push(ModLoadFailure {
                        file: run.file,
                        message,
                    });
                } else {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, message));
                }
            }
        }
        // BuildTurret.init registers its internal UnitType after declaration.
        // It participates in the unit table, not the public logic globals.
        if let Some(units) = units {
            units.content_unit_count = registry.count(ContentType::Unit);
            registry.sync_internal_units(units);
        }
        world.unit_stances.init_all();
        world.processors.registry = registry.clone();
        // Built-in content currently constructs its consumer views earlier.
        // Reapply those existing consumers at the final-content init boundary:
        // merely resizing false entries misses mod flammable/coolant items.
        world.blocks.for_each_active_mut(|block| {
            if !pending_blocks.contains(&block.object_id()) {
                block.apply_consumers(&world.items, &world.liquids);
            }
        });
        Ok(report)
    }
    /// Applies files to their matching locale layer, in dependency override order.
    /// Call build_files first and merge bundles before declaring content.
    pub fn load_bundles(&self, root: &mut crate::ui::Bundle) -> ModLoadReport {
        let mut report = ModLoadReport::default();
        let mut current = Some(root);
        while let Some(bundle) = current {
            let name = if bundle.locale().is_empty() {
                "bundle".into()
            } else {
                format!("bundle_{}", bundle.locale())
            };
            if let Some(files) = self.bundles.get(&name) {
                for file in files {
                    let result = fs::read_to_string(file)
                        .map_err(|e| e.to_string())
                        .and_then(|text| bundle.overlay(&text));
                    if let Err(message) = result {
                        report.failures.push(ModLoadFailure {
                            file: file.clone(),
                            message,
                        });
                    }
                }
            }
            current = bundle.parent_mut();
        }
        report
    }
    /// Invoked between runtime_context::load_tech_tree and initialize_progression.
    /// All nodes are declared before any parent lookup, preserving forward references.
    pub fn finish_research(
        &mut self,
        tree: &mut crate::content::TechTree,
        context: &mut dyn crate::content::TechTreeContext,
        registry: &crate::content::ContentRegistry,
    ) -> ModLoadReport {
        let mut report = ModLoadReport::default();
        let mut nodes = Vec::new();
        for pending in std::mem::take(&mut self.research) {
            let run = pending.run.clone();
            let target = pending.content.clone();
            match pending.declare(tree, context, registry) {
                Ok(node) => nodes.push(node),
                Err(message) => {
                    self.content_error(&run, Some(target.key()), message.clone());
                    context.content_mut(&target).minfo.error =
                        Some(format!("{}: {message}", run.file.display()));
                    context.content_mut(&target).minfo.base_error = Some(message.clone());
                    report.failures.push(ModLoadFailure {
                        file: run.file,
                        message,
                    });
                }
            }
        }
        for node in nodes {
            match node.finish(tree, context, registry) {
                Ok(warnings) => report.warnings.extend(warnings),
                Err(message) => {
                    let run = &node.pending.run;
                    let target = &node.pending.content;
                    self.content_error(run, Some(target.key()), message.clone());
                    context.content_mut(target).minfo.error =
                        Some(format!("{}: {message}", run.file.display()));
                    context.content_mut(target).minfo.base_error = Some(message.clone());
                    report.failures.push(ModLoadFailure {
                        file: run.file.clone(),
                        message,
                    });
                }
            }
        }
        report
    }
    fn content_error(
        &mut self,
        run: &ContentLoadRun,
        content: Option<ContentKey>,
        message: String,
    ) {
        let loaded = self
            .mods
            .iter_mut()
            .find(|loaded| loaded.name == run.mod_name)
            .unwrap();
        loaded.errored_content.push(ModContentError {
            file: run.file.clone(),
            content,
            message,
        });
        loaded.state = ModState::ContentErrors;
    }
}

fn extension(path: &Path, expected: &str) -> bool {
    path.extension()
        .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case(expected))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn final_registration_checks_real_definitions_and_keeps_existing_operands() {
        use crate::{
            content::ContentRegistry,
            core::{Logic, World},
            type_::UnitType,
            world::{Block, BlockClass, BlockStore, blocks::legacy::LegacyDefinition},
        };
        use std::rc::Rc;

        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let id = registry.register(ContentType::Block, "old").unwrap();
        let mut old = Block::new(id, "old");
        LegacyDefinition::Block.apply(&mut old);
        old.subclass = Some("Block".into());
        registry.bind_block(blocks.declare(old, BlockClass::LegacyBlock));
        blocks.current_mut(air).subclass = Some("LegacyBlock".into());
        let mut logic = Logic::new(World::new(blocks, 0, 0), Vec::new(), 0);
        for (name, internal) in [("worker", false), ("dummy", true), ("health", true)] {
            let id = registry.register(ContentType::Unit, name).unwrap();
            let mut unit = UnitType::new(id, name);
            unit.internal = internal;
            unit.hidden = true;
            logic.units.unit_types.insert(id, unit.into());
        }
        logic
            .world
            .processors
            .register_blocks(&logic.world.blocks, &registry, None);
        let globals = &logic.world.processors.globals.vars;
        let worker = globals["@worker"].clone();
        let sensor = globals["@health"].clone();
        assert!(globals.contains_key("@dummy"));

        let name = "turret-unit-stock-builder";
        let id = registry.register(ContentType::Unit, name).unwrap();
        let mut builder = UnitType::new(id, name);
        builder.internal = true;
        logic.units.unit_types.insert(id, builder.into());
        let mut mods = Mods::new(PathBuf::new(), PathBuf::new());
        mods.prepare_content_with_bundle(
            &mut logic.world,
            Some(&mut logic.units),
            &mut registry,
            None,
            Some(&mut logic.combat),
            &mut logic.weather,
        )
        .unwrap();
        let globals = &logic.world.processors.globals.vars;
        assert!(globals.contains_key("@air"));
        assert!(!globals.contains_key("@old"));
        assert!(Rc::ptr_eq(&globals["@worker"], &worker));
        assert!(Rc::ptr_eq(&globals["@health"], &sensor));
        assert!(!globals.contains_key("@dummy"));
        assert!(!globals.contains_key("@turret-unit-stock-builder"));
    }

    #[test]
    fn deferred_mod_init_registers_the_builder_in_the_live_content_table() {
        use crate::{
            content::{Bullets, ContentRegistry, Items},
            core::{Logic, World},
            entities::bullet::BulletDefinition,
            world::{
                Block, BlockClass, BlockStore,
                blocks::{
                    defense::runtime::DefenseBlock, payloads::PayloadDefinition,
                    units::UnitDefinition,
                },
            },
        };

        let root = std::env::temp_dir().join(format!("mindustry-mods-{}", uuid::Uuid::new_v4()));
        let folder = root.join("mods/owner");
        let content = folder.join("content/blocks");
        fs::create_dir_all(&content).unwrap();
        fs::create_dir_all(folder.join("content/units")).unwrap();
        fs::write(folder.join("mod.json"), r#"{"name":"owner"}"#).unwrap();
        fs::write(
            content.join("builder.json"),
            r#"{"type":"BuildTurret","buildSpeed":2.5,"range":168}"#,
        )
        .unwrap();
        fs::write(
            content.join("driver.json"),
            r#"{"type":"MassDriver","bullet":{"speed":6,"damage":27}}"#,
        )
        .unwrap();
        fs::write(content.join("factory.json"), r#"{"type":"UnitFactory"}"#).unwrap();
        fs::write(
            folder.join("content/units/worker.json"),
            r#"{"name":"Worker","requirements":{"block":"factory","time":41,"requirements":["copper/8"]}}"#,
        )
        .unwrap();
        let mut mods = Mods::new(root.join("mods"), root.join("cache"));
        let loaded = mods
            .load(
                &mut Settings::new(),
                &ModLoadOptions {
                    version: &Version::custom(),
                    headless: true,
                    failed_to_launch: false,
                    skip_mod_code: false,
                    workshop_files: &[],
                },
            )
            .unwrap();
        assert!(loaded.failures.is_empty(), "{loaded:?}");
        let mut registry = ContentRegistry::new();
        let mut blocks = BlockStore::new();
        let air = registry.register(ContentType::Block, "air").unwrap();
        registry.bind_block(blocks.declare(Block::new(air, "air"), BlockClass::AirBlock));
        let items = Items::load(&mut registry).unwrap().all;
        let mut world = World::new(blocks, items.len(), 0);
        world.items = items;
        let id = registry
            .register(ContentType::Block, "stock-factory")
            .unwrap();
        let stock = crate::modding::block_content::install(
            &mut world,
            BlockClass::UnitFactory,
            id,
            "stock-factory",
            None,
        )
        .unwrap();
        registry.bind_block(stock.clone());
        world
            .logistics
            .pending_content_initialization
            .push(stock.clone());
        let mut logic = Logic::new(world, Vec::new(), 0);
        Bullets::load(&mut logic.combat);
        let mut bundle = crate::ui::Bundle::default();
        bundle.put("unit.owner-worker.name", "Localized Worker");
        let prepared = mods
            .prepare_content_with_bundle(
                &mut logic.world,
                Some(&mut logic.units),
                &mut registry,
                Some(&mut bundle),
                Some(&mut logic.combat),
                &mut logic.weather,
            )
            .unwrap();
        fs::remove_dir_all(root).unwrap();
        assert!(prepared.failures.is_empty(), "{prepared:?}");
        let driver =
            registry.block_reference(registry.id(ContentType::Block, "owner-driver").unwrap());
        let bolt = logic.world.logistics.mass_driver_bullets[&driver.object_id()];
        let bolt = &logic.combat.bullet_types[bolt as usize];
        assert!(matches!(bolt, BulletDefinition::MassDriver(_)));
        assert_eq!((bolt.damage, bolt.speed), (27.0, 6.0));
        assert!(logic.world.resolve_block(&stock).item_filter.is_empty());
        let worker = registry.id(ContentType::Unit, "owner-worker").unwrap();
        assert_eq!(
            logic.units.unit_type(worker).localized_name,
            "Localized Worker"
        );
        assert_eq!(logic.units.unit_types.len(), 1);

        let initialized = mods
            .initialize_content(
                &mut logic.world,
                Some(&mut logic.units),
                &mut registry,
                Some(&logic.combat),
            )
            .unwrap();
        assert!(initialized.failures.is_empty(), "{initialized:?}");
        assert_eq!(
            logic.world.resolve_block(&stock).item_filter.len(),
            logic.world.items.len()
        );
        let factory =
            registry.block_reference(registry.id(ContentType::Block, "owner-factory").unwrap());
        let factory = logic.world.payloads.definitions[&factory.object_id()].borrow();
        let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*factory else {
            unreachable!()
        };
        assert_eq!(
            (factory.plans[0].unit, factory.plans[0].time),
            (worker, 41.0)
        );
        assert_eq!(factory.capacities[Items::COPPER as usize], 16);
        let builder =
            registry.block_reference(registry.id(ContentType::Block, "owner-builder").unwrap());
        let definition = logic.world.defense.blocks[&builder.object_id()].borrow();
        let DefenseBlock::BuildTurret(config) = &*definition else {
            unreachable!()
        };
        let name = "turret-unit-owner-builder";
        let id = registry.id(ContentType::Unit, name).unwrap();
        assert_eq!(config.unit_type, Some(id));
        assert_eq!(
            logic.world.processors.registry.id(ContentType::Unit, name),
            Some(id)
        );
        assert_eq!(logic.units.content_unit_count, 2);
        let unit = logic.units.unit_type(id);
        assert_eq!((unit.build_speed, unit.build_range), (2.5, 168.0));
        assert!(unit.internal && unit.hidden);
        let globals = &logic.world.processors.globals.vars;
        assert!(globals.contains_key("@owner-worker"));
        assert!(!globals.contains_key("@turret-unit-owner-builder"));
    }

    #[test]
    fn last_workshop_candidate_supplies_both_source_and_dependencies() {
        let root = std::env::temp_dir().join(format!("mindustry-mods-{}", uuid::Uuid::new_v4()));
        let local = root.join("mods").join("local");
        let workshop = [root.join("20"), root.join("10")];
        for folder in [&local, &workshop[0], &workshop[1]] {
            fs::create_dir_all(folder).unwrap();
        }
        fs::write(
            local.join("mod.json"),
            r#"{"name":"Example Mod","dependencies":["missing"]}"#,
        )
        .unwrap();
        fs::write(
            workshop[0].join("mod.json"),
            r#"{"name":"EXAMPLE MOD","dependencies":["other"]}"#,
        )
        .unwrap();
        fs::write(
            workshop[1].join("mod.json"),
            r#"{"name":"example-mod","version":"3"}"#,
        )
        .unwrap();

        let mut mods = Mods::new(root.join("mods"), root.join("cache"));
        let mut settings = Settings::new();
        let report = mods
            .load(
                &mut settings,
                &ModLoadOptions {
                    version: &Version::custom(),
                    headless: true,
                    failed_to_launch: false,
                    skip_mod_code: false,
                    workshop_files: &workshop,
                },
            )
            .unwrap();
        assert!(report.failures.is_empty(), "{report:?}");
        assert_eq!(mods.mods.len(), 1);
        assert_eq!(mods.mods[0].file, workshop[1]);
        assert_eq!(mods.mods[0].workshop_id.as_deref(), Some("10"));
        assert_eq!(settings.get_string("example-mod-steamid"), Some("10"));
        assert_eq!(mods.mod_strings(), ["example-mod:3"]);

        for folder in [&local, &workshop[0], &workshop[1]] {
            fs::remove_file(folder.join("mod.json")).unwrap();
            fs::remove_dir(folder).unwrap();
        }
        fs::remove_dir(mods.directory).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn mod_strings_keep_state_and_name_order_before_version_formatting() {
        let mut mods = Mods::new(PathBuf::new(), PathBuf::new());
        for (name, state, hidden) in [
            ("a-b", ModState::Enabled, false),
            ("a", ModState::Enabled, false),
            ("0", ModState::ContentErrors, false),
            ("private", ModState::Enabled, true),
            ("off", ModState::Disabled, false),
        ] {
            mods.mods.push(LoadedMod {
                file: PathBuf::new(),
                root: PathBuf::new(),
                name: name.into(),
                meta: ModMeta {
                    version: Some("1".into()),
                    hidden,
                    ..ModMeta::default()
                },
                state,
                dependencies: Vec::new(),
                soft_dependencies: Vec::new(),
                missing_dependencies: Vec::new(),
                missing_soft_dependencies: Vec::new(),
                errored_content: Vec::new(),
                java_entrypoint: None,
                workshop_id: None,
            });
        }
        mods.sort_mods();
        assert_eq!(mods.mod_strings(), ["a:1", "a-b:1", "0:1"]);
    }
}
