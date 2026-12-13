// Source: core/src/mindustry/audio/MusicContainer.java
use super::MusicId;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

/// Resolves an asset once, including caching a missing asset as in the Java class.
#[derive(Debug, Clone, Default)]
pub struct MusicContainer {
    pub name: String,
    cached: Option<MusicId>,
    accessed: bool,
}

impl MusicContainer {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            cached: None,
            accessed: false,
        }
    }

    pub fn get(&mut self, find_music: impl FnOnce(&str) -> Option<MusicId>) -> Option<MusicId> {
        if !self.accessed {
            self.accessed = true;
            self.cached = find_music(&self.name);
        }
        self.cached
    }
}

impl fmt::Display for MusicContainer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.name.fmt(f)
    }
}

impl Serialize for MusicContainer {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.name)
    }
}

impl<'de> Deserialize<'de> for MusicContainer {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::new)
    }
}
