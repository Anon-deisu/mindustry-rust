// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadSource.java
use crate::{ContentId, ctype::{ContentKey, ContentRef, ContentType}};

/// Block payload selections retain their original content object. Unit
/// definition ownership remains in UnitWorld in this migration window.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PayloadContent {
    Block(ContentRef),
    Unit(ContentRef),
    /// Non-Block content retains its existing loader-key representation.
    Other(ContentKey),
}

impl PayloadContent {
    pub fn content_type(&self) -> ContentType {
        match self {
            Self::Block(_) => ContentType::Block,
            Self::Unit(_) => ContentType::Unit,
            Self::Other(key) => key.content_type,
        }
    }

    /// Content ordinals are used only at the save/network boundary.
    pub fn wire_id(&self) -> ContentId {
        match self {
            Self::Block(reference) => reference.id(),
            Self::Unit(reference) => reference.id(),
            Self::Other(key) => key.id,
        }
    }
}
