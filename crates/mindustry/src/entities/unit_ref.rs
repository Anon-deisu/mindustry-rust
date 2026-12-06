// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
//! Java object references retain identity when the network ID or owning slot changes.
use super::{Unit, entity_pool::EntityHandle};
use super::{UnitWorld, comp::block_unit_comp::BlockUnitComp};
use crate::world::blocks::payloads::{
    BuildPayload, UnitPayload,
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

/// A path through the actual payload fields, not another collection of entities.
/// Only its final UnitPayload is moved; all ancestors stay in their owning slots.
enum UnitPayloadStep {
    Unit(usize),
    Building(PayloadSlot),
}

fn locate_unit_payload_in_unit(unit: &Unit, reference: &UnitRef) -> Option<Vec<UnitPayloadStep>> {
    for (index, payload) in unit.payloads.iter().enumerate() {
        if let Some(mut path) = locate_unit_payload_in_payload(payload, reference) {
            path.insert(0, UnitPayloadStep::Unit(index));
            return Some(path);
        }
    }
    None
}

fn locate_unit_payload_in_state(
    state: &PayloadState,
    reference: &UnitRef,
) -> Option<Vec<UnitPayloadStep>> {
    for slot in PayloadSlot::ALL {
        if let Some(mut path) = state
            .payload_in_slot(slot)
            .and_then(|payload| locate_unit_payload_in_payload(payload, reference))
        {
            path.insert(0, UnitPayloadStep::Building(slot));
            return Some(path);
        }
    }
    None
}

fn locate_unit_payload_in_payload(
    payload: &Payload,
    reference: &UnitRef,
) -> Option<Vec<UnitPayloadStep>> {
    match payload {
        Payload::Unit(payload) if payload.unit.reference == *reference => Some(Vec::new()),
        Payload::Unit(payload) => locate_unit_payload_in_unit(&payload.unit, reference),
        Payload::Build(payload) => payload
            .payloads
            .as_ref()
            .and_then(|state| locate_unit_payload_in_state(state, reference)),
    }
}

enum UnitPayloadOwner<'a> {
    Unit(&'a mut Unit),
    Building(&'a mut PayloadState),
}

impl<'a> UnitPayloadOwner<'a> {
    fn from_payload(payload: &'a mut Payload) -> Self {
        match payload {
            Payload::Unit(payload) => Self::Unit(&mut payload.unit),
            Payload::Build(payload) => Self::Building(payload.payloads.as_mut().unwrap()),
        }
    }

    fn take(self, path: &[UnitPayloadStep]) -> UnitPayload {
        let (step, rest) = path.split_first().unwrap();
        let payload = match (self, step) {
            (Self::Unit(unit), UnitPayloadStep::Unit(index)) => {
                if rest.is_empty() {
                    unit.payloads.remove(*index)
                } else {
                    return Self::from_payload(&mut unit.payloads[*index]).take(rest);
                }
            }
            (Self::Building(state), UnitPayloadStep::Building(slot)) => {
                if rest.is_empty() {
                    state.take_slot(*slot).unwrap()
                } else {
                    return Self::from_payload(state.payload_in_slot_mut(*slot).unwrap()).take(rest);
                }
            }
            _ => unreachable!("Unit payload path follows its original owning fields"),
        };
        let Payload::Unit(payload) = payload else {
            unreachable!("Unit payload path ends at the selected UnitPayload");
        };
        payload
    }

    fn restore(self, path: &[UnitPayloadStep], payload: UnitPayload) {
        let (step, rest) = path.split_first().unwrap();
        match (self, step) {
            (Self::Unit(unit), UnitPayloadStep::Unit(index)) => {
                if rest.is_empty() {
                    unit.payloads.insert(*index, Payload::Unit(payload));
                } else {
                    Self::from_payload(&mut unit.payloads[*index]).restore(rest, payload);
                }
            }
            (Self::Building(state), UnitPayloadStep::Building(slot)) => {
                if rest.is_empty() {
                    state.put_slot(*slot, Payload::Unit(payload));
                } else {
                    Self::from_payload(state.payload_in_slot_mut(*slot).unwrap())
                        .restore(rest, payload);
                }
            }
            _ => unreachable!("Unit payload path follows its original owning fields"),
        }
    }
}

impl UnitWorld {
    /// Temporarily moves the selected unit's own slot so the action can borrow
    /// the unit and World together. No replacement Unit or copied body exists.
    pub fn with_unit_ref_mut<R>(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        action: impl FnOnce(&mut Unit, &mut World) -> R,
    ) -> R {
        self.with_unit_ref_mut_access(world, reference, |unit, world, _| action(unit, world))
    }
    /// Ancestors and siblings remain in their canonical slots while a carried
    /// unit is borrowed. Readers resolve only this receiver through `detached`.
    pub fn with_unit_ref_mut_access<R>(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        action: impl FnOnce(&mut Unit, &mut World, &UnitWorld) -> R,
    ) -> R {
        if let Some((key, path)) = self
            .units
            .iter()
            .find_map(|(&key, unit)| {
                if unit.reference == *reference {
                    Some((key, None))
                } else {
                    locate_unit_payload_in_unit(unit, reference).map(|path| (key, Some(path)))
                }
            })
        {
            if let Some(path) = path {
                let mut payload =
                    UnitPayloadOwner::Unit(self.units.get_mut(&key).unwrap()).take(&path);
                let result = action(&mut payload.unit, world, self);
                UnitPayloadOwner::Unit(self.units.get_mut(&key).unwrap()).restore(&path, payload);
                return result;
            }
            let mut owner = self.units.remove(&key).unwrap();
            let result = action(&mut owner, world, self);
            self.units.insert(key, owner);
            return result;
        }
        if let Some((key, path)) = self
            .block_units
            .iter()
            .find_map(|(&key, proxy)| {
                if proxy.unit.reference == *reference {
                    Some((key, None))
                } else {
                    locate_unit_payload_in_unit(&proxy.unit, reference).map(|path| (key, Some(path)))
                }
            })
        {
            if let Some(path) = path {
                let mut payload =
                    UnitPayloadOwner::Unit(&mut self.block_units.get_mut(&key).unwrap().unit)
                        .take(&path);
                let result = action(&mut payload.unit, world, self);
                UnitPayloadOwner::Unit(&mut self.block_units.get_mut(&key).unwrap().unit)
                    .restore(&path, payload);
                return result;
            }
            let mut owner = self.block_units.remove(&key).unwrap();
            let result = action(&mut owner.unit, world, self);
            self.block_units.insert(key, owner);
            return result;
        }
        if let Some((key, path)) = world
            .payloads
            .states
            .iter()
            .find_map(|(&key, state)| {
                locate_unit_payload_in_state(state, reference).map(|path| (key, path))
            })
        {
            let mut payload =
                UnitPayloadOwner::Building(world.payloads.states.get_mut(&key).unwrap()).take(&path);
            let result = action(&mut payload.unit, world, self);
            UnitPayloadOwner::Building(world.payloads.states.get_mut(&key).unwrap())
                .restore(&path, payload);
            return result;
        }
        if let Some((key, path)) = world
            .retired_buildings
            .iter()
            .find_map(|(&key, payload)| {
                payload
                    .payloads
                    .as_ref()
                    .and_then(|state| locate_unit_payload_in_state(state, reference))
                    .map(|path| (key, path))
            })
        {
            let mut payload = UnitPayloadOwner::Building(
                world
                    .retired_buildings
                    .get_mut(&key)
                    .unwrap()
                    .payloads
                    .as_mut()
                    .unwrap(),
            )
            .take(&path);
            let result = action(&mut payload.unit, world, self);
            UnitPayloadOwner::Building(
                world
                    .retired_buildings
                    .get_mut(&key)
                    .unwrap()
                    .payloads
                    .as_mut()
                    .unwrap(),
            )
            .restore(&path, payload);
            return result;
        }
        if let Some((key, path)) = self
            .retired_units
            .iter()
            .find_map(|(&key, unit)| {
                if unit.reference == *reference {
                    Some((key, None))
                } else {
                    locate_unit_payload_in_unit(unit, reference).map(|path| (key, Some(path)))
                }
            })
        {
            if let Some(path) = path {
                let mut payload =
                    UnitPayloadOwner::Unit(self.retired_units.get_mut(&key).unwrap()).take(&path);
                let result = action(&mut payload.unit, world, self);
                UnitPayloadOwner::Unit(self.retired_units.get_mut(&key).unwrap())
                    .restore(&path, payload);
                return result;
            }
            let mut owner = self.retired_units.remove(&key).unwrap();
            let result = action(&mut owner, world, self);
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
        self.controller_ref_with_detached(world, reference, None)
    }
    pub fn controller_ref_with_detached<'a>(
        &'a self,
        world: &'a World,
        reference: &UnitRef,
        detached: Option<&'a Unit>,
    ) -> Option<&'a ControllerState> {
        let id = self.resolve_ref(world, reference, detached).id;
        if let Some(payload) = detached.and_then(|unit| {
            unit.payloads
                .iter()
                .find_map(|payload| find_unit_payload(payload, reference))
        }) {
            return payload.controller_state.as_deref();
        }
        if self.retired_units.contains_key(&reference.object_id())
            || self.retired_controllers.contains_key(&reference.object_id())
        {
            self.retired_controllers
                .get(&reference.object_id())
                .map(Box::as_ref)
        } else if let Some(slot) = self.carried_controller_slot(world, reference) {
            slot.as_deref()
        } else {
            self.ai.controllers.get(&id)
                .filter(|controller| controller.bound_unit_object() == Some(reference.object_id()))
        }
    }
    pub fn is_logic_controllable_ref(
        &self,
        world: &World,
        reference: &UnitRef,
        detached: Option<&Unit>,
    ) -> bool {
        use crate::entities::units::unit_controller::UnitControllerKind;
        use crate::type_::ControllerFactory;
        let unit = self.resolve_ref(world, reference, detached);
        match &unit.controller {
            UnitControllerKind::Uninitialized => {
                panic!("Uninitialized unit controller queried before afterSync")
            }
            UnitControllerKind::Player(_)
            | UnitControllerKind::Factory(ControllerFactory::None) => false,
            UnitControllerKind::Command => {
                let Some(ControllerState::Command(controller)) =
                    self.controller_ref_with_detached(world, reference, detached)
                else {
                    unreachable!()
                };
                !controller.has_command()
            }
            _ => true,
        }
    }
    pub fn controller_ref_mut<'a>(
        &'a mut self,
        world: &'a mut World,
        reference: &UnitRef,
        detached: Option<&Unit>,
    ) -> Option<&'a mut ControllerState> {
        let id = self.resolve_ref(world, reference, detached).id;
        if self.retired_units.contains_key(&reference.object_id())
            || self.retired_controllers.contains_key(&reference.object_id())
        {
            self.retired_controllers
                .get_mut(&reference.object_id())
                .map(Box::as_mut)
        } else if self.carried_controller_slot(world, reference).is_some() {
            self.carried_controller_slot_mut(world, reference)
                .unwrap()
                .as_deref_mut()
        } else {
            self.ai.controllers.get_mut(&id)
                .filter(|controller| controller.bound_unit_object() == Some(reference.object_id()))
        }
    }
    pub fn controller_ref_mut_with_detached<'a>(
        &'a mut self,
        world: &'a mut World,
        reference: &UnitRef,
        detached: Option<&'a mut Unit>,
    ) -> Option<&'a mut ControllerState> {
        if let Some(unit) = detached {
            if unit.payloads.iter().any(|payload| find_unit_payload(payload, reference).is_some()) {
                return unit.payloads.iter_mut()
                    .find_map(|payload| find_unit_payload_mut(payload, reference))
                    .unwrap()
                    .controller_state
                    .as_deref_mut();
            }
            self.controller_ref_mut(world, reference, Some(unit))
        } else {
            self.controller_ref_mut(world, reference, None)
        }
    }
    pub fn take_controller_ref(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
    ) -> Option<Box<ControllerState>> {
        self.take_controller_ref_with_detached(world, reference, None)
    }
    pub(crate) fn take_controller_ref_with_detached(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        detached: Option<&mut Unit>,
    ) -> Option<Box<ControllerState>> {
        let id = self.resolve_ref(world, reference, detached.as_deref()).id;
        if let Some(payload) = detached.and_then(|unit| {
            unit.payloads.iter_mut().find_map(|payload| find_unit_payload_mut(payload, reference))
        }) {
            return payload.controller_state.take();
        }
        if self.retired_units.contains_key(&reference.object_id())
            || self.retired_controllers.contains_key(&reference.object_id())
        {
            self.retired_controllers.remove(&reference.object_id())
        } else if let Some(slot) = self.carried_controller_slot_mut(world, reference) {
            slot.take()
        } else {
            self.ai.controllers.get(&id)
                .is_some_and(|controller| controller.bound_unit_object() == Some(reference.object_id()))
                .then(|| Box::new(self.ai.controllers.remove(&id).unwrap()))
        }
    }
    pub fn put_controller_ref(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        controller: Box<ControllerState>,
    ) {
        let id = self.resolve_ref(world, reference, None).id;
        if self.retired_units.contains_key(&reference.object_id())
            || self.retired_controllers.contains_key(&reference.object_id())
        {
            self.retired_controllers
                .insert(reference.object_id(), controller);
        } else if let Some(slot) = self.carried_controller_slot_mut(world, reference) {
            *slot = Some(controller);
        } else {
            self.ai.controllers.insert(id, *controller);
        }
    }
    /// checkLogicAI replaces only this Unit object's controller. Its live,
    /// carried or retired owning slot continues to hold that same controller.
    pub fn logic_mut_ref<'a>(
        &'a mut self,
        world: &'a mut World,
        reference: &UnitRef,
        processor: Option<crate::world::BuildingRef>,
    ) -> &'a mut crate::ai::types::LogicAI {
        let id = self.resolve_ref(world, reference, None).id;
        let previous = self.take_controller_ref(world, reference);
        let mut controller = match previous {
            Some(controller) if matches!(controller.as_ref(), ControllerState::Logic(_)) => controller,
            _ => Box::new(ControllerState::Logic(crate::ai::types::LogicAI::new(
                crate::entities::units::ai_controller::AIController::new(
                    id,
                    world.time,
                    &mut world.rng,
                ),
            ))),
        };
        let ControllerState::Logic(logic) = controller.as_mut() else {
            unreachable!()
        };
        let unit = self.resolve_ref_mut(world, reference, None);
        unit.controller = crate::entities::units::unit_controller::UnitControllerKind::Logic(
            processor.clone(),
        );
        logic.controller = processor;
        logic.base.bind_unit_object(unit);
        self.put_controller_ref(world, reference, controller);
        let Some(ControllerState::Logic(logic)) = self.controller_ref_mut(world, reference, None) else {
            unreachable!()
        };
        logic
    }
    pub fn reset_controller_ref(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        rules: &crate::game::Rules,
    ) -> Result<(), crate::ai::types::command_ai::CommandError> {
        let type_ref = self.resolve_ref(world, reference, None).type_ref().clone();
        let definition = self.unit_types.resolve(&type_ref);
        let unit = resolve_parts_mut(
            &mut self.units,
            &mut self.block_units,
            &mut self.retired_units,
            &mut world.payloads.states,
            &mut world.retired_buildings,
            reference,
            None,
        );
        let previous = unit.controller.clone();
        let controller = match crate::ai::types::AiRuntime::loaded_controller(
            unit,
            definition,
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
