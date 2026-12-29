// Source: core/src/mindustry/entities/comp/OwnerComp.java
// Source: core/src/mindustry/entities/comp/BulletComp.java
use crate::{
    entities::{UnitRef, entity_pool::EntityHandle},
    world::BuildingRef,
};

/// OwnerComp's one nullable field is stored directly in the generated body.
pub type OwnerComp = Option<OwnerRef>;

/// Entityc identities accepted by BulletType.create, including logic-spawned bullets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnerRef {
    Unit(UnitRef),
    Building(BuildingRef),
    Bullet(EntityHandle),
}
impl From<UnitRef> for OwnerRef {
    fn from(unit: UnitRef) -> Self {
        Self::Unit(unit)
    }
}
impl From<BuildingRef> for OwnerRef {
    fn from(building: BuildingRef) -> Self {
        Self::Building(building)
    }
}
