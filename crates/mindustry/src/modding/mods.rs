// Source: core/src/mindustry/mod/Mods.java
use crate::{
    arc::settings::{SettingValue, Settings},
    core::{FileTree, Version},
    ctype::{ContentKey, ContentType},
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

struct ModResolutionContext {
    dependencies: HashMap<String, Vec<ModDependency>>,
    visited: HashSet<String>,
    ordered: Vec<String>,
    invalid: Vec<(String, ModState)>,
}

impl ModResolutionContext {
    fn invalid(&mut self, name: &str, state: ModState) {
        if let Some(entry) = self.invalid.iter_mut().find(|entry| entry.0 == name) {
            entry.1 = state;
        } else {
            self.invalid.push((name.into(), state));
        }
    }

    fn resolve(&mut self, element: &str, enabled: &impl Fn(&str) -> bool) -> bool {
        self.visited.insert(element.into());
        for dependency in self.dependencies[element].clone() {
            if self.visited.contains(&dependency.name) && !self.ordered.contains(&dependency.name) {
                self.invalid(&dependency.name, ModState::CircularDependencies);
                return false;
            } else if self.dependencies.contains_key(&dependency.name) {
                if ((!self.ordered.contains(&dependency.name)
                    && !self.resolve(&dependency.name, enabled))
                    || !enabled(&dependency.name))
                    && dependency.required
                {
                    self.invalid(element, ModState::IncompleteDependencies);
                    return false;
                }
            } else if dependency.required {
                self.invalid(element, ModState::MissingDependencies);
                return false;
            }
        }
        if !self.ordered.iter().any(|name| name == element) {
            self.ordered.push(element.into());
        }
        true
    }
}

/// Dependencies precede their dependants. `enabled` reads `mod-{name}-enabled`.
pub fn resolve_dependencies(
    metas: &[ModMeta],
    enabled: impl Fn(&str) -> bool,
) -> Vec<(String, ModState)> {
    let mut context = ModResolutionContext {
        dependencies: HashMap::new(),
        visited: HashSet::new(),
        ordered: Vec::new(),
        invalid: Vec::new(),
    };
    let mut keys = Vec::new();
    for meta in metas {
        let name = meta
            .internal_name
            .as_ref()
            .expect("ModMeta.cleanup must run before dependency resolution");
        if !context.dependencies.contains_key(name) {
            keys.push(name.clone());
        }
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
        context.dependencies.insert(name.clone(), dependencies);
    }
    for name in keys {
        if context.ordered.contains(&name) {
            continue;
        }
        context.resolve(&name, &enabled);
        context.visited.clear();
    }
    let mut result: Vec<_> = context
        .ordered
        .into_iter()
        .map(|name| (name, ModState::Enabled))
        .collect();
    for (name, state) in context.invalid {
        if let Some(entry) = result.iter_mut().find(|entry| entry.0 == name) {
            entry.1 = state;
        } else {
            result.push((name, state));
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
    /// Only the startup instance can own entries in the current content map.
    /// A replacement can reuse both its internal name and its file path.
    pub(crate) from_startup: bool,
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
    Dependencies { entries: Vec<ModDependencyEntry>, soft: bool },
}

pub struct Mods {
    pub directory: PathBuf,
    pub cache_directory: PathBuf,
    pub mods: Vec<LoadedMod>,
    pub bundles: HashMap<String, Vec<PathBuf>>,
    research: Vec<super::content_research::PendingResearch>,
    pending_initialization: Vec<(ContentLoadRun, super::data_patcher::PatchTarget)>,
    // A name identifies the currently installed LoadedMod in this owner. Reinstall
    // removes the previous entry before appending the replacement, preserving the
    // original newImports order rather than the separately sorted mods list.
    new_imports: Vec<String>,
    requires_reload: bool,
}

impl Mods {
    pub fn new(directory: PathBuf, cache_directory: PathBuf) -> Self {
        Self {
            directory,
            cache_directory,
            mods: Vec::new(),
            bundles: HashMap::new(),
            research: Vec::new(),
            pending_initialization: Vec::new(),
            new_imports: Vec::new(),
            requires_reload: false,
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
        let folder = self.directory.join(name);
        fs::create_dir_all(&folder)?;
        Ok(folder)
    }
    pub fn config(&self, name: &str) -> io::Result<PathBuf> {
        Ok(self.config_folder(name)?.join("config.json"))
    }
    pub fn requires_reload(&self) -> bool {
        self.requires_reload
    }
    /// Mods.reload: refresh precisely the newly imported objects, retain the
    /// original softDependencies predicate, then hand the actual prompt to UI.
    pub fn prepare_reload(&mut self) -> ModReloadPlan {
        let available: HashSet<_> = self.mods.iter()
            .filter(|loaded| loaded.enabled()).map(|loaded| loaded.name.clone()).collect();
        for name in &self.new_imports {
            let loaded = self.mods.iter_mut().find(|loaded| loaded.name == *name).unwrap();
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
            let loaded: Vec<_> = self.new_imports.iter().map(|name| self.get_mod(name).unwrap()).collect();
            ModReloadPlan::Dependencies {
                soft: loaded.iter().any(|loaded| !loaded.soft_dependencies.is_empty()),
                entries: loaded.into_iter().map(ModDependencyEntry::from_loaded).collect(),
            }
        }
    }
    /// Mods.checkWarnings uses the stored enable preference, not the current
    /// dependency-resolved ModState. Missing dependencies may have disabled it.
    pub fn missing_dependency_prompt(&self, settings: &Settings) -> Option<ModReloadPlan> {
        let entries: Vec<_> = self.mods.iter()
            .filter(|loaded| loaded.should_be_enabled(settings) && loaded.has_unmet_dependencies())
            .map(ModDependencyEntry::from_loaded).collect();
        if entries.is_empty() { None } else { Some(ModReloadPlan::Dependencies { entries, soft: false }) }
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
        // Mods.getModStrings keeps the list order, including names like core and core-extra.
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
        self.mods
            .sort_by(|a, b| a.state.cmp(&b.state).then_with(|| a.name.cmp(&b.name)));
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
        loaded.dependencies = loaded.meta.dependencies.iter()
            .map(|name| available.contains(name).then(|| name.clone())).collect();
        loaded.soft_dependencies = loaded.meta.soft_dependencies.iter()
            .map(|name| available.contains(name).then(|| name.clone())).collect();
        loaded.missing_dependencies = loaded.meta.dependencies.iter().zip(&loaded.dependencies)
            .filter(|(_, resolved)| resolved.is_none()).map(|(name, _)| name.clone()).collect();
        loaded.missing_soft_dependencies = loaded.meta.soft_dependencies.iter().zip(&loaded.soft_dependencies)
            .filter(|(_, resolved)| resolved.is_none()).map(|(name, _)| name.clone()).collect();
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
        let root =
            super::mod_source::open_root(file, &self.cache_directory).map_err(|e| e.to_string())?;
        let meta = Self::find_meta(&root)?.ok_or("Invalid file: No mod.json found.")?;
        let name = meta
            .internal_name
            .clone()
            .ok_or("Mod metadata has no name")?;
        if self
            .get_mod(&name)
            .is_some_and(|loaded| loaded.workshop_id.is_some())
        {
            return Err(format!(
                "A Workshop mod with the name '{name}' is already imported."
            ));
        }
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
        fs::copy(file, &destination).map_err(|e| e.to_string())?;
        if self.get_mod(&name).is_some() {
            self.remove_mod(&name)?;
        }
        settings.put(format!("mod-{name}-failed"), SettingValue::Bool(false));
        if force_enable {
            settings.put(format!("mod-{name}-enabled"), SettingValue::Bool(true));
        }
        let state = if java_entrypoint.is_some() {
            ModState::Unsupported
        } else if settings.get_bool_or(&format!("mod-{name}-enabled"), true) {
            ModState::Enabled
        } else {
            ModState::Disabled
        };
        self.mods.push(LoadedMod {
            from_startup: false,
            file: destination,
            root,
            name: name.clone(),
            meta,
            state,
            dependencies: Vec::new(),
            soft_dependencies: Vec::new(),
            missing_dependencies: Vec::new(),
            missing_soft_dependencies: Vec::new(),
            errored_content: Vec::new(),
            java_entrypoint,
            workshop_id: None,
        });
        self.new_imports.push(name.clone());
        self.requires_reload = true;
        self.update_dependencies();
        self.mods
            .sort_by(|a, b| a.state.cmp(&b.state).then_with(|| a.name.cmp(&b.name)));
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
        self.update_dependencies();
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
                if let Some(version) = &mut meta.version {
                    if let Some(line) = version.find('\n') {
                        version.truncate(line);
                    }
                }
                return Ok(Some(meta));
            }
        }
        Ok(None)
    }
    /// Discovery reports individual malformed mods; none of their errors are discarded.
    pub fn load(
        &mut self,
        settings: &mut Settings,
        options: &ModLoadOptions<'_>,
    ) -> io::Result<ModLoadReport> {
        fs::create_dir_all(&self.directory)?;
        let mut report = ModLoadReport::default();
        let mut candidates = Vec::new();
        for entry in fs::read_dir(&self.directory)? {
            let file = entry?.path();
            if extension(&file, "jar") || extension(&file, "zip") || file.is_dir() {
                candidates.push(file);
            }
        }
        candidates.sort();
        candidates.extend_from_slice(options.workshop_files);
        let skip_loading =
            options.failed_to_launch && settings.get_bool_or("modcrashdisable", true);
        self.mods.clear();
        self.new_imports.clear();
        self.research.clear();
        self.pending_initialization.clear();
        for file in candidates {
            let loaded = (|| -> Result<Option<LoadedMod>, String> {
                let root = super::mod_source::open_root(&file, &self.cache_directory)
                    .map_err(|e| e.to_string())?;
                let Some(meta) = Self::find_meta(&root)? else {
                    if file.is_dir() {
                        return Ok(None);
                    }
                    return Err("Invalid file: No mod.json found.".into());
                };
                let name = meta
                    .internal_name
                    .clone()
                    .ok_or("Mod metadata has no name")?;
                if self.get_mod(&name).is_some() {
                    return Err(format!("A mod with the name '{name}' is already imported."));
                }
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
                if skip_loading {
                    let enabled = settings.get_bool_or(&format!("mod-{name}-enabled"), true);
                    settings.put(format!("mod-{name}-enabled"), SettingValue::Bool(false));
                    settings.put(format!("mod-{name}-failed"), SettingValue::Bool(enabled));
                }
                Ok(Some(LoadedMod {
                    from_startup: true,
                    workshop_id: options
                        .workshop_files
                        .contains(&file)
                        .then(|| file.file_name().unwrap().to_string_lossy().into_owned()),
                    file: file.clone(),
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
                }))
            })();
            match loaded {
                Ok(Some(loaded)) => self.mods.push(loaded),
                Ok(None) => {}
                Err(message) => report.failures.push(ModLoadFailure { file, message }),
            }
        }
        let states = resolve_dependencies(
            &self
                .mods
                .iter()
                .map(|loaded| loaded.meta.clone())
                .collect::<Vec<_>>(),
            |name| settings.get_bool_or(&format!("mod-{name}-enabled"), true),
        );
        for (name, state) in states {
            self.mods
                .iter_mut()
                .find(|loaded| loaded.name == name)
                .unwrap()
                .state = state;
        }
        for loaded in &mut self.mods {
            if loaded.state == ModState::Enabled {
                if !loaded.is_supported(options.version, options.headless) {
                    loaded.state = ModState::Unsupported;
                } else if !loaded.should_be_enabled(settings) {
                    loaded.state = ModState::Disabled;
                } else if loaded.java_entrypoint.is_some() && !options.skip_mod_code {
                    loaded.state = ModState::Unsupported;
                    report.failures.push(ModLoadFailure {
                        file: loaded.file.clone(),
                        message: format!(
                            "Java bytecode entrypoint '{}' requires a JVM mod provider",
                            loaded.java_entrypoint.as_ref().unwrap()
                        ),
                    });
                }
            }
        }
        // A native-provider failure has the same dependency consequences as a disabled mod.
        let enabled: HashSet<_> = self
            .mods
            .iter()
            .filter(|loaded| loaded.enabled())
            .map(|loaded| loaded.name.clone())
            .collect();
        let states = resolve_dependencies(
            &self
                .mods
                .iter()
                .filter(|loaded| loaded.enabled())
                .map(|loaded| loaded.meta.clone())
                .collect::<Vec<_>>(),
            |name| enabled.contains(name),
        );
        for (name, state) in states {
            if state != ModState::Enabled {
                self.mods
                    .iter_mut()
                    .find(|loaded| loaded.name == name)
                    .unwrap()
                    .state = state;
            }
        }
        self.update_dependencies();
        self.mods
            .sort_by(|a, b| a.state.cmp(&b.state).then_with(|| a.name.cmp(&b.name)));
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
            .filter(|(_, state)| *state == ModState::Enabled)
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
                    if extension(&file, "properties")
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
            unordered.sort_by(|a, b| a.file.file_name().cmp(&b.file.file_name()));
            runs.extend(unordered);
        }
        Ok((runs, warnings))
    }
    pub fn load_content(
        &mut self,
        world: &mut crate::core::World,
        units: Option<&mut crate::entities::UnitWorld>,
        weather: &mut crate::entities::WeatherWorld,
        waves: &mut crate::game::Waves,
        registry: &mut crate::content::ContentRegistry,
        combat: &mut crate::entities::CombatWorld,
        effects: &mut crate::entities::effect::EffectSystem,
        sounds: &super::declared_sounds::DeclaredSounds,
        headless: bool,
    ) -> io::Result<ModLoadReport> {
        self.load_content_with_bundle(world, units, weather, waves, registry, None, combat, effects, sounds, headless)
    }
    pub fn load_content_with_bundle(
        &mut self,
        world: &mut crate::core::World,
        mut units: Option<&mut crate::entities::UnitWorld>,
        weather: &mut crate::entities::WeatherWorld,
        waves: &mut crate::game::Waves,
        registry: &mut crate::content::ContentRegistry,
        bundle: Option<&mut crate::ui::Bundle>,
        combat: &mut crate::entities::CombatWorld,
        effects: &mut crate::entities::effect::EffectSystem,
        sounds: &super::declared_sounds::DeclaredSounds,
        headless: bool,
    ) -> io::Result<ModLoadReport> {
        let mut report = self.prepare_content_with_bundle(world, units.as_deref_mut(), weather, waves, registry, bundle, combat, effects, sounds, headless)?;
        let initialized = self.initialize_content(world, units, registry)?;
        report.failures.extend(initialized.failures);
        report.warnings.extend(initialized.warnings);
        Ok(report)
    }
    /// Declare and resolve mod fields before schematics and the content init pass.
    pub fn prepare_content_with_bundle(
        &mut self,
        world: &mut crate::core::World,
        units: Option<&mut crate::entities::UnitWorld>,
        weather: &mut crate::entities::WeatherWorld,
        waves: &mut crate::game::Waves,
        registry: &mut crate::content::ContentRegistry,
        bundle: Option<&mut crate::ui::Bundle>,
        combat: &mut crate::entities::CombatWorld,
        effects: &mut crate::entities::effect::EffectSystem,
        sounds: &super::declared_sounds::DeclaredSounds,
        headless: bool,
    ) -> io::Result<ModLoadReport> {
        self.prepare_campaign_content_with_bundle(
            world, units, weather, None, waves, registry, bundle, combat, effects, sounds, headless,
        )
    }

    pub fn prepare_campaign_content_with_bundle(
        &mut self,
        world: &mut crate::core::World,
        mut units: Option<&mut crate::entities::UnitWorld>,
        weather: &mut crate::entities::WeatherWorld,
        mut campaign: Option<&mut super::planet_content::ModCampaignContent<'_>>,
        waves: &mut crate::game::Waves,
        registry: &mut crate::content::ContentRegistry,
        mut bundle: Option<&mut crate::ui::Bundle>,
        combat: &mut crate::entities::CombatWorld,
        effects: &mut crate::entities::effect::EffectSystem,
        sounds: &super::declared_sounds::DeclaredSounds,
        headless: bool,
    ) -> io::Result<ModLoadReport> {
        use super::content_parser::{ContentParser, mod_unlockable_mut};
        world.environment.wall_ore_suffix = bundle.as_deref()
            .and_then(|bundle| bundle.get("wallore")).map(str::to_owned);
        let effects = std::cell::RefCell::new(effects);
        let effect_reader = |value: &crate::io::json_reader::Jval, sounds: &crate::modding::declared_assets::EffectSoundContext<'_>, warnings: &mut Vec<String>| {
            ContentParser::read_effect(value, &mut effects.borrow_mut(), sounds, warnings, true)
        };
        let loaded_sounds = HashSet::new();
        // Built-in unit and turret constructors already allocated their anonymous bullets.
        registry.bind_bullets((registry.count(ContentType::Bullet)..combat.bullet_types.len())
            .map(|id| id as crate::ContentId));
        let (runs, warnings) = self.content_load_runs()?;
        let mut report = ModLoadReport {
            warnings,
            failures: Vec::new(),
        };
        let mut pending = Vec::new();
        for run in runs {
            let result = fs::read_to_string(&run.file)
                .map_err(|e| e.to_string())
                .and_then(|json| {
                    let loaded = self.get_mod(&run.mod_name).unwrap();
                    match run.content_type {
                        ContentType::Planet => return super::planet_content::declare_mod(
                            loaded, &run.file, json, world, registry,
                            campaign.as_deref_mut().ok_or("Planet requires the campaign content owner")?,
                            bundle.as_deref_mut(),
                        ),
                        ContentType::Sector => return super::sector_content::declare_mod(
                            loaded, &run.file, json, world, registry,
                            campaign.as_deref_mut().ok_or("SectorPreset requires the campaign content owner")?,
                            bundle.as_deref_mut(),
                        ),
                        _ => {}
                    }
                    ContentParser::declare_mod_with_bundle(
                        loaded,
                        &run.file,
                        run.content_type,
                        json,
                        world,
                        units.as_deref_mut(),
                        weather,
                        registry,
                        bundle.as_deref_mut(),
                    )
                });
            match result {
                Ok(content) => {
                    if let super::data_patcher::PatchTarget::Block(reference) = &content.target {
                        // A no-type override keeps the original driver's bullet.
                        let object_id = reference.object_id();
                        if world.blocks.class(reference) == crate::world::BlockClass::MassDriver
                            && !world.logistics.mass_driver_bullets.contains_key(&object_id)
                        {
                            crate::world::blocks::distribution::mass_driver_runtime::register(
                                world, combat, reference,
                            );
                            registry.bind_bullets([world.logistics.mass_driver_bullets[&object_id]]);
                        }
                    }
                    report.warnings.extend(content.warnings.iter().map(|warning| format!("{}: {warning}", run.file.display())));
                    pending.push((run, content));
                },
                Err(message) => {
                    self.content_error(&run, None, message.clone());
                    report.failures.push(ModLoadFailure {
                        file: run.file,
                        message,
                    });
                }
            }
        }
        // Constructor bullets, including each new MassDriverBolt, precede all
        // deferred reads. BulletReads takes its first ID from this final length.
        let mut assets = super::declared_assets::DeclaredReadAssets {
            bullets: Some(super::patch_bullets::read::BulletReads::new(combat, super::patch_bullets::read::Phase::Mod)),
            effect: &effect_reader, sounds, headless, allow_asset_loading: true,
            loaded_sounds: &loaded_sounds,
        };
        let mut initialized = Vec::new();
        let mut changed_factories = HashSet::new();
        for (run, mut content) in pending {
            let research = super::content_research::take_research(&mut content.fields);
            let result = match content.key.content_type {
                ContentType::Planet => super::planet_content::finish_mod(
                    &content, &run.mod_name, world, units.as_deref(), &weather.definitions,
                    registry, &mut assets, campaign.as_deref_mut().unwrap(),
                ),
                ContentType::Sector => super::sector_content::finish_mod(
                    &content, &run.mod_name, world, registry, &mut assets, campaign.as_deref_mut().unwrap(),
                ),
                ContentType::Block if matches!(&content.target,
                    super::data_patcher::PatchTarget::Block(r) if world.resolve_block(r).is_floor()
                ) => {
                    let loaded = self.mods.iter().find(|loaded| loaded.name == run.mod_name).unwrap();
                    super::floor_content::finish_mod(
                        &content, world, units.as_deref_mut(), registry, &mut assets,
                        super::content_parser::weather_content::StatusContext {
                            loaded, run: &run, bundle: bundle.as_deref(), research: &mut self.research,
                        },
                    )
                }
                ContentType::Weather => {
                    use super::content_parser::weather_content::{self, StatusContext};
                    let loaded = self.mods.iter().find(|loaded| loaded.name == run.mod_name).unwrap();
                    weather_content::finish_mod(
                        &content, weather, units.as_deref_mut(), registry, &mut assets,
                        StatusContext {
                            loaded, run: &run, bundle: bundle.as_deref(), research: &mut self.research,
                        },
                    )
                }
                _ => ContentParser::finish_mod_content(
                    &content, &run.mod_name, world, units.as_deref_mut(), waves,
                    &mut changed_factories, registry, &mut assets,
                ),
            };
            match result {
                Ok(warnings) => {
                    report.warnings.extend(warnings.into_iter().map(|warning| format!("{}: {warning}", run.file.display())));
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
                    let value = match content.key.content_type {
                        ContentType::Planet => super::planet_content::metadata(campaign.as_deref_mut().unwrap(), content.key),
                        ContentType::Sector => super::sector_content::metadata(campaign.as_deref_mut().unwrap(), content.key),
                        _ => mod_unlockable_mut(world, units.as_deref_mut(), weather, &content.target)
                            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
                    };
                    value.minfo.error = Some(format!("{}: {message}", run.file.display()));
                    value.minfo.base_error = Some(message.clone());
                    self.content_error(&run, Some(content.key), message.clone());
                    report.failures.push(ModLoadFailure {
                        file: run.file,
                        message,
                    });
                }
            }
        }
        // Nested mod BulletTypes become loader members after their fields are
        // read and join the original ordered global init/postInit pass.
        assets.bullets.take().unwrap().publish(combat, registry);
        for (run, content) in initialized {
            if let Some(entry) = self.pending_initialization.iter_mut().find(|entry| entry.1 == content.target) {
                entry.0 = run;
            } else {
                self.pending_initialization.push((run, content.target));
            }
        }
        // Content is loaded before live buildings exist. Their fixed-size
        // modules and the consumer filters must see the final item/liquid set.
        world.item_count = world.items.len();
        world.liquid_count = world.liquids.len();
        world.blocks.for_each_active_mut(|block| {
            // Base factories already ran Block.init. After all UnitReq appends,
            // derive capacities once per affected factory from its final plans.
            if changed_factories.contains(&block.reference()) {
                use crate::world::blocks::{payloads::PayloadDefinition, units::UnitDefinition};
                let mut definition = world.payloads.definitions[&block.object_id()].borrow_mut();
                let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &mut *definition else {
                    unreachable!("only UnitFactory plans enter changed_factories")
                };
                factory.init_capacities(block, &world.items);
            }
            if !self.pending_initialization.iter().any(|(_, target)| matches!(target,
                super::data_patcher::PatchTarget::Block(reference) if reference == &block.reference()
            )) {
                block.check_content_array_capacity(world.item_count, world.liquid_count);
                if let Some(mut assembler) = super::assembler_content::assembler_mut(&world.payloads, &block.reference()) {
                    assembler.check_content_array_capacity(world.item_count);
                }
                if let Some(mut factory) = super::unit_factory_content::factory_mut(&world.payloads, &block.reference()) {
                    factory.check_content_array_capacity(world.item_count);
                }
                if let Some(mut config) = super::reconstructor_content::config_mut(&world.payloads, &block.reference()) {
                    config.check_content_array_capacity(world.item_count);
                }
                world.logistics.check_content_array_capacity(
                    &block.reference(), world.item_count, world.liquid_count,
                );
            }
        });
        world.processors.register_blocks(&world.blocks, registry);
        Ok(report)
    }
    /// The original init pass is separate from ContentLoader's global postInit pass.
    pub fn initialize_content(
        &mut self,
        world: &mut crate::core::World,
        mut units: Option<&mut crate::entities::UnitWorld>,
        registry: &mut crate::content::ContentRegistry,
    ) -> io::Result<ModLoadReport> {
        let mut pending: Vec<_> = std::mem::take(&mut self.pending_initialization)
            .into_iter()
            // The canonical unit, weather and campaign owners run initialize_progression.
            .filter(|(_, target)| !matches!(target.key().content_type,
                ContentType::Unit | ContentType::Weather | ContentType::Planet | ContentType::Sector
            ))
            .map(|(run, target)| (Some(run), target))
            .collect();
        // These built-in transport/campaign objects have not run Block.init yet. Merge
        // them with their possible no-type Mod overrides, keeping one init of
        // each original object after all declarations and field assignments.
        for reference in std::mem::take(&mut world.logistics.pending_content_initialization) {
            let target = super::data_patcher::PatchTarget::Block(reference);
            if !pending.iter().any(|(_, queued)| queued == &target) {
                pending.push((None, target));
            }
        }
        pending.sort_by_key(|(_, target)| {
            let key = target.key();
            (key.content_type as u8, key.id)
        });
        let mut report = ModLoadReport::default();
        let pending_blocks: HashSet<_> = pending.iter()
            .filter_map(|(_, target)| match target {
                super::data_patcher::PatchTarget::Block(reference) => Some(reference.clone()),
                super::data_patcher::PatchTarget::Unit(_)
                | super::data_patcher::PatchTarget::Weather(_)
                | super::data_patcher::PatchTarget::TeamEntry(_)
                | super::data_patcher::PatchTarget::Item(_)
                | super::data_patcher::PatchTarget::Liquid(_)
                | super::data_patcher::PatchTarget::Status(_)
                | super::data_patcher::PatchTarget::Other(_) => None,
            }).collect();
        let unit_count = registry.count(ContentType::Unit);
        for (run, target) in pending {
            if let Err(message) = super::content_parser::initialize_init(world, units.as_deref_mut(), &target, registry) {
                if let Some(run) = run {
                    self.content_error(&run, Some(target.key()), message.clone());
                    report.failures.push(ModLoadFailure { file: run.file, message });
                } else {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, message));
                }
            }
        }
        if registry.count(ContentType::Unit) != unit_count {
            // Keep the loader view current without exposing internal builders as logic globals.
            world.processors.registry = registry.clone();
        }
        // Built-in content currently constructs its consumer views earlier.
        // Reapply those existing consumers at the final-content init boundary:
        // merely resizing false entries misses mod flammable/coolant items.
        world.blocks.for_each_active_mut(|block| {
            if !pending_blocks.contains(&block.reference()) {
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
