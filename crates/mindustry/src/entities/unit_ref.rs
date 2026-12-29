// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
//! Java object references retain identity when the network ID or owning slot changes.
use super::{Unit, entity_pool::EntityHandle};
use super::{UnitWorld, comp::block_unit_comp::BlockUnitComp};
use crate::world::blocks::payloads::{
    BuildPayload, UnitPayload,
    runtime::{PayloadSlot, PayloadState},
};
use crate::{
    EntityId,
    world::{BuildingRef, blocks::payloads::{Payload, update::with_payload_state}},
};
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

/// The direct parent survives a transfer of any ancestor during a callback.
/// A numeric entity ID or an old path from a root cannot identify that parent.
enum UnitPayloadLocation {
    Carrier { parent: UnitRef, index: usize, added: bool },
    Building(BuildingRef, PayloadSlot),
}

impl UnitPayloadLocation {
    fn locate(world: &World, units: &UnitWorld, reference: &UnitRef) -> Self {
        units
            .units
            .values()
            .chain(units.block_units.values().map(|proxy| &proxy.unit))
            .chain(units.retired_units.values())
            .find_map(|unit| Self::in_carrier(unit, reference))
            .or_else(|| {
                world.payloads.states.iter().find_map(|(&id, state)| {
                    Self::in_building(state, reference, || world.buildings[&id].object_ref())
                })
            })
            .or_else(|| {
                world.retired_buildings.values().find_map(|payload| {
                    Self::in_build_payload(payload, reference)
                })
            })
            .expect("Referenced UnitPayload retains its owning field")
    }

    fn in_carrier(unit: &Unit, reference: &UnitRef) -> Option<Self> {
        unit.payloads.iter().enumerate().find_map(|(index, payload)| {
            Self::in_payload(payload, reference, || Self::Carrier {
                parent: unit.unit_ref(),
                index,
                added: unit.added,
            })
        })
    }

    fn in_building(
        state: &PayloadState,
        reference: &UnitRef,
        building: impl Fn() -> BuildingRef,
    ) -> Option<Self> {
        PayloadSlot::ALL.into_iter().find_map(|slot| {
            Self::in_payload(state.payload_in_slot(slot)?, reference, || {
                Self::Building(building(), slot)
            })
        })
    }

    fn in_build_payload(payload: &BuildPayload, reference: &UnitRef) -> Option<Self> {
        Self::in_building(payload.payloads.as_deref()?, reference, || payload.build.object_ref())
    }

    fn in_payload(
        payload: &Payload,
        reference: &UnitRef,
        location: impl FnOnce() -> Self,
    ) -> Option<Self> {
        match payload {
            Payload::Unit(payload) if payload.unit.reference == *reference => Some(location()),
            Payload::Unit(payload) => Self::in_carrier(&payload.unit, reference),
            Payload::Build(payload) => Self::in_build_payload(payload, reference),
        }
    }

    fn take(&self, world: &mut World, units: &mut UnitWorld) -> UnitPayload {
        let payload = match self {
            Self::Carrier { parent, index, .. } => {
                units.resolve_ref_mut(world, parent, None).payloads.remove(*index)
            }
            Self::Building(parent, slot) => {
                with_payload_state(world, units, parent, None, |_, state| {
                    state.take_slot(*slot).unwrap()
                })
            }
        };
        let Payload::Unit(payload) = payload else {
            unreachable!("UnitPayloadLocation selects a UnitPayload");
        };
        payload
    }

    fn restore(self, world: &mut World, units: &mut UnitWorld, payload: UnitPayload) {
        let payload = Payload::Unit(payload);
        match self {
            Self::Carrier { parent, index, added } => {
                let carrier = units.resolve_ref_mut(world, &parent, None);
                if added && !carrier.added {
                    // PayloadComp.remove cleared the carrier while this object was updating.
                    units.retire_payload(world, payload);
                } else {
                    carrier.payloads.insert(index, payload);
                }
            }
            Self::Building(parent, slot) => {
                let displaced = with_payload_state(world, units, &parent, None, |_, state| {
                    if state.payload_in_slot(slot).is_some() {
                        Some(payload)
                    } else {
                        state.put_slot(slot, payload);
                        None
                    }
                });
                if let Some(displaced) = displaced {
                    units.retire_payload(world, displaced);
                }
            }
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
        self.with_unit_ref_mut_world(world, reference, None, |unit, world, units| {
            action(unit, world, units)
        })
    }

    /// Reentrant simulation callbacks receive the original body and resolve
    /// its controller by object identity even while its owning slot is borrowed.
    pub(crate) fn with_unit_ref_mut_world<R>(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        detached: Option<&mut Unit>,
        action: impl FnOnce(&mut Unit, &mut World, &mut UnitWorld) -> R,
    ) -> R {
        if let Some(unit) = detached {
            if unit.reference == *reference {
                return action(unit, world, self);
            }
            if let Some(payload) = unit
                .payloads
                .iter_mut()
                .find_map(|payload| find_unit_payload_mut(payload, reference))
            {
                return self.with_payload_unit(world, payload, action);
            }
        }
        if let Some(key) = self.units.iter().find_map(|(&key, unit)| {
            (unit.reference == *reference).then_some(key)
        }) {
            let mut unit = self.units.remove(&key).unwrap();
            let added = unit.added;
            let result = action(&mut unit, world, self);
            if (added && !unit.added) || self.units.contains_key(&key) {
                self.retain_removed(unit);
            } else {
                self.units.insert(key, unit);
            }
            return result;
        }
        if let Some(key) = self.block_units.iter().find_map(|(&key, proxy)| {
            (proxy.unit.reference == *reference).then_some(key)
        }) {
            let mut proxy = self.block_units.remove(&key).unwrap();
            let result = action(&mut proxy.unit, world, self);
            self.block_units.insert(key, proxy);
            return result;
        }
        let object = reference.object_id();
        if let Some(mut unit) = self.retired_units.remove(&object) {
            let result = action(&mut unit, world, self);
            self.retired_units.insert(object, unit);
            return result;
        }

        let location = UnitPayloadLocation::locate(world, self, reference);
        let mut payload = location.take(world, self);
        let result = self.with_payload_unit(world, &mut payload, action);
        location.restore(world, self, payload);
        result
    }

    fn with_payload_unit<R>(
        &mut self,
        world: &mut World,
        payload: &mut UnitPayload,
        action: impl FnOnce(&mut Unit, &mut World, &mut UnitWorld) -> R,
    ) -> R {
        let object = payload.unit.object_id;
        if let Some(controller) = payload.controller_state.take() {
            self.retired_controllers.insert(object, controller);
        }
        let result = action(&mut payload.unit, world, self);
        payload.controller_state = self.retired_controllers.remove(&object);
        result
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
            || self
                .retired_controllers
                .contains_key(&reference.object_id())
        {
            self.retired_controllers
                .get(&reference.object_id())
                .map(Box::as_ref)
        } else if let Some(slot) = self.carried_controller_slot(world, reference) {
            slot.as_deref()
        } else {
            self.ai
                .controllers
                .get(&id)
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
            || self
                .retired_controllers
                .contains_key(&reference.object_id())
        {
            self.retired_controllers
                .get_mut(&reference.object_id())
                .map(Box::as_mut)
        } else if self.carried_controller_slot(world, reference).is_some() {
            self.carried_controller_slot_mut(world, reference)
                .unwrap()
                .as_deref_mut()
        } else {
            self.ai
                .controllers
                .get_mut(&id)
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
            if unit
                .payloads
                .iter()
                .any(|payload| find_unit_payload(payload, reference).is_some())
            {
                return unit
                    .payloads
                    .iter_mut()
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
        let id = self.resolve_ref(world, reference, None).id;
        if self.retired_units.contains_key(&reference.object_id())
            || self
                .retired_controllers
                .contains_key(&reference.object_id())
        {
            self.retired_controllers.remove(&reference.object_id())
        } else if let Some(slot) = self.carried_controller_slot_mut(world, reference) {
            slot.take()
        } else {
            self.ai
                .controllers
                .get(&id)
                .is_some_and(|controller| {
                    controller.bound_unit_object() == Some(reference.object_id())
                })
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
            || self
                .retired_controllers
                .contains_key(&reference.object_id())
        {
            self.retired_controllers
                .insert(reference.object_id(), controller);
        } else if let Some(slot) = self.carried_controller_slot_mut(world, reference) {
            *slot = Some(controller);
        } else if controller.bound_unit_object().is_none() {
            // readController assigns the new AI before afterSync calls ai.unit.
            // Until then it belongs to this allocation, not to an ID lookup.
            self.retired_controllers
                .insert(reference.object_id(), controller);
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
            Some(controller) if matches!(controller.as_ref(), ControllerState::Logic(_)) => {
                controller
            }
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
        unit.controller =
            crate::entities::units::unit_controller::UnitControllerKind::Logic(processor.clone());
        unit.local = false;
        logic.controller = processor;
        logic.base.bind_unit_object(unit);
        self.put_controller_ref(world, reference, controller);
        let Some(ControllerState::Logic(logic)) = self.controller_ref_mut(world, reference, None)
        else {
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
        let time = world.time;
        self.reset_controller_ref_at(world, reference, rules, time)
    }
    /// Entity.read and readSync can run between world updates. Their controller
    /// constructors use the current Time.time, not the last update's timestamp.
    pub(crate) fn reset_controller_ref_at(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        rules: &crate::game::Rules,
        time: f32,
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
        let previous = unit.controller.clone();
        let controller = match crate::ai::types::AiRuntime::loaded_controller(
            unit,
            &definition,
            rules,
            time,
            &mut world.rng,
        ) {
            Ok(controller) => controller,
            Err(error) => {
                unit.controller = previous;
                return Err(error);
            }
        };
        unit.local = false;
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
impl crate::arc::structs::JavaHash for UnitRef {
    fn java_hash_code(&self) -> i32 {
        self.object_id as i32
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
