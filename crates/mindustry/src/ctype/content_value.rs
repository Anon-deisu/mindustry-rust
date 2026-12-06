// Source: core/src/mindustry/ctype/Content.java
//! Blocks and UnitTypes retain the original object; other content keeps its
//! existing representation until its own owner migration.
use super::{ContentKey, ContentRef};

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum ContentValue {
    Block(ContentRef),
    Unit(ContentRef),
    Weather(ContentRef),
    TeamEntry(ContentRef),
    Other(ContentKey),
}

impl ContentValue {
    /// Loader/wire/report metadata, never a resolver for an original content body.
    pub fn key(&self) -> ContentKey {
        match self {
            Self::Block(reference) | Self::Unit(reference) | Self::Weather(reference) | Self::TeamEntry(reference) => reference.key(),
            Self::Other(key) => *key,
        }
    }
}
