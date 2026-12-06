// Source: core/src/mindustry/ctype/Content.java
use super::ContentType;
use crate::ContentId;
use std::{
    hash::{Hash, Hasher},
    path::PathBuf,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

static NEXT_CONTENT_OBJECT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
struct ContentIdentity {
    object_id: u64,
    declared_name: OnceLock<String>,
}

/// Strong identity token for a canonical content object. The lookup key is not its hash or equality.
#[derive(Clone, Debug)]
pub struct ContentRef {
    key: ContentKey,
    identity: Arc<ContentIdentity>,
}
impl ContentRef {
    pub fn key(&self) -> ContentKey {
        self.key
    }
    pub fn id(&self) -> ContentId {
        self.key.id
    }
    pub fn object_id(&self) -> u64 {
        self.identity.object_id
    }
    /// The original final MappableContent name, independent of loader membership.
    pub fn declared_name(&self) -> &str {
        self.identity.declared_name.get().unwrap()
    }
    /// Native object identity hash. Java does not specify the numeric value across runtimes.
    pub fn identity_hash(&self) -> i32 {
        self.identity.object_id as i32
    }
}
impl PartialEq for ContentRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.identity, &other.identity)
    }
}
impl Eq for ContentRef {}
impl Hash for ContentRef {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.identity.object_id.hash(state);
    }
}
impl crate::arc::structs::object_set::JavaHash for ContentRef {
    fn java_hash_code(&self) -> i32 {
        self.identity_hash()
    }
}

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
    pub asset: Option<crate::modding::data::AssetRef>,
}

#[derive(Clone, Debug)]
pub struct Content {
    pub id: ContentId,
    pub content_type: ContentType,
    pub minfo: ModContentInfo,
    pub removed: bool,
    identity: Arc<ContentIdentity>,
}

impl Content {
    /// The content loader assigns IDs before constructing an object.
    pub fn new(id: ContentId, content_type: ContentType) -> Self {
        Self {
            id,
            content_type,
            minfo: ModContentInfo::default(),
            removed: false,
            identity: Arc::new(ContentIdentity {
                object_id: NEXT_CONTENT_OBJECT.fetch_add(1, Ordering::Relaxed),
                declared_name: OnceLock::new(),
            }),
        }
    }
    /// Called once by the original MappableContent constructor.
    pub(crate) fn bind_mappable_name(&self, name: String) {
        self.identity.declared_name.set(name).unwrap();
    }
    pub fn key(&self) -> ContentKey {
        ContentKey {
            content_type: self.content_type,
            id: self.id,
        }
    }
    pub fn reference(&self) -> ContentRef {
        ContentRef {
            key: self.key(),
            identity: self.identity.clone(),
        }
    }
    /// Counts the original identity's owners without creating a temporary handle.
    pub fn reference_count(&self) -> usize {
        Arc::strong_count(&self.identity)
    }
    /// Reads the original token without constructing an additional identity handle.
    pub fn object_id(&self) -> u64 {
        self.identity.object_id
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
