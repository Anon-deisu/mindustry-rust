// Source: core/src/mindustry/mod/Mods.java
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
