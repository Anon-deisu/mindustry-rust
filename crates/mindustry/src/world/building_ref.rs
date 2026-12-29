// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: Arc/arc-core/src/arc/struct/ObjectSet.java
//! Building references follow the one owned object through removal and payload transfer.
use super::{
    Building,
    blocks::payloads::{
        BuildPayload, Payload,
        runtime::{PayloadSlot, PayloadState},
    },
};
use crate::{
    EntityId, TilePosition,
    core::World,
    entities::{Unit, UnitWorld, comp::block_unit_comp::BlockUnitComp},
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    hash::{Hash, Hasher},
    rc::Rc,
};

#[derive(Debug)]
struct BuildingIdentity {
    id: Cell<EntityId>,
    tile: Cell<(TilePosition, Option<u64>)>,
    indexer_build_index: Cell<usize>,
    indexer_build_type_index: Cell<usize>,
    was_damaged: Cell<bool>,
}

#[derive(Clone, Debug)]
pub struct BuildingRef {
    object_id: u64,
    identity: Rc<BuildingIdentity>,
}

impl BuildingRef {
    pub(crate) fn new(object_id: u64, id: EntityId) -> Self {
        Self {
            object_id,
            identity: Rc::new(BuildingIdentity {
                id: Cell::new(id),
                tile: Cell::new((0, None)),
                indexer_build_index: Cell::new(0),
                indexer_build_type_index: Cell::new(0),
                was_damaged: Cell::new(false),
            }),
        }
    }
    pub fn object_id(&self) -> u64 {
        self.object_id
    }
    pub fn id(&self) -> EntityId {
        self.identity.id.get()
    }
    pub fn current_id(&self) -> EntityId {
        self.id()
    }
    pub(crate) fn set_id(&self, id: EntityId) {
        self.identity.id.set(id);
    }
    pub(crate) fn indexer_build_index(&self) -> &Cell<usize> {
        &self.identity.indexer_build_index
    }
    pub(crate) fn indexer_build_type_index(&self) -> &Cell<usize> {
        &self.identity.indexer_build_type_index
    }
    pub(crate) fn was_damaged(&self) -> &Cell<bool> {
        &self.identity.was_damaged
    }
    /// A live index entry denotes this placed building, not another object
    /// that may have held the same entity ID.
    pub(crate) fn placed<'a>(&self, buildings: &'a BTreeMap<EntityId, Building>) -> &'a Building {
        buildings
            .get(&self.id())
            .filter(|building| building.reference == *self)
            .unwrap()
    }
    pub(crate) fn placed_mut<'a>(
        &self,
        buildings: &'a mut BTreeMap<EntityId, Building>,
    ) -> &'a mut Building {
        buildings
            .get_mut(&self.id())
            .filter(|building| building.reference == *self)
            .unwrap()
    }
    /// TextureHolder writes Building.pos() at save time, including a building
    /// that has moved as a payload since a marker captured its reference.
    pub fn pos(&self) -> TilePosition {
        self.identity.tile.get().0
    }
    pub(super) fn tile_object_id(&self) -> Option<u64> {
        self.identity.tile.get().1
    }
    pub(super) fn bind_tile(&self, tile: &super::TileRef) {
        self.identity.tile.set((tile.pos(), Some(tile.object_id())));
    }
    pub fn reference_count(&self) -> usize {
        Rc::strong_count(&self.identity)
    }
    /// Rust allocation identity hash, independent of the generated entity ID.
    /// Java Object does not specify a reproducible numeric identity hash.
    pub fn identity_hash(&self) -> i32 {
        self.object_id as i32
    }
}
impl PartialEq for BuildingRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.identity, &other.identity)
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

/// Borrowed canonical owners. Runtime adapters can split their existing World
/// and UnitWorld borrows without registering another object store.
pub struct BuildingRefParts<'a> {
    pub buildings: &'a BTreeMap<EntityId, Building>,
    pub retired_buildings: &'a BTreeMap<u64, BuildPayload>,
    pub payloads: &'a BTreeMap<EntityId, PayloadState>,
    pub units: &'a BTreeMap<EntityId, Unit>,
    pub block_units: &'a BTreeMap<EntityId, BlockUnitComp>,
    pub retired_units: &'a BTreeMap<u64, Unit>,
}

impl<'a> BuildingRefParts<'a> {
    /// Resolves a reference when it may have gone stale. Building proximity
    /// lists can briefly retain an object after its tile has been removed;
    /// Java skips that null entry while collecting power connections.
    pub fn try_resolve(&self, reference: &BuildingRef) -> Option<&'a Building> {
        self.buildings
            .values()
            .find(|build| build.reference == *reference)
            .or_else(|| self.find_payload(reference).map(|payload| &payload.build))
    }

    pub fn resolve(
        &self,
        reference: &BuildingRef,
        detached_buildings: &[&'a Building],
        detached_units: &[&'a Unit],
        detached_payloads: &[&'a BuildPayload],
    ) -> &'a Building {
        detached_buildings
            .iter()
            .copied()
            .find(|build| build.reference == *reference)
            .or_else(|| {
                detached_payloads
                    .iter()
                    .find_map(|payload| find_in_build_payload(payload, reference))
                    .map(|payload| &payload.build)
            })
            .or_else(|| {
                detached_units
                    .iter()
                    .find_map(|unit| find_in_unit(unit, reference))
                    .map(|payload| &payload.build)
            })
            .or_else(|| {
                self.buildings
                    .values()
                    .find(|build| build.reference == *reference)
            })
            .or_else(|| self.find_payload(reference).map(|payload| &payload.build))
            .expect("Referenced Building object must remain in its canonical owning slot")
    }

    /// A placed Building lives in World; every other owned building has its
    /// complete subclass-state bundle, including permanently removed objects.
    pub fn find_payload(&self, reference: &BuildingRef) -> Option<&'a BuildPayload> {
        self.units
            .values()
            .chain(self.block_units.values().map(|proxy| &proxy.unit))
            .chain(self.retired_units.values())
            .find_map(|unit| find_in_unit(unit, reference))
            .or_else(|| {
                self.payloads
                    .values()
                    .find_map(|state| find_in_state(state, reference))
            })
            .or_else(|| {
                self.retired_buildings
                    .values()
                    .find_map(|payload| find_in_build_payload(payload, reference))
            })
    }
}

pub struct BuildingRefPartsMut<'a> {
    pub buildings: &'a mut BTreeMap<EntityId, Building>,
    pub retired_buildings: &'a mut BTreeMap<u64, BuildPayload>,
    pub payloads: &'a mut BTreeMap<EntityId, PayloadState>,
    pub units: &'a mut BTreeMap<EntityId, Unit>,
    pub block_units: &'a mut BTreeMap<EntityId, BlockUnitComp>,
    pub retired_units: &'a mut BTreeMap<u64, Unit>,
}

impl<'a> BuildingRefPartsMut<'a> {
    pub fn find_payload(
        self,
        reference: &BuildingRef,
        detached_unit: Option<&'a mut Unit>,
        detached_payload: Option<&'a mut BuildPayload>,
    ) -> Option<&'a mut BuildPayload> {
        if let Some(unit) = detached_unit {
            if let Some(payload) = find_in_unit_mut(unit, reference) {
                return Some(payload);
            }
        }
        if let Some(payload) = detached_payload {
            if let Some(payload) = find_in_build_payload_mut(payload, reference) {
                return Some(payload);
            }
        }
        for unit in self
            .units
            .values_mut()
            .chain(self.block_units.values_mut().map(|proxy| &mut proxy.unit))
            .chain(self.retired_units.values_mut())
        {
            if let Some(payload) = find_in_unit_mut(unit, reference) {
                return Some(payload);
            }
        }
        for state in self.payloads.values_mut() {
            if let Some(payload) = find_in_state_mut(state, reference) {
                return Some(payload);
            }
        }
        self.retired_buildings
            .values_mut()
            .find_map(|payload| find_in_build_payload_mut(payload, reference))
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
        detached_unit: Option<&'a mut Unit>,
        detached_payload: Option<&'a mut BuildPayload>,
    ) -> &'a mut Building {
        if let Some(building) = detached_building {
            if building.reference == *reference {
                return building;
            }
        }
        if let Some(unit) = detached_unit {
            if let Some(payload) = find_in_unit_mut(unit, reference) {
                return &mut payload.build;
            }
        }
        if let Some(payload) = detached_payload {
            if let Some(payload) = find_in_build_payload_mut(payload, reference) {
                return &mut payload.build;
            }
        }
        for building in self.buildings.values_mut() {
            if building.reference == *reference {
                return building;
            }
        }
        for unit in self
            .units
            .values_mut()
            .chain(self.block_units.values_mut().map(|proxy| &mut proxy.unit))
            .chain(self.retired_units.values_mut())
        {
            if let Some(payload) = find_in_unit_mut(unit, reference) {
                return &mut payload.build;
            }
        }
        for state in self.payloads.values_mut() {
            if let Some(payload) = find_in_state_mut(state, reference) {
                return &mut payload.build;
            }
        }
        for payload in self.retired_buildings.values_mut() {
            if let Some(payload) = find_in_build_payload_mut(payload, reference) {
                return &mut payload.build;
            }
        }
        panic!("Referenced Building object must remain in its canonical owning slot")
    }
}

/// World-owned objects only: in-world placement, retained buildings and their
/// nested payloads. Unit-held targets use BuildingRefParts and the actual UnitWorld.
pub(crate) fn world_owned_payload<'a>(
    world: &'a World,
    reference: &BuildingRef,
) -> Option<&'a BuildPayload> {
    world
        .retired_buildings
        .values()
        .find_map(|payload| find_in_build_payload(payload, reference))
        .or_else(|| {
            world
                .payloads
                .states
                .values()
                .find_map(|state| find_in_state(state, reference))
        })
}

pub(crate) fn world_owned_building<'a>(
    world: &'a World,
    reference: &BuildingRef,
) -> &'a Building {
    if let Some(building) = world
        .buildings
        .get(&reference.id())
        .filter(|build| build.reference == *reference)
    {
        return building;
    }
    &world_owned_payload(world, reference).unwrap().build
}

impl World {
    /// Removal releases world membership, not the referenced Java object.
    pub fn retain_removed_building(&mut self, payload: BuildPayload) {
        self.retired_buildings
            .insert(payload.build.object_id, payload);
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
        detached_payloads: &[&'a BuildPayload],
    ) -> &'a Building {
        self.building_ref_parts(units).resolve(
            reference,
            detached_buildings,
            detached_units,
            detached_payloads,
        )
    }
    pub fn resolve_building_ref_mut<'a>(
        &'a mut self,
        units: &'a mut UnitWorld,
        reference: &BuildingRef,
        detached: Option<&'a mut Building>,
    ) -> &'a mut Building {
        self.building_ref_parts_mut(units)
            .resolve(reference, detached)
    }
    pub fn resolve_building_ref_mut_with_detached<'a>(
        &'a mut self,
        units: &'a mut UnitWorld,
        reference: &BuildingRef,
        detached_building: Option<&'a mut Building>,
        detached_unit: Option<&'a mut Unit>,
        detached_payload: Option<&'a mut BuildPayload>,
    ) -> &'a mut Building {
        self.building_ref_parts_mut(units).resolve_with_detached(
            reference,
            detached_building,
            detached_unit,
            detached_payload,
        )
    }
}

pub fn find_in_unit<'a>(unit: &'a Unit, reference: &BuildingRef) -> Option<&'a BuildPayload> {
    unit.payloads
        .iter()
        .find_map(|payload| find_in_payload(payload, reference))
}
pub fn find_in_unit_mut<'a>(
    unit: &'a mut Unit,
    reference: &BuildingRef,
) -> Option<&'a mut BuildPayload> {
    unit.payloads
        .iter_mut()
        .find_map(|payload| find_in_payload_mut(payload, reference))
}
pub fn find_in_payload<'a>(
    payload: &'a Payload,
    reference: &BuildingRef,
) -> Option<&'a BuildPayload> {
    match payload {
        Payload::Build(payload) => find_in_build_payload(payload, reference),
        Payload::Unit(payload) => find_in_unit(&payload.unit, reference),
    }
}
pub fn find_in_payload_mut<'a>(
    payload: &'a mut Payload,
    reference: &BuildingRef,
) -> Option<&'a mut BuildPayload> {
    match payload {
        Payload::Build(payload) => find_in_build_payload_mut(payload, reference),
        Payload::Unit(payload) => find_in_unit_mut(&mut payload.unit, reference),
    }
}
pub fn find_in_build_payload<'a>(
    payload: &'a BuildPayload,
    reference: &BuildingRef,
) -> Option<&'a BuildPayload> {
    if payload.build.reference == *reference {
        Some(payload)
    } else {
        payload
            .payloads
            .as_ref()
            .and_then(|state| find_in_state(state, reference))
    }
}
pub fn find_in_build_payload_mut<'a>(
    payload: &'a mut BuildPayload,
    reference: &BuildingRef,
) -> Option<&'a mut BuildPayload> {
    if payload.build.reference == *reference {
        Some(payload)
    } else {
        payload
            .payloads
            .as_mut()
            .and_then(|state| find_in_state_mut(state, reference))
    }
}
pub fn find_in_state<'a>(
    state: &'a PayloadState,
    reference: &BuildingRef,
) -> Option<&'a BuildPayload> {
    PayloadSlot::ALL.into_iter().find_map(|slot| {
        state
            .payload_in_slot(slot)
            .and_then(|payload| find_in_payload(payload, reference))
    })
}
pub fn find_in_state_mut<'a>(
    state: &'a mut PayloadState,
    reference: &BuildingRef,
) -> Option<&'a mut BuildPayload> {
    let slot = PayloadSlot::ALL.into_iter().find(|&slot| {
        state
            .payload_in_slot(slot)
            .is_some_and(|payload| find_in_payload(payload, reference).is_some())
    })?;
    find_in_payload_mut(state.payload_in_slot_mut(slot).unwrap(), reference)
}

pub fn find_carried<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> Option<&'a BuildPayload> {
    world.building_ref_parts(units).find_payload(reference)
}

/// Original owning slot for a temporarily moved complete payload. Restoring
/// moves the same object back; it never installs a cloned Building body.
pub struct BuildingPayloadLocation {
    root: PayloadRoot,
    children: Vec<PayloadChild>,
}
#[derive(Clone, Copy)]
enum PayloadRoot {
    Unit(EntityId, usize),
    BlockUnit(EntityId, usize),
    RetiredUnit(u64, usize),
    Building(EntityId, PayloadSlot),
    RetiredBuilding(u64),
}
#[derive(Clone, Copy)]
enum PayloadChild {
    Unit(usize),
    Building(PayloadSlot),
}

fn locate_in_unit(unit: &Unit, reference: &BuildingRef) -> Option<(usize, Vec<PayloadChild>)> {
    unit.payloads
        .iter()
        .enumerate()
        .find_map(|(index, payload)| {
            locate_in_payload(payload, reference).map(|children| (index, children))
        })
}
fn locate_in_payload(payload: &Payload, reference: &BuildingRef) -> Option<Vec<PayloadChild>> {
    match payload {
        Payload::Build(payload) => locate_in_build_payload(payload, reference),
        Payload::Unit(payload) => {
            locate_in_unit(&payload.unit, reference).map(|(index, mut children)| {
                children.insert(0, PayloadChild::Unit(index));
                children
            })
        }
    }
}
fn locate_in_build_payload(
    payload: &BuildPayload,
    reference: &BuildingRef,
) -> Option<Vec<PayloadChild>> {
    if payload.build.reference == *reference {
        return Some(Vec::new());
    }
    let state = payload.payloads.as_ref()?;
    PayloadSlot::ALL.into_iter().find_map(|slot| {
        let mut children = locate_in_payload(state.payload_in_slot(slot)?, reference)?;
        children.insert(0, PayloadChild::Building(slot));
        Some(children)
    })
}
fn locate_carried(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
) -> Option<BuildingPayloadLocation> {
    for (&id, unit) in &units.units {
        if let Some((index, children)) = locate_in_unit(unit, reference) {
            return Some(BuildingPayloadLocation {
                root: PayloadRoot::Unit(id, index),
                children,
            });
        }
    }
    for (&id, proxy) in &units.block_units {
        if let Some((index, children)) = locate_in_unit(&proxy.unit, reference) {
            return Some(BuildingPayloadLocation {
                root: PayloadRoot::BlockUnit(id, index),
                children,
            });
        }
    }
    for (&object, unit) in &units.retired_units {
        if let Some((index, children)) = locate_in_unit(unit, reference) {
            return Some(BuildingPayloadLocation {
                root: PayloadRoot::RetiredUnit(object, index),
                children,
            });
        }
    }
    for (&id, state) in &world.payloads.states {
        for slot in PayloadSlot::ALL {
            if let Some(children) = state
                .payload_in_slot(slot)
                .and_then(|payload| locate_in_payload(payload, reference))
            {
                return Some(BuildingPayloadLocation {
                    root: PayloadRoot::Building(id, slot),
                    children,
                });
            }
        }
    }
    for (&object, payload) in &world.retired_buildings {
        if let Some(children) = locate_in_build_payload(payload, reference) {
            return Some(BuildingPayloadLocation {
                root: PayloadRoot::RetiredBuilding(object),
                children,
            });
        }
    }
    None
}

impl PayloadRoot {
    fn unit_mut<'a>(&self, units: &'a mut UnitWorld) -> &'a mut Unit {
        match *self {
            Self::Unit(id, _) => units.units.get_mut(&id).unwrap(),
            Self::BlockUnit(id, _) => &mut units.block_units.get_mut(&id).unwrap().unit,
            Self::RetiredUnit(object, _) => units.retired_units.get_mut(&object).unwrap(),
            Self::Building(..) | Self::RetiredBuilding(..) => {
                unreachable!("unit payload owner required")
            }
        }
    }
    fn payload_mut<'a>(&self, world: &'a mut World, units: &'a mut UnitWorld) -> &'a mut Payload {
        match *self {
            Self::Unit(_, index) | Self::BlockUnit(_, index) | Self::RetiredUnit(_, index) => {
                &mut self.unit_mut(units).payloads[index]
            }
            Self::Building(id, slot) => world
                .payloads
                .states
                .get_mut(&id)
                .unwrap()
                .payload_in_slot_mut(slot)
                .unwrap(),
            Self::RetiredBuilding(..) => {
                unreachable!("retired building owns its complete bundle directly")
            }
        }
    }
    fn take(&self, world: &mut World, units: &mut UnitWorld) -> BuildPayload {
        let payload = match *self {
            Self::Unit(_, index) | Self::BlockUnit(_, index) | Self::RetiredUnit(_, index) => {
                self.unit_mut(units).payloads.remove(index)
            }
            Self::Building(id, slot) => world
                .payloads
                .states
                .get_mut(&id)
                .unwrap()
                .take_slot(slot)
                .unwrap(),
            Self::RetiredBuilding(object) => {
                return world.retired_buildings.remove(&object).unwrap();
            }
        };
        let Payload::Build(payload) = payload else {
            unreachable!("located Building payload")
        };
        payload
    }
    fn restore(&self, world: &mut World, units: &mut UnitWorld, payload: BuildPayload) {
        match *self {
            Self::Unit(_, index) | Self::BlockUnit(_, index) | Self::RetiredUnit(_, index) => self
                .unit_mut(units)
                .payloads
                .insert(index, Payload::Build(payload)),
            Self::Building(id, slot) => world
                .payloads
                .states
                .get_mut(&id)
                .unwrap()
                .put_slot(slot, Payload::Build(payload)),
            Self::RetiredBuilding(object) => {
                world.retired_buildings.insert(object, payload);
            }
        }
    }
}

fn take_descendant(payload: &mut Payload, children: &[PayloadChild]) -> BuildPayload {
    match payload {
        Payload::Build(payload) => take_build_descendant(payload, children),
        Payload::Unit(payload) => {
            let PayloadChild::Unit(index) = children[0] else {
                unreachable!("unit payload child slot")
            };
            if children.len() == 1 {
                let Payload::Build(payload) = payload.unit.payloads.remove(index) else {
                    unreachable!("located Building payload")
                };
                payload
            } else {
                take_descendant(&mut payload.unit.payloads[index], &children[1..])
            }
        }
    }
}
fn take_build_descendant(payload: &mut BuildPayload, children: &[PayloadChild]) -> BuildPayload {
    let PayloadChild::Building(slot) = children[0] else {
        unreachable!("building payload child slot")
    };
    let state = payload.payloads.as_mut().unwrap();
    if children.len() == 1 {
        let Payload::Build(payload) = state.take_slot(slot).unwrap() else {
            unreachable!("located Building payload")
        };
        payload
    } else {
        take_descendant(state.payload_in_slot_mut(slot).unwrap(), &children[1..])
    }
}
fn restore_descendant(owner: &mut Payload, children: &[PayloadChild], payload: BuildPayload) {
    match owner {
        Payload::Build(owner) => restore_build_descendant(owner, children, payload),
        Payload::Unit(owner) => {
            let PayloadChild::Unit(index) = children[0] else {
                unreachable!("unit payload child slot")
            };
            if children.len() == 1 {
                owner.unit.payloads.insert(index, Payload::Build(payload));
            } else {
                restore_descendant(&mut owner.unit.payloads[index], &children[1..], payload);
            }
        }
    }
}
fn restore_build_descendant(
    owner: &mut BuildPayload,
    children: &[PayloadChild],
    payload: BuildPayload,
) {
    let PayloadChild::Building(slot) = children[0] else {
        unreachable!("building payload child slot")
    };
    let state = owner.payloads.as_mut().unwrap();
    if children.len() == 1 {
        state.put_slot(slot, Payload::Build(payload));
    } else {
        restore_descendant(
            state.payload_in_slot_mut(slot).unwrap(),
            &children[1..],
            payload,
        );
    }
}

pub fn take_carried(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
) -> Option<(BuildPayload, BuildingPayloadLocation)> {
    let location = locate_carried(world, units, reference)?;
    let payload = if location.children.is_empty() {
        location.root.take(world, units)
    } else if let PayloadRoot::RetiredBuilding(object) = location.root {
        take_build_descendant(
            world.retired_buildings.get_mut(&object).unwrap(),
            &location.children,
        )
    } else {
        take_descendant(location.root.payload_mut(world, units), &location.children)
    };
    Some((payload, location))
}
impl BuildingPayloadLocation {
    pub fn restore(self, world: &mut World, units: &mut UnitWorld, payload: BuildPayload) {
        if self.children.is_empty() {
            self.root.restore(world, units, payload);
        } else if let PayloadRoot::RetiredBuilding(object) = self.root {
            restore_build_descendant(
                world.retired_buildings.get_mut(&object).unwrap(),
                &self.children,
                payload,
            );
        } else {
            restore_descendant(self.root.payload_mut(world, units), &self.children, payload);
        }
    }
}

pub enum BuildingRefTarget<'a> {
    Live(EntityId),
    Payload(&'a mut BuildPayload),
}

/// Dispatches object methods against the canonical live subclass state or a
/// temporarily moved payload bundle. World membership is not changed here.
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
    let (mut payload, location) = take_carried(world, units, reference)
        .expect("Referenced Building object must remain in its canonical owning slot");
    let result = action(BuildingRefTarget::Payload(&mut payload), world, units);
    location.restore(world, units, payload);
    result
}

fn with_unit_payload<R>(
    owner: &mut Unit,
    index: usize,
    children: &[PayloadChild],
    action: impl FnOnce(BuildPayload, &mut Unit) -> (BuildPayload, R),
) -> R {
    let payload = if children.is_empty() {
        let Payload::Build(payload) = owner.payloads.remove(index) else {
            unreachable!("located Building payload")
        };
        payload
    } else {
        take_descendant(&mut owner.payloads[index], children)
    };
    let (payload, result) = action(payload, owner);
    if children.is_empty() {
        owner.payloads.insert(index, Payload::Build(payload));
    } else {
        restore_descendant(&mut owner.payloads[index], children, payload);
    }
    result
}

/// A conveyor in a borrowed Unit may still point to another carried building.
/// Keep that building reachable by reference while it runs its own updateTile.
pub(crate) fn with_detached_payload_registered<R>(
    world: &mut World,
    detached: Option<&mut Unit>,
    reference: &BuildingRef,
    action: impl FnOnce(&mut World) -> R,
) -> R {
    if let Some(unit) = detached
        && let Some((index, children)) = locate_in_unit(unit, reference)
    {
        return with_unit_payload(unit, index, &children, |payload, _| {
            let object = reference.object_id();
            world.retired_buildings.insert(object, payload);
            let result = action(world);
            (world.retired_buildings.remove(&object).unwrap(), result)
        });
    }
    action(world)
}

/// Includes the actual carrier currently borrowed by its update owner.
pub fn with_building_ref_detached<R>(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    detached: Option<&mut Unit>,
    action: impl FnOnce(BuildingRefTarget<'_>, &mut World, &mut UnitWorld, Option<&mut Unit>) -> R,
) -> R {
    if let Some((index, children)) = detached
        .as_deref()
        .and_then(|unit| locate_in_unit(unit, reference))
    {
        with_unit_payload(detached.unwrap(), index, &children, |mut payload, unit| {
            let result = action(BuildingRefTarget::Payload(&mut payload), world, units, Some(unit));
            (payload, result)
        })
    } else {
        with_building_ref(world, units, reference, |target, world, units| {
            action(target, world, units, detached)
        })
    }
}
