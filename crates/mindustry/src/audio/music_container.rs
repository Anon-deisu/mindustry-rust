// Source: core/src/mindustry/audio/MusicContainer.java
use super::MusicId;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// Resolves an asset once, including caching a missing asset as in the Java class.
#[derive(Debug, Clone)]
pub struct MusicContainer {
    pub name: Option<String>,
    cached: Option<MusicId>,
    accessed: bool,
}

impl MusicContainer {
    pub fn new(name: impl Into<String>) -> Self {
        Self::from_nullable(Some(name.into()))
    }

    pub fn from_nullable(name: Option<String>) -> Self {
        Self {
            name,
            cached: None,
            accessed: false,
        }
    }

    pub fn get(&mut self, find_music: impl FnOnce(&str) -> Option<MusicId>) -> Option<MusicId> {
        if !self.accessed {
            self.accessed = true;
            self.cached = self.name.as_deref().and_then(find_music);
        }
        self.cached
    }
}

impl Default for MusicContainer {
    fn default() -> Self {
        Self::new("")
    }
}

impl fmt::Display for MusicContainer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.name {
            Some(name) => name.fmt(f),
            None => f.write_str("null"),
        }
    }
}

impl Serialize for MusicContainer {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.name.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for MusicContainer {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        // JsonIO's MusicContainer serializer uses an empty name for every
        // non-string JSON value. UI construction can still retain a null name.
        Ok(Self::new(match value {
            serde_json::Value::String(name) => name,
            _ => String::new(),
        }))
    }
}
