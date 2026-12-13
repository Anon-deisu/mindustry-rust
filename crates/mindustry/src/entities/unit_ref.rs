// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
//! Unit references resolve the sole canonical body, independently of Payload wrappers.
use super::{Unit, UnitWorld, comp::block_unit_comp::BlockUnitComp, entity_pool::EntityHandle};
use crate::{
    EntityId,
    ai::types::ControllerState,
    core::World,
    world::blocks::payloads::{BuildingOwnedState, runtime::PayloadState},
};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

pub(crate) fn resolve_parts<'a>(
    units: &'a BTreeMap<EntityId, Unit>,
    block_units: &'a BTreeMap<EntityId, BlockUnitComp>,
    retired: &'a BTreeMap<u64, Unit>,
    payloads: &'a BTreeMap<EntityId, PayloadState>,
    retired_buildings: &'a BTreeMap<u64, BuildingOwnedState>,
    reference: &UnitRef,
    detached: Option<&'a Unit>,
) -> &'a Unit {
    resolve_parts_with_detached(
        units, block_units, retired, payloads, retired_buildings,
        reference, detached.as_slice(),
    )
}

pub(crate) fn resolve_parts_with_detached<'a>(
    units: &'a BTreeMap<EntityId, Unit>,
    block_units: &'a BTreeMap<EntityId, BlockUnitComp>,
    retired: &'a BTreeMap<u64, Unit>,
    _payloads: &'a BTreeMap<EntityId, PayloadState>,
    _retired_buildings: &'a BTreeMap<u64, BuildingOwnedState>,
    reference: &UnitRef,
    detached: &[&'a Unit],
) -> &'a Unit {
    detached
        .iter()
        .copied()
        .find(|unit| unit.reference == *reference)
        .or_else(|| units.values().find(|unit| unit.reference == *reference))
        .or_else(|| {
            block_units.values().map(|proxy| &proxy.unit)
                .find(|unit| unit.reference == *reference)
        })
        .or_else(|| retired.get(&reference.object_id()))
        .expect("Referenced Unit object must remain in its canonical owning slot")
}

pub(crate) fn resolve_parts_mut<'a>(
    units: &'a mut BTreeMap<EntityId, Unit>,
    block_units: &'a mut BTreeMap<EntityId, BlockUnitComp>,
    retired: &'a mut BTreeMap<u64, Unit>,
    _payloads: &'a mut BTreeMap<EntityId, PayloadState>,
    _retired_buildings: &'a mut BTreeMap<u64, BuildingOwnedState>,
    reference: &UnitRef,
    detached: Option<&'a mut Unit>,
) -> &'a mut Unit {
    if let Some(unit) = detached {
        if unit.reference == *reference {
            return unit;
        }
    }
    for unit in units.values_mut() {
        if unit.reference == *reference {
            return unit;
        }
    }
    for proxy in block_units.values_mut() {
        if proxy.unit.reference == *reference {
            return &mut proxy.unit;
        }
    }
    retired.get_mut(&reference.object_id()).unwrap()
}

impl UnitWorld {
    /// Temporarily borrows the same canonical body without touching any PayloadRef.
    pub fn with_unit_ref_mut<R>(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        action: impl FnOnce(&mut Unit, &mut World) -> R,
    ) -> R {
        self.with_unit_ref_mut_access(world, reference, |unit, world, _| action(unit, world))
    }

    pub fn with_unit_ref_mut_access<R>(
        &mut self,
        world: &mut World,
        reference: &UnitRef,
        action: impl FnOnce(&mut Unit, &mut World, &UnitWorld) -> R,
    ) -> R {
        if let Some(key) = self.units.iter()
            .find_map(|(&key, unit)| (unit.reference == *reference).then_some(key))
        {
            let mut unit = self.units.remove(&key).unwrap();
            let result = action(&mut unit, world, self);
            self.units.insert(key, unit);
            return result;
        }
        if let Some(key) = self.block_units.iter()
            .find_map(|(&key, proxy)| (proxy.unit.reference == *reference).then_some(key))
        {
            let mut proxy = self.block_units.remove(&key).unwrap();
            let result = action(&mut proxy.unit, world, self);
            self.block_units.insert(key, proxy);
            return result;
        }
        let object = reference.object_id();
        let mut unit = self.retired_units.remove(&object).unwrap();
        let result = action(&mut unit, world, self);
        self.retired_units.insert(object, unit);
        result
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
        if self.retired_units.contains_key(&reference.object_id())
            || self.retired_controllers.contains_key(&reference.object_id())
        {
            self.retired_controllers.get(&reference.object_id()).map(Box::as_ref)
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
            self.retired_controllers.get_mut(&reference.object_id()).map(Box::as_mut)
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
        self.controller_ref_mut(world, reference, detached.as_deref())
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
        if self.retired_units.contains_key(&reference.object_id())
            || self.retired_controllers.contains_key(&reference.object_id())
        {
            self.retired_controllers.remove(&reference.object_id())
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
            self.retired_controllers.insert(reference.object_id(), controller);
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
    (unit.reference == *reference).then_some(unit)
}

pub(crate) fn find_in_unit_mut<'a>(
    unit: &'a mut Unit,
    reference: &UnitRef,
) -> Option<&'a mut Unit> {
    (unit.reference == *reference).then_some(unit)
}
