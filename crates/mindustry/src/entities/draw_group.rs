// Source: core/src/mindustry/entities/GroupDefs.java
// Source: core/src/mindustry/entities/EntityGroup.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
//! The one mixed Groups.draw sequence. Membership retains the original
//! allocation, including when another entity receives the same network ID.
use super::{
    UnitRef,
    comp::LaunchCore,
    entity_pool::EntityHandle,
    sync_group::{EntityReferenceGroup, GroupEntity},
};
use crate::EntityId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DrawEntity {
    Unit(UnitRef),
    Bullet(EntityHandle),
    Effect(EntityHandle),
    Player(EntityHandle),
    Fire(EntityHandle),
    Puddle(EntityHandle),
    Decal(EntityHandle),
    LaunchCore(LaunchCore),
    LaunchPayload(EntityHandle),
    WorldLabel(EntityHandle),
    Weather(EntityHandle),
}

impl DrawEntity {
    pub fn id(&self) -> EntityId {
        match self {
            Self::Unit(reference) => reference.id(),
            Self::LaunchCore(core) => core.id(),
            Self::Bullet(reference)
            | Self::Effect(reference)
            | Self::Player(reference)
            | Self::Fire(reference)
            | Self::Puddle(reference)
            | Self::Decal(reference)
            | Self::LaunchPayload(reference)
            | Self::WorldLabel(reference)
            | Self::Weather(reference) => reference.id(),
        }
    }
}

impl GroupEntity for DrawEntity {
    // GroupDefs.draw has no IntMap; order and removals are allocation-based.
    const MAPPING: bool = false;

    fn id(&self) -> EntityId {
        Self::id(self)
    }
}

pub type DrawGroup = EntityReferenceGroup<DrawEntity>;
