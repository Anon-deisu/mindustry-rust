// Source: core/src/mindustry/entities/GroupDefs.java
// Source: core/src/mindustry/entities/EntityGroup.java
//! Groups.unit keeps insertion-order object references independently of its ID map.
use super::{
    Unit, UnitRef,
    sync_group::{EntityReferenceGroup, GroupEntity},
};
use crate::EntityId;
use std::collections::BTreeMap;

impl GroupEntity for UnitRef {
    const MAPPING: bool = true;

    fn id(&self) -> EntityId {
        self.id()
    }
}

pub type UnitGroup = EntityReferenceGroup<UnitRef>;

/// Group-owned units reside in the ordinary owning map or its displaced-object
/// store. A reused network ID never changes the object selected by this handle.
pub(crate) fn resolve_group_unit<'a>(
    units: &'a BTreeMap<EntityId, Unit>,
    retired: &'a BTreeMap<u64, Unit>,
    reference: &UnitRef,
) -> &'a Unit {
    match units.get(&reference.id()) {
        Some(unit) if unit.reference == *reference => unit,
        _ => &retired[&reference.object_id()],
    }
}

pub(crate) fn resolve_group_unit_mut<'a>(
    units: &'a mut BTreeMap<EntityId, Unit>,
    retired: &'a mut BTreeMap<u64, Unit>,
    reference: &UnitRef,
) -> &'a mut Unit {
    match units.get_mut(&reference.id()) {
        Some(unit) if unit.reference == *reference => unit,
        _ => retired.get_mut(&reference.object_id()).unwrap(),
    }
}
