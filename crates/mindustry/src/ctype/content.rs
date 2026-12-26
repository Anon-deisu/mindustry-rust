// Source: core/src/mindustry/ctype/Content.java
use super::ContentType;
use crate::ContentId;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ContentKey {
    pub content_type: ContentType,
    pub id: ContentId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ModOrigin {
    Mod { name: String, display_name: String },
    DataPatch,
}

#[derive(Clone, Debug, Default)]
pub struct ModContentInfo {
    pub origin: Option<ModOrigin>,
    pub source_file: Option<PathBuf>,
    pub error: Option<String>,
    pub base_error: Option<String>,
    pub asset: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Content {
    pub id: ContentId,
    pub content_type: ContentType,
    pub minfo: ModContentInfo,
    pub removed: bool,
}

impl Content {
    /// The content loader assigns IDs before constructing an object.
    pub fn new(id: ContentId, content_type: ContentType) -> Self {
        Self {
            id,
            content_type,
            minfo: ModContentInfo::default(),
            removed: false,
        }
    }
    pub fn key(&self) -> ContentKey {
        ContentKey {
            content_type: self.content_type,
            id: self.id,
        }
    }
    pub fn has_errored(&self) -> bool {
        self.minfo.error.is_some()
    }
    pub fn is_vanilla(&self) -> bool {
        self.minfo.origin.is_none()
    }
    pub fn is_modded(&self) -> bool {
        !self.is_vanilla()
    }
    pub fn is_patch_content(&self) -> bool {
        matches!(self.minfo.origin, Some(ModOrigin::DataPatch))
    }
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        self.id.cmp(&other.id)
    }
}

impl std::fmt::Display for Content {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}#{}", self.content_type, self.id)
    }
}
