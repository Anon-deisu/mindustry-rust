// Source: core/src/mindustry/ctype/Content.java
//! Retained resource, Block, UnitType, Weather and TeamEntry values carry their
//! original identity. Only unmigrated content families use ordinal metadata.
use super::{ContentKey, ContentRef};

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum ContentValue {
    Item(ContentRef),
    Liquid(ContentRef),
    Status(ContentRef),
    Block(ContentRef),
    Unit(ContentRef),
    Weather(ContentRef),
    TeamEntry(ContentRef),
    Other(ContentKey),
}

impl crate::arc::structs::object_set::JavaHash for ContentValue {
    fn java_hash_code(&self) -> i32 {
        use crate::arc::structs::object_set::JavaHash;
        match self {
            Self::Item(value) | Self::Liquid(value) | Self::Status(value)
            | Self::Block(value) | Self::Unit(value) | Self::Weather(value)
            | Self::TeamEntry(value) => value.java_hash_code(),
            // Legacy families already use declaration keys as their native
            // equality identity. Canonical families above use identity hashes.
            Self::Other(key) => ((key.content_type as i32) << 16) | i32::from(key.id as u16),
        }
    }
}

impl ContentValue {
    /// Stable declaration metadata for existing ordinal-based resolver boundaries.
    pub fn key(&self) -> ContentKey {
        match self {
            Self::Item(reference) | Self::Liquid(reference) | Self::Status(reference) | Self::Block(reference) | Self::Unit(reference) | Self::Weather(reference) | Self::TeamEntry(reference) => reference.key(),
            Self::Other(key) => *key,
        }
    }
    /// Current public Content.id metadata used by Java serializers and comparisons.
    pub fn public_key(&self) -> ContentKey {
        match self {
            Self::Item(reference) | Self::Liquid(reference) | Self::Status(reference) | Self::Block(reference) | Self::Unit(reference) | Self::Weather(reference) | Self::TeamEntry(reference) => reference.public_key(),
            Self::Other(key) => *key,
        }
    }

}
