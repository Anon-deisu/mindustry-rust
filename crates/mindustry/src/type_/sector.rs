// Source: core/src/mindustry/type/Sector.java
use crate::ContentId;

/// Stable reference into Planet.sectors. The Sector gameplay entity is a separate object.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SectorId {
    pub planet: ContentId,
    pub id: i32,
}
