// Source: core/src/mindustry/mod/ModListing.java
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ModListing {
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub repo: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub name: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub internal_name: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub author: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub last_updated: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub description: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub min_game_version: Option<String>,
    #[serde(deserialize_with = "super::mods::optional_string")]
    pub version: Option<String>,
    pub icon_hash: String,
    pub has_scripts: bool,
    pub has_java: bool,
    pub ios_compatible: bool,
    pub legacy_compatible: bool,
    pub has_icon: bool,
    /// Source insertion order is meaningful: the first matching range wins.
    #[serde(with = "ordered_releases")]
    pub releases: Option<Vec<(String, ModRelease)>>,
    pub tags: Vec<String>,
    pub stars: i32,
}

impl ModListing {
    pub fn matching_release(
        &self,
        matches_game_version: impl Fn(&str) -> bool,
    ) -> Option<&ModRelease> {
        self.releases
            .as_ref()?
            .iter()
            .find(|(version, _)| matches_game_version(version))
            .map(|(_, release)| release)
    }
}

impl std::fmt::Display for ModListing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ModListing{{repo='{}', name='{}', internalName='{}', author='{}', lastUpdated='{}', description='{}', minGameVersion='{}', hasScripts={}, hasJava={}, stars={}}}",
            self.repo.as_deref().unwrap_or("null"),
            self.name.as_deref().unwrap_or("null"),
            self.internal_name.as_deref().unwrap_or("null"),
            self.author.as_deref().unwrap_or("null"),
            self.last_updated.as_deref().unwrap_or("null"),
            self.description.as_deref().unwrap_or("null"),
            self.min_game_version.as_deref().unwrap_or("null"),
            self.has_scripts,
            self.has_java,
            self.stars
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModRelease {
    pub id: String,
    pub version: String,
}

impl std::fmt::Display for ModRelease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ModRelease{{id='{}', version='{}'}}",
            self.id, self.version
        )
    }
}

mod ordered_releases {
    use super::ModRelease;
    use serde::de::{MapAccess, Visitor};
    use serde::ser::SerializeMap;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::fmt;

    struct Entries(Vec<(String, ModRelease)>);
    impl Serialize for Entries {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut map = serializer.serialize_map(Some(self.0.len()))?;
            for (key, value) in &self.0 {
                map.serialize_entry(key, value)?;
            }
            map.end()
        }
    }
    impl<'de> Deserialize<'de> for Entries {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            struct EntriesVisitor;
            impl<'de> Visitor<'de> for EntriesVisitor {
                type Value = Entries;
                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    f.write_str("ordered release mapping")
                }
                fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                    let mut entries = Vec::new();
                    while let Some(pair) = map.next_entry()? {
                        entries.push(pair);
                    }
                    Ok(Entries(entries))
                }
            }
            deserializer.deserialize_map(EntriesVisitor)
        }
    }
    pub fn serialize<S: Serializer>(
        value: &Option<Vec<(String, ModRelease)>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value
            .as_ref()
            .map(|entries| Entries(entries.clone()))
            .serialize(serializer)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Vec<(String, ModRelease)>>, D::Error> {
        Option::<Entries>::deserialize(deserializer).map(|value| value.map(|entries| entries.0))
    }
}
