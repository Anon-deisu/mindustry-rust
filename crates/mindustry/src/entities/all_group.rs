// Source: core/src/mindustry/entities/EntityGroup.java
// Source: core/src/mindustry/entities/GroupDefs.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: Arc/arc-core/src/arc/struct/Seq.java
//! Groups.all is the one mixed update sequence. It has no ID mapping: two
//! allocations with the same network ID occupy distinct insertion-order slots.
use super::{
    comp::LaunchCore,
    entity_pool::EntityHandle,
    sync_group::{EntityReferenceGroup, GroupEntity},
};
use crate::EntityId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AllEntity {
    Fire(EntityHandle),
    Puddle(EntityHandle),
    Weather(EntityHandle),
    Decal(EntityHandle),
    LaunchCore(LaunchCore),
    LaunchPayload(EntityHandle),
    WorldLabel(EntityHandle),
}

impl AllEntity {
    pub fn id(&self) -> EntityId {
        match self {
            Self::LaunchCore(core) => core.id(),
            Self::Fire(reference)
            | Self::Puddle(reference)
            | Self::Weather(reference)
            | Self::Decal(reference)
            | Self::LaunchPayload(reference)
            | Self::WorldLabel(reference) => reference.id(),
        }
    }
}

impl GroupEntity for AllEntity {
    const MAPPING: bool = false;

    fn id(&self) -> EntityId {
        Self::id(self)
    }
}

pub type AllGroup = EntityReferenceGroup<AllEntity>;
