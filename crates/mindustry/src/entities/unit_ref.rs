// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
//! Java object references retain identity when the network ID or owning slot changes.
use super::{Unit, entity_pool::EntityHandle};
use super::{UnitWorld, comp::block_unit_comp::BlockUnitComp};
use crate::world::blocks::payloads::{
    BuildPayload,
    runtime::{PayloadSlot, PayloadState},
};
use crate::{EntityId, world::blocks::payloads::Payload};
use crate::{ai::types::ControllerState, core::World};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

pub(crate) fn resolve_parts<'a>(
    units: &'a BTreeMap<EntityId, Unit>,
    block_units: &'a BTreeMap<EntityId, BlockUnitComp>,
    retired: &'a BTreeMap<u64, Unit>,
    payloads: &'a BTreeMap<EntityId, PayloadState>,
    retired_buildings: &'a BTreeMap<u64, BuildPayload>,
    reference: &UnitRef,
    detached: Option<&'a Unit>,
) -> &'a Unit {
    resolve_parts_with_detached(
        units,
        block_units,
        retired,
        payloads,
        retired_buildings,
        reference,
        detached.as_slice(),
    )
}
pub(crate) fn resolve_parts_with_detached<'a>(
    units: &'a BTreeMap<EntityId, Unit>,
    block_units: &'a BTreeMap<EntityId, BlockUnitComp>,
    retired: &'a BTreeMap<u64, Unit>,
    payloads: &'a BTreeMap<EntityId, PayloadState>,
    retired_buildings: &'a BTreeMap<u64, BuildPayload>,
    reference: &UnitRef,
    detached: &[&'a Unit],
) -> &'a Unit {
    detached
        .iter()
        .find_map(|unit| find_in_unit(unit, reference))
        .or_else(|| {
            units
                .values()
                .find_map(|unit| find_in_unit(unit, reference))
        })
        .or_else(|| {
            block_units
                .values()
                .find_map(|proxy| find_in_unit(&proxy.unit, reference))
        })
        .or_else(|| {
            payloads
                .values()
                .find_map(|state| find_in_state(state, reference))
        })
        .or_else(|| {
            retired
                .values()
                .find_map(|unit| find_in_unit(unit, reference))
        })
        .or_else(|| {
            retired_buildings
                .values()
                .find_map(|payload| find_in_build_payload(payload, reference))
        })
        .expect("Referenced Unit object must remain in its canonical owning slot")
}
pub(crate) fn resolve_parts_mut<'a>(
    units: &'a mut BTreeMap<EntityId, Unit>,
    block_units: &'a mut BTreeMap<EntityId, BlockUnitComp>,
    retired: &'a mut BTreeMap<u64, Unit>,
    payloads: &'a mut BTreeMap<EntityId, PayloadState>,
    retired_buildings: &'a mut BTreeMap<u64, BuildPayload>,
    reference: &UnitRef,
    detached: Option<&'a mut Unit>,
) -> &'a mut Unit {
    if let Some(unit) = detached {
        if let Some(found) = find_in_unit_mut(unit, reference) {
            return found;
        }
    }
    for unit in units.values_mut() {
        if let Some(found) = find_in_unit_mut(unit, reference) {
            return found;
        }
    }
    for proxy in block_units.values_mut() {
        if let Some(found) = find_in_unit_mut(&mut proxy.unit, reference) {
            return found;
        }
    }
    for state in payloads.values_mut() {
        if let Some(found) = find_in_state_mut(state, reference) {
            return found;
        }
    }
    for payload in retired_buildings.values_mut() {
        if let Some(found) = find_in_build_payload_mut(payload, reference) {
            return found;
        }
    }
    for unit in retired.values_mut() {
        if let Some(found) = find_in_unit_mut(unit, reference) {
            return found;
        }
    }
    panic!("Referenced Unit object must remain in its canonical owning slot")
}

impl UnitWorld {
    /// Temporarily moves the one owning root out of its slot so the action can
    /// borrow the unit and World together. No replacement Unit or copied body exists.
    pub fn with_unit_ref_mut<R>(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        action: impl FnOnce(&mut Unit, &mut World) -> R,
    ) -> R {
        if let Some(key) = self
            .units
            .iter()
            .find_map(|(&key, unit)| find_in_unit(unit, reference).map(|_| key))
        {
            let mut owner = self.units.remove(&key).unwrap();
            let result = action(find_in_unit_mut(&mut owner, reference).unwrap(), world);
            self.units.insert(key, owner);
            return result;
        }
        if let Some(key) = self
            .block_units
            .iter()
            .find_map(|(&key, proxy)| find_in_unit(&proxy.unit, reference).map(|_| key))
        {
            let mut owner = self.block_units.remove(&key).unwrap();
            let result = action(find_in_unit_mut(&mut owner.unit, reference).unwrap(), world);
            self.block_units.insert(key, owner);
            return result;
        }
        if let Some(key) = world
            .payloads
            .states
            .iter()
            .find_map(|(&key, state)| find_in_state(state, reference).map(|_| key))
        {
            let mut owner = world.payloads.states.remove(&key).unwrap();
            let result = action(find_in_state_mut(&mut owner, reference).unwrap(), world);
            world.payloads.states.insert(key, owner);
            return result;
        }
        if let Some(key) = world
            .retired_buildings
            .iter()
            .find_map(|(&key, payload)| find_in_build_payload(payload, reference).map(|_| key))
        {
            let mut owner = world.retired_buildings.remove(&key).unwrap();
            let result = action(
                find_in_build_payload_mut(&mut owner, reference).unwrap(),
                world,
            );
            world.retired_buildings.insert(key, owner);
            return result;
        }
        if let Some(key) = self
            .retired_units
            .iter()
            .find_map(|(&key, unit)| find_in_unit(unit, reference).map(|_| key))
        {
            let mut owner = self.retired_units.remove(&key).unwrap();
            let result = action(find_in_unit_mut(&mut owner, reference).unwrap(), world);
            self.retired_units.insert(key, owner);
            return result;
        }
        panic!("Referenced Unit object must remain in its canonical owning slot")
    }
    fn carried_controller_slot<'a>(
        &'a self,
        world: &'a World,
        reference: &UnitRef,
    ) -> Option<&'a Option<Box<ControllerState>>> {
        self.units
            .values()
            .chain(self.block_units.values().map(|proxy| &proxy.unit))
            .chain(self.retired_units.values())
            .flat_map(|unit| &unit.payloads)
            .find_map(|payload| find_unit_payload(payload, reference))
            .or_else(|| {
                world
                    .payloads
                    .states
                    .values()
                    .find_map(|state| find_unit_payload_in_state(state, reference))
            })
            .or_else(|| {
                world.retired_buildings.values().find_map(|payload| {
                    payload
                        .payloads
                        .as_ref()
                        .and_then(|state| find_unit_payload_in_state(state, reference))
                })
            })
            .map(|payload| &payload.controller_state)
    }
    fn carried_controller_slot_mut<'a>(
        &'a mut self,
        world: &'a mut World,
        reference: &UnitRef,
    ) -> Option<&'a mut Option<Box<ControllerState>>> {
        for unit in self
            .units
            .values_mut()
            .chain(self.block_units.values_mut().map(|proxy| &mut proxy.unit))
            .chain(self.retired_units.values_mut())
        {
            for payload in &mut unit.payloads {
                if let Some(found) = find_unit_payload_mut(payload, reference) {
                    return Some(&mut found.controller_state);
                }
            }
        }
        for state in world.payloads.states.values_mut() {
            if let Some(found) = find_unit_payload_in_state_mut(state, reference) {
                return Some(&mut found.controller_state);
            }
        }
        for payload in world.retired_buildings.values_mut() {
            if let Some(found) = payload
                .payloads
                .as_mut()
                .and_then(|state| find_unit_payload_in_state_mut(state, reference))
            {
                return Some(&mut found.controller_state);
            }
        }
        None
    }
    pub fn controller_ref<'a>(
        &'a self,
        world: &'a World,
        reference: &UnitRef,
    ) -> Option<&'a ControllerState> {
        let unit = self.resolve_ref(world, reference, None);
        if self.retired_units.contains_key(&reference.object_id()) {
            self.retired_controllers
                .get(&reference.object_id())
                .map(Box::as_ref)
        } else if let Some(slot) = self.carried_controller_slot(world, reference) {
            slot.as_deref()
        } else {
            self.ai.controllers.get(&unit.id)
        }
    }
    pub fn controller_ref_mut<'a>(
        &'a mut self,
        world: &'a mut World,
        reference: &UnitRef,
        detached: Option<&Unit>,
    ) -> Option<&'a mut ControllerState> {
        let id = self.resolve_ref(world, reference, detached).id;
        if self.retired_units.contains_key(&reference.object_id()) {
            self.retired_controllers
                .get_mut(&reference.object_id())
                .map(Box::as_mut)
        } else if self.carried_controller_slot(world, reference).is_some() {
            self.carried_controller_slot_mut(world, reference)
                .unwrap()
                .as_deref_mut()
        } else {
            self.ai.controllers.get_mut(&id)
        }
    }
    pub fn take_controller_ref(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
    ) -> Option<Box<ControllerState>> {
        let id = self.resolve_ref(world, reference, None).id;
        if self.retired_units.contains_key(&reference.object_id()) {
            self.retired_controllers.remove(&reference.object_id())
        } else if let Some(slot) = self.carried_controller_slot_mut(world, reference) {
            slot.take()
        } else {
            self.ai.controllers.remove(&id).map(Box::new)
        }
    }
    pub fn put_controller_ref(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        controller: Box<ControllerState>,
    ) {
        let id = self.resolve_ref(world, reference, None).id;
        if self.retired_units.contains_key(&reference.object_id()) {
            self.retired_controllers
                .insert(reference.object_id(), controller);
        } else if let Some(slot) = self.carried_controller_slot_mut(world, reference) {
            *slot = Some(controller);
        } else {
            self.ai.controllers.insert(id, *controller);
        }
    }
    pub fn reset_controller_ref(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        rules: &crate::game::Rules,
    ) -> Result<(), crate::ai::types::command_ai::CommandError> {
        let definition = self.unit_type_ref(self.resolve_ref(world, reference, None).type_id);
        let unit = resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            None,
        );
        let previous = unit.controller;
        let controller = match crate::ai::types::AiRuntime::loaded_controller(
            unit,
            &definition,
            rules,
            world.time,
            &mut world.rng,
        ) {
            Ok(controller) => controller,
            Err(error) => {
                unit.controller = previous;
                return Err(error);
            }
        };
        self.put_controller_ref(world, reference, Box::new(controller));
        Ok(())
    }
}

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
    pub fn current_id(&self) -> EntityId {
        self.identity.id()
    }
    pub(crate) fn set_id(&self, id: EntityId) {
        self.identity.set_id(id);
    }
    pub fn reference_count(&self) -> usize {
        self.identity.reference_count()
    }
}

pub(crate) fn find_unit_payload<'a>(
    payload: &'a Payload,
    reference: &UnitRef,
) -> Option<&'a crate::world::blocks::payloads::UnitPayload> {
    match payload {
        Payload::Unit(payload) => {
            if payload.unit.object_id == reference.object_id() {
                Some(payload)
            } else {
                payload
                    .unit
                    .payloads
                    .iter()
                    .find_map(|child| find_unit_payload(child, reference))
            }
        }
        Payload::Build(payload) => payload
            .payloads
            .as_ref()
            .and_then(|state| find_unit_payload_in_state(state, reference)),
    }
}
pub(crate) fn find_unit_payload_mut<'a>(
    payload: &'a mut Payload,
    reference: &UnitRef,
) -> Option<&'a mut crate::world::blocks::payloads::UnitPayload> {
    match payload {
        Payload::Unit(payload) => {
            if payload.unit.object_id == reference.object_id() {
                Some(payload)
            } else {
                payload
                    .unit
                    .payloads
                    .iter_mut()
                    .find_map(|child| find_unit_payload_mut(child, reference))
            }
        }
        Payload::Build(payload) => payload
            .payloads
            .as_mut()
            .and_then(|state| find_unit_payload_in_state_mut(state, reference)),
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
        Payload::Build(payload) => find_in_build_payload(payload, reference),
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
        Payload::Build(payload) => find_in_build_payload_mut(payload, reference),
    }
}
pub(crate) fn find_in_build_payload<'a>(
    payload: &'a BuildPayload,
    reference: &UnitRef,
) -> Option<&'a Unit> {
    payload
        .payloads
        .as_ref()
        .and_then(|state| find_in_state(state, reference))
}
pub(crate) fn find_in_build_payload_mut<'a>(
    payload: &'a mut BuildPayload,
    reference: &UnitRef,
) -> Option<&'a mut Unit> {
    payload
        .payloads
        .as_mut()
        .and_then(|state| find_in_state_mut(state, reference))
}
pub(crate) fn find_in_state<'a>(state: &'a PayloadState, reference: &UnitRef) -> Option<&'a Unit> {
    PayloadSlot::ALL.into_iter().find_map(|slot| {
        state
            .payload_in_slot(slot)
            .and_then(|payload| find_in_payload(payload, reference))
    })
}
pub(crate) fn find_in_state_mut<'a>(
    state: &'a mut PayloadState,
    reference: &UnitRef,
) -> Option<&'a mut Unit> {
    let slot = PayloadSlot::ALL.into_iter().find(|&slot| {
        state
            .payload_in_slot(slot)
            .is_some_and(|payload| find_in_payload(payload, reference).is_some())
    })?;
    find_in_payload_mut(state.payload_in_slot_mut(slot).unwrap(), reference)
}
fn find_unit_payload_in_state<'a>(
    state: &'a PayloadState,
    reference: &UnitRef,
) -> Option<&'a crate::world::blocks::payloads::UnitPayload> {
    PayloadSlot::ALL.into_iter().find_map(|slot| {
        state
            .payload_in_slot(slot)
            .and_then(|payload| find_unit_payload(payload, reference))
    })
}
fn find_unit_payload_in_state_mut<'a>(
    state: &'a mut PayloadState,
    reference: &UnitRef,
) -> Option<&'a mut crate::world::blocks::payloads::UnitPayload> {
    let slot = PayloadSlot::ALL.into_iter().find(|&slot| {
        state
            .payload_in_slot(slot)
            .is_some_and(|payload| find_unit_payload(payload, reference).is_some())
    })?;
    find_unit_payload_mut(state.payload_in_slot_mut(slot).unwrap(), reference)
}
