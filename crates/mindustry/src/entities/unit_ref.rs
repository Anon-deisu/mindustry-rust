// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
//! Java object references retain identity when the network ID or owning slot changes.
use super::{Unit, entity_pool::EntityHandle};
use crate::{EntityId, world::blocks::payloads::Payload};
use std::hash::{Hash, Hasher};

#[derive(Clone, Debug)]
pub struct UnitRef {
    object_id: u64,
    identity: EntityHandle,
}
impl UnitRef {
    pub(crate) fn new(object_id: u64, id: EntityId) -> Self {
        Self {
            object_id,
            identity: EntityHandle::new(id),
        }
    }
    pub fn object_id(&self) -> u64 {
        self.object_id
    }
    pub fn id(&self) -> EntityId {
        self.identity.id()
    }
    pub(crate) fn set_id(&self, id: EntityId) {
        self.identity.set_id(id);
    }
    pub fn reference_count(&self) -> usize {
        self.identity.reference_count()
    }
}
impl PartialEq for UnitRef {
    fn eq(&self, other: &Self) -> bool {
        self.identity.ptr_eq(&other.identity)
    }
}
impl Eq for UnitRef {}
impl Hash for UnitRef {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.object_id.hash(state);
    }
}

pub(crate) fn find_in_unit<'a>(unit: &'a Unit, reference: &UnitRef) -> Option<&'a Unit> {
    if unit.object_id == reference.object_id {
        Some(unit)
    } else {
        unit.payloads
            .iter()
            .find_map(|payload| find_in_payload(payload, reference))
    }
}
pub(crate) fn find_in_payload<'a>(payload: &'a Payload, reference: &UnitRef) -> Option<&'a Unit> {
    match payload {
        Payload::Unit(payload) => find_in_unit(&payload.unit, reference),
        Payload::Build(payload) => payload
            .payloads
            .as_ref()
            .and_then(|state| state.payload())
            .and_then(|child| find_in_payload(child, reference)),
    }
}
pub(crate) fn find_in_unit_mut<'a>(
    unit: &'a mut Unit,
    reference: &UnitRef,
) -> Option<&'a mut Unit> {
    if unit.object_id == reference.object_id {
        Some(unit)
    } else {
        unit.payloads
            .iter_mut()
            .find_map(|payload| find_in_payload_mut(payload, reference))
    }
}
pub(crate) fn find_in_payload_mut<'a>(
    payload: &'a mut Payload,
    reference: &UnitRef,
) -> Option<&'a mut Unit> {
    match payload {
        Payload::Unit(payload) => find_in_unit_mut(&mut payload.unit, reference),
        Payload::Build(payload) => payload
            .payloads
            .as_mut()
            .and_then(|state| state.payload_mut())
            .and_then(|child| find_in_payload_mut(child, reference)),
    }
}
