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
