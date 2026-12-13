// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: Arc/arc-core/src/arc/struct/ObjectSet.java
//! Building references resolve canonical bodies independently of payload wrappers.
use super::{Building, blocks::payloads::{BuildingOwnedState, runtime::PayloadState}};
use crate::{
    EntityId,
    core::World,
    entities::{Unit, UnitWorld, comp::block_unit_comp::BlockUnitComp, entity_pool::EntityHandle},
};
use std::{collections::BTreeMap, hash::{Hash, Hasher}};

#[derive(Clone, Debug)]
pub struct BuildingRef {
    object_id: u64,
    identity: EntityHandle,
}

impl BuildingRef {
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
    pub fn current_id(&self) -> EntityId {
        self.identity.id()
    }
    pub(crate) fn set_id(&self, id: EntityId) {
        self.identity.set_id(id);
    }
    pub fn reference_count(&self) -> usize {
        self.identity.reference_count()
    }
    /// Rust allocation identity hash, independent of the generated entity ID.
    /// Java Object does not specify a reproducible numeric identity hash.
    pub fn identity_hash(&self) -> i32 {
        self.object_id as i32
    }
}
impl PartialEq for BuildingRef {
    fn eq(&self, other: &Self) -> bool {
        self.identity.ptr_eq(&other.identity)
    }
}
impl Eq for BuildingRef {}
impl Hash for BuildingRef {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.object_id.hash(state);
    }
}
impl crate::arc::structs::object_set::JavaHash for BuildingRef {
    fn java_hash_code(&self) -> i32 {
        self.identity_hash()
    }
}

/// Borrowed canonical owners. Payload fields contain wrapper references, not
/// alternative Building bodies; they do not participate in body resolution.
pub struct BuildingRefParts<'a> {
    pub buildings: &'a BTreeMap<EntityId, Building>,
    pub retired_buildings: &'a BTreeMap<u64, BuildingOwnedState>,
    pub payloads: &'a BTreeMap<EntityId, PayloadState>,
    pub units: &'a BTreeMap<EntityId, Unit>,
    pub block_units: &'a BTreeMap<EntityId, BlockUnitComp>,
    pub retired_units: &'a BTreeMap<u64, Unit>,
}

impl<'a> BuildingRefParts<'a> {
    pub fn resolve(
        &self,
        reference: &BuildingRef,
        detached_buildings: &[&'a Building],
        _detached_units: &[&'a Unit],
        detached_payloads: &[&'a BuildingOwnedState],
    ) -> &'a Building {
        detached_buildings
            .iter()
            .copied()
            .find(|build| build.reference == *reference)
            .or_else(|| {
                detached_payloads
                    .iter()
                    .find_map(|state| find_in_build_payload(state, reference))
                    .map(|state| &state.build)
            })
            .or_else(|| {
                self.buildings
                    .values()
                    .find(|build| build.reference == *reference)
            })
            .or_else(|| self.find_payload(reference).map(|state| &state.build))
            .unwrap()
    }

    /// Original complete non-live Building state, keyed by allocation identity.
    pub fn find_payload(&self, reference: &BuildingRef) -> Option<&'a BuildingOwnedState> {
        self.retired_buildings.get(&reference.object_id())
    }
}

pub struct BuildingRefPartsMut<'a> {
    pub buildings: &'a mut BTreeMap<EntityId, Building>,
    pub retired_buildings: &'a mut BTreeMap<u64, BuildingOwnedState>,
    pub payloads: &'a mut BTreeMap<EntityId, PayloadState>,
    pub units: &'a mut BTreeMap<EntityId, Unit>,
    pub block_units: &'a mut BTreeMap<EntityId, BlockUnitComp>,
    pub retired_units: &'a mut BTreeMap<u64, Unit>,
}

impl<'a> BuildingRefPartsMut<'a> {
    pub fn find_payload(
        self,
        reference: &BuildingRef,
        _detached_unit: Option<&'a mut Unit>,
        detached_payload: Option<&'a mut BuildingOwnedState>,
    ) -> Option<&'a mut BuildingOwnedState> {
        if let Some(state) = detached_payload {
            if state.build.reference == *reference {
                return Some(state);
            }
        }
        self.retired_buildings.get_mut(&reference.object_id())
    }
    pub fn resolve(
        self,
        reference: &BuildingRef,
        detached: Option<&'a mut Building>,
    ) -> &'a mut Building {
        self.resolve_with_detached(reference, detached, None, None)
    }
    pub fn resolve_with_detached(
        self,
        reference: &BuildingRef,
        detached_building: Option<&'a mut Building>,
        _detached_unit: Option<&'a mut Unit>,
        detached_payload: Option<&'a mut BuildingOwnedState>,
    ) -> &'a mut Building {
        if let Some(building) = detached_building {
            if building.reference == *reference {
                return building;
            }
        }
        if let Some(state) = detached_payload {
            if state.build.reference == *reference {
                return &mut state.build;
            }
        }
        for building in self.buildings.values_mut() {
            if building.reference == *reference {
                return building;
            }
        }
        &mut self.retired_buildings.get_mut(&reference.object_id()).unwrap().build
    }
}

impl World {
    /// Removal releases world membership, not the original Building object.
    pub fn retain_removed_building(&mut self, state: BuildingOwnedState) {
        self.retired_buildings.insert(state.build.object_id, state);
    }
    pub fn building_owned_state(&self, reference: &BuildingRef) -> Option<&BuildingOwnedState> {
        self.retired_buildings.get(&reference.object_id())
    }
    pub fn building_owned_state_mut(
        &mut self,
        reference: &BuildingRef,
    ) -> Option<&mut BuildingOwnedState> {
        self.retired_buildings.get_mut(&reference.object_id())
    }
    pub fn building_ref_parts<'a>(&'a self, units: &'a UnitWorld) -> BuildingRefParts<'a> {
        BuildingRefParts {
            buildings: &self.buildings,
            retired_buildings: &self.retired_buildings,
            payloads: &self.payloads.states,
            units: &units.units,
            block_units: &units.block_units,
            retired_units: &units.retired_units,
        }
    }
    pub fn building_ref_parts_mut<'a>(
        &'a mut self,
        units: &'a mut UnitWorld,
    ) -> BuildingRefPartsMut<'a> {
        BuildingRefPartsMut {
            buildings: &mut self.buildings,
            retired_buildings: &mut self.retired_buildings,
            payloads: &mut self.payloads.states,
            units: &mut units.units,
            block_units: &mut units.block_units,
            retired_units: &mut units.retired_units,
        }
    }
    pub fn resolve_building_ref<'a>(
        &'a self,
        units: &'a UnitWorld,
        reference: &BuildingRef,
        detached: Option<&'a Building>,
    ) -> &'a Building {
        self.building_ref_parts(units)
            .resolve(reference, detached.as_slice(), &[], &[])
    }
    pub fn resolve_building_ref_with_detached<'a>(
        &'a self,
        units: &'a UnitWorld,
        reference: &BuildingRef,
        detached_buildings: &[&'a Building],
        detached_units: &[&'a Unit],
        detached_payloads: &[&'a BuildingOwnedState],
    ) -> &'a Building {
        self.building_ref_parts(units).resolve(
            reference, detached_buildings, detached_units, detached_payloads,
        )
    }
    pub fn resolve_building_ref_mut<'a>(
        &'a mut self,
        units: &'a mut UnitWorld,
        reference: &BuildingRef,
        detached: Option<&'a mut Building>,
    ) -> &'a mut Building {
        self.building_ref_parts_mut(units).resolve(reference, detached)
    }
    pub fn resolve_building_ref_mut_with_detached<'a>(
        &'a mut self,
        units: &'a mut UnitWorld,
        reference: &BuildingRef,
        detached_building: Option<&'a mut Building>,
        detached_unit: Option<&'a mut Unit>,
        detached_payload: Option<&'a mut BuildingOwnedState>,
    ) -> &'a mut Building {
        self.building_ref_parts_mut(units).resolve_with_detached(
            reference, detached_building, detached_unit, detached_payload,
        )
    }
}

/// Tests the explicitly detached complete state, without walking wrapper fields.
pub fn find_in_build_payload<'a>(
    state: &'a BuildingOwnedState,
    reference: &BuildingRef,
) -> Option<&'a BuildingOwnedState> {
    (state.build.reference == *reference).then_some(state)
}
pub fn find_in_build_payload_mut<'a>(
    state: &'a mut BuildingOwnedState,
    reference: &BuildingRef,
) -> Option<&'a mut BuildingOwnedState> {
    (state.build.reference == *reference).then_some(state)
}
pub fn find_carried<'a>(
    world: &'a World,
    _units: &'a UnitWorld,
    reference: &BuildingRef,
) -> Option<&'a BuildingOwnedState> {
    world.building_owned_state(reference)
}

/// Canonical non-live owning slot, independent of every wrapper/holder edge.
pub struct BuildingPayloadLocation {
    object_id: u64,
}

pub fn take_carried(
    world: &mut World,
    _units: &mut UnitWorld,
    reference: &BuildingRef,
) -> Option<(BuildingOwnedState, BuildingPayloadLocation)> {
    let object_id = reference.object_id();
    let state = world.retired_buildings.remove(&object_id)?;
    Some((state, BuildingPayloadLocation { object_id }))
}
impl BuildingPayloadLocation {
    pub fn restore(
        self,
        world: &mut World,
        _units: &mut UnitWorld,
        state: BuildingOwnedState,
    ) {
        world.retired_buildings.insert(self.object_id, state);
    }
}

pub enum BuildingRefTarget<'a> {
    Live(EntityId),
    Payload(&'a mut BuildingOwnedState),
}

/// Borrows the canonical receiver together with its original subclass states.
/// No wrapper/holder edge is removed while the receiver is detached for callbacks.
pub fn with_building_ref<R>(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    action: impl FnOnce(BuildingRefTarget<'_>, &mut World, &mut UnitWorld) -> R,
) -> R {
    if let Some(id) = world
        .buildings
        .iter()
        .find_map(|(&id, build)| (build.reference == *reference).then_some(id))
    {
        return action(BuildingRefTarget::Live(id), world, units);
    }
    let (mut state, location) = take_carried(world, units, reference).unwrap();
    let result = action(BuildingRefTarget::Payload(&mut state), world, units);
    location.restore(world, units, state);
    result
}

/// The Unit remains a separately detached receiver; its wrappers never own
/// the Building body being borrowed from the canonical non-live store.
pub fn with_building_ref_detached<R>(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    detached: Option<&mut Unit>,
    action: impl FnOnce(BuildingRefTarget<'_>, &mut World, &mut UnitWorld, Option<&mut Unit>) -> R,
) -> R {
    with_building_ref(world, units, reference, |target, world, units| {
        action(target, world, units, detached)
    })
}
