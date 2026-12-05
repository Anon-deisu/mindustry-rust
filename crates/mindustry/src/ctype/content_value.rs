// Source: core/src/mindustry/ctype/Content.java
//! Runtime content values: Blocks retain the original object; other content
//! keeps the current representation until its own owner migration.
use super::{ContentKey, ContentRef};

#[derive(Clone, Debug, Eq, PartialEq, Hash)]
pub enum ContentValue {
    Block(ContentRef),
    Other(ContentKey),
}

impl ContentValue {
    /// Loader/wire/report metadata, never a resolver for the original Block body.
    pub fn key(&self) -> ContentKey {
        match self {
            Self::Block(reference) => reference.key(),
            Self::Other(key) => *key,
        }
    }
}
