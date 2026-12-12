// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
use super::{
    BlockProducer, BlockProducerState, Constructor, Payload, PayloadRef, PayloadBlock, PayloadBlockState,
    PayloadConveyor, PayloadConveyorState, PayloadRouter, PayloadRouterState, PayloadVoid,
    extra_runtime::{PayloadExtraDefinition, PayloadExtraState},
    payload_loader::{PayloadLoader, PayloadLoaderState},
    payload_unloader::{PayloadUnloader, PayloadUnloaderState},
};
use crate::{
    ContentId, EntityId, TilePosition,
    core::World,
    ctype::ContentRef,
    entities::comp::unit_comp::Unit,
    type_::UnitType,
    world::{Block, BlockStore, Building, Definition, ItemContext, TILE_SIZE},
};
use crate::{
    entities::unit_world::UnitWorld,
    game::GameState,
    world::{
        BuildingCreateContext,
        blocks::units::{UnitBlock, UnitBuild, UnitDefinition, UnitState},
    },
};
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Debug)]
pub enum PayloadDefinition {
    Block(PayloadBlock),
    UnitBlock(UnitBlock),
    Conveyor(PayloadConveyor),
    Router(PayloadRouter),
    Void(PayloadVoid),
    Constructor(Constructor),
    SingleBlockProducer(crate::world::blocks::production::SingleBlockProducer),
    Loader(PayloadLoader),
    Unloader(PayloadUnloader),
    Units(UnitDefinition),
    Extra(PayloadExtraDefinition),
}
impl PayloadDefinition {
    pub(crate) fn as_loader(&self) -> Option<&PayloadLoader> {
        match self {
            Self::Loader(loader) => Some(loader),
            Self::Unloader(unloader) => Some(&unloader.loader),
            _ => None,
        }
    }
    pub(crate) fn as_loader_mut(&mut self) -> Option<&mut PayloadLoader> {
        match self {
            Self::Loader(loader) => Some(loader),
            Self::Unloader(unloader) => Some(&mut unloader.loader),
            _ => None,
        }
    }

    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        match self {
            Self::Constructor(value) => {
                value.producer.visit_block_refs(visitor);
                for reference in &value.filter {
                    visitor(reference);
                }
            }
            Self::SingleBlockProducer(value) => {
                value.producer.visit_block_refs(visitor);
                visitor(&value.result);
            }
            Self::Units(value) => value.visit_block_refs(visitor),
            Self::Extra(value) => value.visit_block_refs(visitor),
            _ => {}
        }
    }
}

pub enum PayloadState {
    Block(PayloadBlockState),
    UnitBlock(UnitBuild),
    Conveyor(PayloadConveyorState),
    Router(PayloadRouterState),
    Void(PayloadBlockState),
    Producer(BlockProducerState),
    Loader(PayloadLoaderState),
    Unloader(PayloadUnloaderState),
    Units(UnitState),
    Extra(PayloadExtraState),
}
/// Concrete owning fields visited by carried-building identity traversal.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PayloadSlot {
    Main,
    Deconstructing,
}
pub(crate) enum PayloadAcceptance {
    Complete(bool),
    ReceiverOverlay {
        receiver: crate::world::BuildingRef,
        accepted: bool,
        duration: f32,
    },
    CannotUpgrade {
        receiver: crate::world::BuildingRef,
        upgrade: ContentRef,
    },
}
impl PayloadSlot {
    pub const ALL: [Self; 2] = [Self::Main, Self::Deconstructing];
}
impl PayloadState {
    pub fn payload_in_slot(&self, slot: PayloadSlot) -> Option<&PayloadRef> {
        if let Self::Extra(state) = self {
            return state.payload_in_slot(slot);
        }
        match slot {
            PayloadSlot::Main => self.payload(),
            PayloadSlot::Deconstructing => None,
        }
    }
    pub fn payload_in_slot_mut(&mut self, slot: PayloadSlot) -> Option<&mut PayloadRef> {
        if let Self::Extra(state) = self {
            return state.payload_in_slot_mut(slot);
        }
        match slot {
            PayloadSlot::Main => self.payload_mut(),
            PayloadSlot::Deconstructing => None,
        }
    }
    pub fn take_slot(&mut self, slot: PayloadSlot) -> Option<PayloadRef> {
        if let Self::Extra(state) = self {
            return state.take_slot(slot);
        }
        match slot {
            PayloadSlot::Main => self.take(),
            PayloadSlot::Deconstructing => None,
        }
    }
    pub fn put_slot(&mut self, slot: PayloadSlot, payload: PayloadRef) {
        if let Self::Extra(state) = self {
            return state.put_slot(slot, payload);
        }
        match slot {
            PayloadSlot::Main => self.put(payload),
            PayloadSlot::Deconstructing => {
                unreachable!("this registered payload block has no deconstructing slot")
            }
        }
    }
    pub(super) fn block_state_mut(&mut self) -> &mut PayloadBlockState {
        match self {
            Self::Block(state) | Self::Void(state) => state,
            Self::UnitBlock(state) => &mut state.payload,
            Self::Producer(state) => &mut state.payload,
            Self::Loader(state) => &mut state.base,
            Self::Unloader(state) => &mut state.loader.base,
            Self::Units(state) => state.base_mut(),
            Self::Extra(state) => state.base_mut(),
            _ => unreachable!("payload block state required"),
        }
    }
    pub fn put(&mut self, payload: PayloadRef) {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload = Some(payload),
            Self::Conveyor(state) => state.item = Some(payload),
            Self::Router(state) => state.conveyor.item = Some(payload),
            Self::UnitBlock(state) => state.payload.payload = Some(payload),
            Self::Producer(state) => state.payload.payload = Some(payload),
            Self::Loader(state) => state.base.payload = Some(payload),
            Self::Unloader(state) => state.loader.base.payload = Some(payload),
            Self::Units(state) => state.base_mut().payload = Some(payload),
            Self::Extra(state) => state.base_mut().payload = Some(payload),
        }
    }
    pub(super) fn conveyor(&self) -> &PayloadConveyorState {
        match self {
            Self::Conveyor(state) => state,
            Self::Router(state) => &state.conveyor,
            _ => unreachable!("conveyor operation requires conveyor state"),
        }
    }
    pub(super) fn conveyor_mut(&mut self) -> &mut PayloadConveyorState {
        match self {
            Self::Conveyor(state) => state,
            Self::Router(state) => &mut state.conveyor,
            _ => unreachable!("conveyor operation requires conveyor state"),
        }
    }
    pub fn payload(&self) -> Option<&PayloadRef> {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload.as_ref(),
            Self::Conveyor(state) => state.item.as_ref(),
            Self::Router(state) => state.conveyor.item.as_ref(),
            Self::UnitBlock(state) => state.payload.payload.as_ref(),
            Self::Producer(state) => state.payload.payload.as_ref(),
            Self::Loader(state) => state.base.payload.as_ref(),
            Self::Unloader(state) => state.loader.base.payload.as_ref(),
            Self::Units(state) => state.base().payload.as_ref(),
            Self::Extra(state) => state.base().payload.as_ref(),
        }
    }
    pub fn payload_mut(&mut self) -> Option<&mut PayloadRef> {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload.as_mut(),
            Self::Conveyor(state) => state.item.as_mut(),
            Self::Router(state) => state.conveyor.item.as_mut(),
            Self::UnitBlock(state) => state.payload.payload.as_mut(),
            Self::Producer(state) => state.payload.payload.as_mut(),
            Self::Loader(state) => state.base.payload.as_mut(),
            Self::Unloader(state) => state.loader.base.payload.as_mut(),
            Self::Units(state) => state.base_mut().payload.as_mut(),
            Self::Extra(state) => state.base_mut().payload.as_mut(),
        }
    }
    pub fn take(&mut self) -> Option<PayloadRef> {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload.take(),
            Self::Conveyor(state) => state.item.take(),
            Self::Router(state) => state.conveyor.item.take(),
            Self::UnitBlock(state) => state.payload.payload.take(),
            Self::Producer(state) => state.payload.payload.take(),
            Self::Loader(state) => state.base.payload.take(),
            Self::Unloader(state) => state.loader.base.payload.take(),
            Self::Units(state) => state.base_mut().payload.take(),
            Self::Extra(state) => state.base_mut().payload.take(),
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub enum PayloadRuntimeError {
    Event {
        block: ContentId,
        error: String,
    },
    RuntimeUnavailable(ContentId),
    InvalidPayloadKind(ContentId),
    ControllerUnavailable {
        block: ContentId,
        factory: crate::type_::ControllerFactory,
    },
}
impl PayloadRuntimeError {
    pub fn block(&self) -> ContentId {
        match *self {
            Self::Event { block, .. } => block,
            Self::RuntimeUnavailable(id) | Self::InvalidPayloadKind(id) => id,
            Self::ControllerUnavailable { block, .. } => block,
        }
    }
}
impl fmt::Display for PayloadRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Event { block, error } => {
                write!(f, "block {block} event dispatch failed: {error}")
            }
            Self::RuntimeUnavailable(id) => {
                write!(f, "payload runtime for block {id} is not ported")
            }
            Self::InvalidPayloadKind(id) => write!(f, "block {id} cannot accept this payload kind"),
            Self::ControllerUnavailable { block, factory } => write!(
                f,
                "block {block} requires controller {factory:?}, which has no runtime implementation"
            ),
        }
    }
}
impl std::error::Error for PayloadRuntimeError {}
#[derive(Default)]
pub struct PayloadRuntime {
    pub definitions: BTreeMap<u64, Definition<PayloadDefinition>>,
    pub states: BTreeMap<EntityId, PayloadState>,
    pub events: Vec<super::update::PayloadEvent>,
}
impl PayloadRuntime {
    pub fn unit_on(
        world: &World,
        units: &UnitWorld,
        receiver: &crate::world::BuildingRef,
        unit: &mut Unit,
    ) {
        let building = super::update::resolve_payload_build(world, units, receiver, Some(unit));
        let Some(definition) = world.payloads.definitions.get(&building.block.object_id()) else {
            return;
        };
        let movement = {
            let definition = definition.borrow();
            let block = match &*definition {
                PayloadDefinition::Conveyor(block) => block,
                PayloadDefinition::Router(block) => &block.conveyor,
                _ => return,
            };
            super::update::payload_state(world, units, receiver, Some(unit))
                .conveyor()
                .unit_movement(block, building, world.resolve_block(&building.block), unit.mass())
        };
        if let Some(movement) = movement {
            let unit_type = units.resolve_unit_type(unit.type_ref());
            unit.move_by(unit_type, world, movement.x, movement.y);
        }
    }
    pub fn maximum_accepted(
        world: &World,
        id: EntityId,
        item: &ContentRef,
        context: ItemContext<'_>,
    ) -> Option<i32> {
        let building = &world.buildings[&id];
        match &*world
            .payloads
            .definitions
            .get(&building.block.object_id())?
            .borrow()
        {
            PayloadDefinition::Units(config) => Some(config.maximum_accepted(
                world.resolve_block(&building.block),
                item,
                building.team,
                &world.items,
                context,
            )),
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                Some(BlockProducer::get_maximum_accepted(
                    world
                        .payloads
                        .recipe(id, &building.block)
                        .as_ref()
                        .map(|reference| world.resolve_block(reference)),
                    item,
                ))
            }
            _ => None,
        }
    }
    pub fn state_revision(&self, block: &ContentRef) -> Option<i8> {
        self.definitions.get(&block.object_id()).map(|handle| {
            let guard = handle.borrow();
            let definition = &*guard;
            if let PayloadDefinition::Units(config) = definition {
                return config.revision() as i8;
            }
            if let PayloadDefinition::Extra(config) = definition {
                return config.revision() as i8;
            }
            if matches!(
                definition,
                PayloadDefinition::Router(_)
                    | PayloadDefinition::Loader(_)
                    | PayloadDefinition::Unloader(_)
            ) {
                1
            } else {
                0
            }
        })
    }
    pub fn install_new_state(&mut self, id: EntityId, block: &ContentRef, rotation: i32) {
        let Some(state) = self.create_payload_state(block, rotation) else {
            return;
        };
        self.states.insert(id, state);
    }
    pub fn create_payload_state(&self, block: &ContentRef, _rotation: i32) -> Option<PayloadState> {
        let definition = self.definitions.get(&block.object_id())?.borrow();
        Some(match &*definition {
            PayloadDefinition::Block(_) => PayloadState::Block(PayloadBlockState::default()),
            PayloadDefinition::UnitBlock(_) => PayloadState::UnitBlock(UnitBuild::default()),
            PayloadDefinition::Conveyor(_) => {
                PayloadState::Conveyor(PayloadConveyorState::default())
            }
            PayloadDefinition::Router(_) => PayloadState::Router(PayloadRouterState::new(0)),
            PayloadDefinition::Void(_) => PayloadState::Void(PayloadBlockState::default()),
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                PayloadState::Producer(BlockProducerState::default())
            }
            PayloadDefinition::Loader(_) => PayloadState::Loader(PayloadLoaderState::default()),
            PayloadDefinition::Unloader(_) => {
                PayloadState::Unloader(PayloadUnloaderState::default())
            }
            PayloadDefinition::Units(config) => PayloadState::Units(config.create_state()),
            PayloadDefinition::Extra(config) => PayloadState::Extra(config.create_state()),
        })
    }
    pub fn on_added(&mut self, id: EntityId, rotation: i32) {
        if let Some(PayloadState::Router(state)) = self.states.get_mut(&id) {
            state.smooth_rot = rotation as f32 * 90.0;
        }
    }
    pub fn created(
        &mut self,
        id: EntityId,
        block: &ContentRef,
        context: BuildingCreateContext<'_>,
    ) {
        if let Some(handle) = self.definitions.get(&block.object_id()) {
            let guard = handle.borrow();
            let PayloadDefinition::Units(config) = &*guard else {
                return;
            };
            let PayloadState::Units(state) = self.states.get_mut(&id).unwrap() else {
                unreachable!()
            };
            config.created(state, context);
        }
    }
    pub fn payload_should_consume(
        &self,
        world: &World,
        building: &Building,
        state: &PayloadState,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        match state {
            PayloadState::Producer(state) => {
                let recipe = match &*self.definitions[&building.block.object_id()].borrow() {
                    PayloadDefinition::SingleBlockProducer(block) => Some(block.result.clone()),
                    PayloadDefinition::Constructor(_) => state.recipe.clone(),
                    _ => unreachable!(),
                };
                building.enabled && recipe.is_some() && state.payload.payload.is_none()
            }
            PayloadState::Loader(state) => state.should_consume(),
            PayloadState::Unloader(state) => state.loader.should_consume(),
            PayloadState::Units(unit_state) => {
                use crate::world::blocks::units::UnitState;
                match unit_state {
                    UnitState::Factory(state) => state.should_consume(building, &game.rules.borrow(), game.tick),
                    UnitState::Reconstructor(state) => state.should_consume(building, &game.rules.borrow(), game.tick),
                    UnitState::Assembler(assembler) => assembler.should_consume(
                        &self.definitions[&building.block.object_id()], world, state, building, units, game),
                    UnitState::AssemblerModule(_) => building.should_consume(),
                }
            }
            PayloadState::Extra(state) => {
                let PayloadDefinition::Extra(config) =
                    &*self.definitions[&building.block.object_id()].borrow()
                else {
                    unreachable!()
                };
                config.should_consume(state, building)
            }
            PayloadState::Block(_)
            | PayloadState::UnitBlock(_)
            | PayloadState::Conveyor(_)
            | PayloadState::Router(_)
            | PayloadState::Void(_) => building.should_consume(),
        }
    }
    pub fn take_payload_state(&mut self, id: EntityId) -> Option<PayloadState> {
        let mut state = self.states.remove(&id)?;
        if let PayloadState::Block(base) | PayloadState::Void(base) = &mut state {
            base.carried = true;
        }
        if let PayloadState::UnitBlock(state) = &mut state {
            state.payload.carried = true;
        }
        if let PayloadState::Producer(state) = &mut state {
            state.payload.carried = true;
        }
        if let PayloadState::Loader(state) = &mut state {
            state.base.carried = true;
        }
        if let PayloadState::Unloader(state) = &mut state {
            state.loader.base.carried = true;
        }
        if let PayloadState::Units(state) = &mut state {
            state.base_mut().carried = true;
        }
        if let PayloadState::Extra(state) = &mut state {
            state.base_mut().carried = true;
        }
        Some(state)
    }
    pub fn restore_payload_state(&mut self, id: EntityId, state: PayloadState) {
        self.states.insert(id, state);
    }
    pub fn recipe(&self, id: EntityId, block: &ContentRef) -> Option<ContentRef> {
        match &*self.definitions[&block.object_id()].borrow() {
            PayloadDefinition::SingleBlockProducer(def) => Some(def.result.clone()),
            PayloadDefinition::Constructor(_) => {
                let PayloadState::Producer(state) = &self.states[&id] else {
                    unreachable!()
                };
                state.recipe.clone()
            }
            _ => None,
        }
    }
    pub fn accept_item(
        world: &World,
        id: EntityId,
        source: TilePosition,
        item: &ContentRef,
        item_context: ItemContext<'_>,
    ) -> Option<bool> {
        let building = &world.buildings[&id];
        let definition = world
            .payloads
            .definitions
            .get(&building.block.object_id())?
            .borrow();
        match &*definition {
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                Some(BlockProducer::accept_item(
                    world
                        .payloads
                        .recipe(id, &building.block)
                        .as_ref()
                        .map(|reference| world.resolve_block(reference)),
                    building,
                    item,
                ))
            }
            PayloadDefinition::Loader(block) => Some(block.accept_item(
                world.resolve_block(&building.block),
                building,
                is_unloader(world, source),
            )),
            PayloadDefinition::Unloader(block) => Some(block.accept_item()),
            PayloadDefinition::Units(config) => {
                let PayloadState::Units(state) = &world.payloads.states[&id] else {
                    unreachable!()
                };
                Some(config.accept_item(
                    world.resolve_block(&building.block),
                    state,
                    building,
                    item,
                    &world.items,
                    item_context,
                ))
            }
            _ => None,
        }
    }
    /// Loader calls payload.build.acceptItem(payload.build, item): the source
    /// is this same carried object, not a tile lookup for Vars.emptyTile.
    pub fn payload_accept_item(
        &self,
        world: &World,
        building: &Building,
        state: &PayloadState,
        item: &ContentRef,
        item_context: ItemContext<'_>,
    ) -> bool {
        match &*self.definitions[&building.block.object_id()].borrow() {
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                let PayloadState::Producer(state) = state else {
                    unreachable!()
                };
                let recipe = match &*self.definitions[&building.block.object_id()].borrow() {
                    PayloadDefinition::SingleBlockProducer(block) => Some(block.result.clone()),
                    PayloadDefinition::Constructor(_) => state.recipe.clone(),
                    _ => unreachable!(),
                };
                BlockProducer::accept_item(
                    recipe
                        .as_ref()
                        .map(|reference| world.resolve_block(reference)),
                    building,
                    item,
                )
            }
            PayloadDefinition::Loader(block) => {
                block.accept_item(world.resolve_block(&building.block), building, false)
            }
            PayloadDefinition::Unloader(block) => block.accept_item(),
            PayloadDefinition::Units(config) => {
                let PayloadState::Units(state) = state else {
                    unreachable!()
                };
                config.accept_item(
                    world.resolve_block(&building.block),
                    state,
                    building,
                    item,
                    &world.items,
                    item_context,
                )
            }
            PayloadDefinition::Block(_)
            | PayloadDefinition::UnitBlock(_)
            | PayloadDefinition::Extra(_)
            | PayloadDefinition::Conveyor(_)
            | PayloadDefinition::Router(_)
            | PayloadDefinition::Void(_) => {
                building.accept_item(world.resolve_block(&building.block), item)
            }
        }
    }
    pub fn payload_accept_liquid(
        &self,
        world: &World,
        building: &Building,
        _state: &PayloadState,
        liquid: &ContentRef,
    ) -> bool {
        match &*self.definitions[&building.block.object_id()].borrow() {
            PayloadDefinition::Loader(block) => block.accept_liquid(building, liquid, false),
            PayloadDefinition::Unloader(block) => block.accept_liquid(),
            PayloadDefinition::Block(_)
            | PayloadDefinition::UnitBlock(_)
            | PayloadDefinition::Extra(_)
            | PayloadDefinition::Conveyor(_)
            | PayloadDefinition::Router(_)
            | PayloadDefinition::Void(_)
            | PayloadDefinition::Constructor(_)
            | PayloadDefinition::SingleBlockProducer(_)
            | PayloadDefinition::Units(_) => {
                building.accept_liquid(world.resolve_block(&building.block), liquid)
            }
        }
    }
    pub fn accept_liquid(
        world: &World,
        id: EntityId,
        source: TilePosition,
        liquid: &ContentRef,
    ) -> Option<bool> {
        let building = &world.buildings[&id];
        match &*world
            .payloads
            .definitions
            .get(&building.block.object_id())?
            .borrow()
        {
            PayloadDefinition::Loader(block) => {
                Some(block.accept_liquid(building, liquid, is_unloader(world, source)))
            }
            PayloadDefinition::Unloader(block) => Some(block.accept_liquid()),
            _ => None,
        }
    }
    pub fn requested_power(world: &World, position: TilePosition) -> Option<f32> {
        let building = world.build_at(position).unwrap();
        world
            .payloads
            .definitions
            .get(&building.block.object_id())?;
        world.payloads.payload_requested_power(
            building,
            &world.payloads.states[&building.id],
            world,
        )
    }
    pub fn payload_requested_power(
        &self,
        building: &Building,
        state: &PayloadState,
        world: &World,
    ) -> Option<f32> {
        let definition = self.definitions.get(&building.block.object_id())?.borrow();
        match state {
            PayloadState::Units(state) => {
                // Input availability can stay true after cancellation or while the exit is blocked.
                let idle = match state {
                    UnitState::Factory(factory) => !factory.has_production_work(),
                    UnitState::Reconstructor(reconstructor) => !reconstructor.constructing,
                    _ => return None,
                };
                let block = world.resolve_block(&building.block);
                if idle && block.is_vanilla() {
                    return Some(block.cons_power.as_ref()?.requested_power(building, false));
                }
                None
            }
            PayloadState::Producer(state) => {
                let power = world.resolve_block(&building.block).cons_power.as_ref()?;
                let recipe = match &*definition {
                    PayloadDefinition::Constructor(_) => state.recipe.as_ref(),
                    PayloadDefinition::SingleBlockProducer(config) => Some(&config.result),
                    _ => unreachable!(),
                };
                let active = state.should_consume(building, recipe.map(|r| world.resolve_block(r)));
                Some(power.requested_power(building, active))
            }
            PayloadState::Loader(state) | PayloadState::Unloader(PayloadUnloaderState { loader: state, .. }) => {
                let block = definition.as_loader().unwrap();
                if !block.dynamic_power_active {
                    let power = world.resolve_block(&building.block).cons_power.as_ref()?;
                    return Some(power.requested_power(building, state.should_consume()));
                }
                let has_battery = state.base.payload.as_ref()
                    .and_then(super::payload_loader::build_reference)
                    .is_some_and(|reference| {
                        let payload_build = if reference == building.reference {
                            building
                        } else if let Some(body) = world.buildings.values().find(|body| body.reference == reference) {
                            body
                        } else {
                            &world.building_owned_state(&reference).unwrap().build
                        };
                        world.resolve_block(&payload_build.block).cons_power.as_ref()
                            .is_some_and(|power| power.power().buffered)
                    });
                Some(block.power_usage(state, has_battery))
            }
            PayloadState::Extra(PayloadExtraState::Deconstructor(state)) => {
                let power = world.resolve_block(&building.block).cons_power.as_ref()?;
                Some(power.requested_power(building, state.should_consume(building)))
            }
            _ => None,
        }
    }
    pub fn power_production(world: &World, position: TilePosition) -> Option<f32> {
        let building = world.build_at(position).unwrap();
        world
            .payloads
            .definitions
            .get(&building.block.object_id())?;
        world
            .payloads
            .payload_power_production(building, &world.payloads.states[&building.id])
    }
    pub fn payload_power_production(
        &self,
        building: &Building,
        state: &PayloadState,
    ) -> Option<f32> {
        match &*self.definitions.get(&building.block.object_id())?.borrow() {
            PayloadDefinition::Unloader(_) => {
                let PayloadState::Unloader(state) = state else {
                    unreachable!()
                };
                Some(state.last_output_power)
            }
            _ => None,
        }
    }
    pub(super) fn unported_override(block: &Block) -> bool {
        matches!(
            block.subclass.as_deref(),
            Some(
                "PayloadBlock"
                    | "UnitBlock"
                    | "PayloadConveyor"
                    | "PayloadRouter"
                    | "PayloadLoader"
                    | "PayloadUnloader"
                    | "PayloadDeconstructor"
                    | "PayloadMassDriver"
                    | "PayloadSource"
                    | "PayloadVoid"
                    | "Constructor"
                    | "SingleBlockProducer"
                    | "BlockProducer"
                    | "UnitFactory"
                    | "Reconstructor"
                    | "UnitAssembler"
                    | "UnitAssemblerModule"
                    | "UnitPayloadLoader"
            )
        )
    }
}
impl World {
    /// acceptPayload for CommandAI's borrowed tmpUnitPayload. The incoming
    /// Unit remains the actual detached object throughout synchronous listeners.
    fn check_borrowed_unit_payload_ref(
        &self,
        receiver: &crate::world::BuildingRef,
        source: &crate::world::BuildingRef,
        unit: &Unit,
        units: &UnitWorld,
        game: &GameState,
    ) -> Result<PayloadAcceptance, PayloadRuntimeError> {
        let detached = Some(unit);
        let building =
            self.resolve_building_ref_with_detached(units, receiver, &[], detached.as_slice(), &[]);
        let source_build =
            self.resolve_building_ref_with_detached(units, source, &[], detached.as_slice(), &[]);
        let carried = self.building_owned_state(receiver);
        if let Some(turret_definition) =
            self.defense.turrets.blocks.get(&building.block.object_id())
        {
            let turret_guard = turret_definition.borrow();
            if let crate::world::blocks::defense::turrets::TurretDefinition::PayloadAmmo(config) =
                &*turret_guard
            {
                let turret = if let Some(payload) = carried {
                    payload.defense.as_ref().unwrap().turret.as_ref().unwrap()
                } else {
                    &self.defense.turrets.states[&building.id]
                };
                let crate::world::blocks::defense::turrets::TurretSpecialState::PayloadAmmo(state) =
                    &turret.special
                else {
                    unreachable!()
                };
                return Ok(PayloadAcceptance::Complete(state.accept_payload(
                    config,
                    &super::PayloadContent::Unit(unit.type_ref().clone()),
                )));
            }
        }
        let Some(definition) = self.payloads.definitions.get(&building.block.object_id()) else {
            return if PayloadRuntime::unported_override(self.resolve_block(&building.block)) {
                Err(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))
            } else {
                Ok(PayloadAcceptance::Complete(false))
            };
        };
        let guard = definition.borrow();
        let definition = &*guard;
        let state = if let Some(payload) = carried {
            payload.payloads.as_deref().unwrap()
        } else {
            &self.payloads.states[&building.id]
        };
        if let (PayloadDefinition::Extra(config), PayloadState::Extra(state)) = (definition, state)
        {
            let (accepted, overlay) = config.check_borrowed_unit_payload(
                state,
                building,
                source,
                unit,
                self,
                units,
                &game.rules.borrow(),
            );
            return Ok(match overlay {
                Some(duration) => PayloadAcceptance::ReceiverOverlay {
                    receiver: receiver.clone(),
                    accepted,
                    duration,
                },
                None => PayloadAcceptance::Complete(accepted),
            });
        }
        let mut warning = false;
        let accepted = match (definition, state) {
            (PayloadDefinition::Units(config), PayloadState::Units(state)) => config
                .accept_borrowed_unit_payload(
                    state,
                    self,
                    building,
                    source_build,
                    unit,
                    units,
                    game,
                    || warning = true,
                    detached,
                ),
            (PayloadDefinition::UnitBlock(_), PayloadState::UnitBlock(state)) => state.payload.accept_payload(),
            (PayloadDefinition::Block(_), PayloadState::Block(state))
            | (PayloadDefinition::Void(_), PayloadState::Void(state)) => state.accept_payload(),
            (PayloadDefinition::Conveyor(config), PayloadState::Conveyor(state)) => {
                state.item.is_none()
                    && unit.hit_size / TILE_SIZE <= config.payload_limit
                    && (source == receiver || (building.enabled && state.progress <= 5.0))
            }
            (PayloadDefinition::Router(config), PayloadState::Router(state)) => {
                state.conveyor.item.is_none()
                    && unit.hit_size / TILE_SIZE <= config.conveyor.payload_limit
                    && (source == receiver || (building.enabled && state.conveyor.progress <= 5.0))
            }
            (PayloadDefinition::Constructor(_), PayloadState::Producer(_))
            | (PayloadDefinition::SingleBlockProducer(_), PayloadState::Producer(_))
            | (PayloadDefinition::Loader(_), PayloadState::Loader(_))
            | (PayloadDefinition::Unloader(_), PayloadState::Unloader(_)) => false,
            _ => unreachable!("payload state matches registered definition"),
        };
        if warning {
            let PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) = definition else {
                unreachable!()
            };
            Ok(PayloadAcceptance::CannotUpgrade {
                receiver: receiver.clone(),
                upgrade: config.upgrade(unit.type_ref()).unwrap(),
            })
        } else {
            Ok(PayloadAcceptance::Complete(accepted))
        }
    }
    pub fn accept_unit_payload_with_frame(
        &mut self,
        id: EntityId,
        source: EntityId,
        unit: &mut Unit,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<bool, PayloadRuntimeError> {
        let receiver = self.buildings[&id].object_ref();
        let source = self.buildings[&source].object_ref();
        self.accept_unit_payload_ref_with_frame(&receiver, &source, unit, units, combat, frame)
    }
    pub fn accept_unit_payload_ref_with_frame(
        &mut self,
        receiver: &crate::world::BuildingRef,
        source: &crate::world::BuildingRef,
        unit: &mut Unit,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<bool, PayloadRuntimeError> {
        let decision =
            self.check_borrowed_unit_payload_ref(receiver, source, unit, units, &frame.state)?;
        self.apply_payload_acceptance(&decision, units, Some(&mut *unit));
        if let PayloadAcceptance::CannotUpgrade { receiver, .. } = &decision {
            let block = self
                .resolve_building_ref_with_detached(units, receiver, &[], &[&*unit], &[])
                .block
                .id();
            frame
                .fire_trigger_with_detached(
                    self,
                    units,
                    combat,
                    crate::game::event_type::Trigger::CannotUpgrade,
                    Some(&mut *unit),
                    None,
                )
                .map_err(|error| PayloadRuntimeError::Event {
                    block,
                    error: error.to_string(),
                })?;
        }
        Ok(self
            .finish_payload_accept(&decision, units, &frame.state, &[&*unit])
            .0)
    }
    pub fn configure_payload_extra(
        &mut self,
        receiver: &crate::world::BuildingRef,
        config: super::extra_runtime::PayloadExtraConfig,
        selection: &super::payload_source::PayloadSourceSelection<'_>,
        units: &mut UnitWorld,
        detached: Option<&mut Unit>,
    ) -> bool {
        let building =
            super::update::resolve_payload_build(self, units, receiver, detached.as_deref());
        let definition = self.payloads.definitions[&building.block.object_id()].clone();
        if !matches!(&*definition.borrow(), PayloadDefinition::Extra(_)) {
            return false;
        }
        super::extra_runtime::PayloadExtraDefinition::configure_ref(
            &definition,
            self,
            units,
            receiver,
            config,
            selection,
            detached,
        )
    }

    pub fn payload_extra_config(
        &self,
        receiver: &crate::world::BuildingRef,
        units: &UnitWorld,
        detached: Option<&Unit>,
    ) -> Option<super::extra_runtime::PayloadExtraConfig> {
        let building = super::update::resolve_payload_build(self, units, receiver, detached);
        let PayloadState::Extra(state) =
            super::update::payload_state(self, units, receiver, detached)
        else {
            return None;
        };
        state.config(building)
    }
    pub fn configure_payload_router(
        &mut self,
        id: EntityId,
        sorted: Option<super::PayloadContent>,
    ) -> bool {
        let block = self.buildings[&id].block.clone();
        if !matches!(
            self.payloads.definitions.get(&block.object_id()).map(|definition| definition.borrow()),
            Some(ref definition) if matches!(&**definition, PayloadDefinition::Router(_))
        ) {
            return false;
        }
        let PayloadState::Router(state) = self.payloads.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        // The registered config handlers assign sorted only; checkMatch is
        // invoked by handlePayload/read, not by the configuration callback.
        state.sorted = sorted;
        true
    }
    pub fn configure_payload_constructor(
        &mut self,
        id: EntityId,
        recipe: Option<ContentRef>,
        rules: &crate::game::Rules,
        visibility: Option<&crate::world::meta::VisibilityContext>,
        advanced_launch_pad_unlocked: bool,
        planet: Option<ContentId>,
        sun: ContentId,
    ) -> bool {
        let block = self.buildings[&id].block.clone();
        let PayloadDefinition::Constructor(constructor) =
            &*self.payloads.definitions[&block.object_id()].borrow()
        else {
            return false;
        };
        let allowed = recipe.as_ref().is_some_and(|reference| {
            let block = self.resolve_block(reference);
            constructor.can_produce(
                block,
                block.is_visible(rules, visibility, advanced_launch_pad_unlocked),
                block.is_banned(rules),
                block.environment_buildable(planet, sun),
            )
        });
        let PayloadState::Producer(state) = self.payloads.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        if recipe.is_none() {
            state.recipe = None;
            return true;
        }
        if state.recipe != recipe {
            state.progress = 0.0;
        }
        if allowed {
            state.recipe = recipe;
        }
        allowed
    }

    pub fn building_payload(&self, id: EntityId) -> Result<Option<&PayloadRef>, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        if let Some(state) = self.payloads.states.get(&id) {
            return Ok(state.payload());
        }
        if PayloadRuntime::unported_override(self.resolve_block(&building.block)) {
            Err(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))
        } else {
            Ok(None)
        }
    }
    pub fn building_payload_ref(
        &self,
        units: &UnitWorld,
        reference: &crate::world::BuildingRef,
        detached: Option<&Unit>,
    ) -> Result<Option<PayloadRef>, PayloadRuntimeError> {
        let building = self.resolve_building_ref_with_detached(units, reference, &[], detached.as_slice(), &[]);
        if let Some((&id, _)) = self.buildings.iter()
            .find(|(_, live)| live.reference == *reference)
        {
            if let Some(state) = self.payloads.states.get(&id) {
                return Ok(state.payload().cloned());
            }
        }
        if let Some(owned) = self.building_owned_state(reference) {
            return owned.payload(self).map(|payload| payload.cloned());
        }
        if PayloadRuntime::unported_override(self.resolve_block(&building.block)) {
            Err(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))
        } else {
            Ok(None)
        }
    }
    pub fn accept_payload(
        &mut self,
        id: EntityId,
        source: EntityId,
        payload: &PayloadRef,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<bool, PayloadRuntimeError> {
        let receiver = self.buildings[&id].object_ref();
        let source = self.buildings[&source].object_ref();
        self.accept_payload_ref(&receiver, &source, payload, units, combat, frame)
    }
    pub fn accept_payload_ref(
        &mut self,
        receiver: &crate::world::BuildingRef,
        source: &crate::world::BuildingRef,
        payload: &PayloadRef,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<bool, PayloadRuntimeError> {
        let (decision, overlay) = self.check_payload_accept_readonly_ref(
            receiver, source, payload, units, &frame.state, None,
        )?;
        self.apply_payload_acceptance(&decision, units, None);
        show_acceptance_overlay(payload, overlay);
        if let PayloadAcceptance::CannotUpgrade { receiver, .. } = &decision {
            let block = self.resolve_building_ref(units, receiver, None).block.id();
            frame.fire_trigger_with_detached(
                self, units, combat, crate::game::event_type::Trigger::CannotUpgrade, None, None,
            ).map_err(|error| PayloadRuntimeError::Event { block, error: error.to_string() })?;
        }
        let (accepted, cancel) = self.finish_payload_accept(&decision, units, &frame.state, &[]);
        if cancel {
            show_acceptance_overlay(payload, Some("cancel"));
        }
        Ok(accepted)
    }
    pub fn accept_carrier_payload(
        &mut self,
        id: EntityId,
        source: EntityId,
        carrier: &mut Unit,
        index: usize,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<bool, PayloadRuntimeError> {
        let receiver = self.buildings[&id].object_ref();
        let source = self.buildings[&source].object_ref();
        self.accept_carrier_payload_ref(&receiver, &source, carrier, index, units, combat, frame)
    }
    pub fn accept_carrier_payload_ref(
        &mut self,
        receiver: &crate::world::BuildingRef,
        source: &crate::world::BuildingRef,
        carrier: &mut Unit,
        index: usize,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<bool, PayloadRuntimeError> {
        let payload = carrier.payloads.index(index);
        let (decision, overlay) = self.check_payload_accept_readonly_ref(
            receiver,
            source,
            &payload,
            units,
            &frame.state,
            Some(carrier),
        )?;
        self.apply_payload_acceptance(&decision, units, Some(&mut *carrier));
        show_acceptance_overlay(&payload, overlay);
        if let PayloadAcceptance::CannotUpgrade { receiver, .. } = &decision {
            let block = self
                .resolve_building_ref_with_detached(units, receiver, &[], &[&*carrier], &[])
                .block
                .id();
            frame
                .fire_trigger_with_detached(
                    self,
                    units,
                    combat,
                    crate::game::event_type::Trigger::CannotUpgrade,
                    Some(&mut *carrier),
                    None,
                )
                .map_err(|error| PayloadRuntimeError::Event {
                    block,
                    error: error.to_string(),
                })?;
        }
        let (accepted, cancel) =
            self.finish_payload_accept(&decision, units, &frame.state, &[&*carrier]);
        if cancel {
            show_acceptance_overlay(&payload, Some("cancel"));
        }
        Ok(accepted)
    }
    pub(crate) fn check_payload_accept(
        &self,
        id: EntityId,
        source: EntityId,
        payload: &PayloadRef,
        units: &UnitWorld,
        game: &GameState,
    ) -> Result<PayloadAcceptance, PayloadRuntimeError> {
        self.check_payload_accept_ref(
            &self.buildings[&id].reference,
            &self.buildings[&source].reference,
            payload,
            units,
            game,
            None,
        )
    }
    pub(crate) fn check_payload_accept_ref(
        &self,
        receiver: &crate::world::BuildingRef,
        source: &crate::world::BuildingRef,
        payload: &PayloadRef,
        units: &UnitWorld,
        game: &GameState,
        detached: Option<&Unit>,
    ) -> Result<PayloadAcceptance, PayloadRuntimeError> {
        let (decision, overlay) = self
            .check_payload_accept_readonly_ref(receiver, source, payload, units, game, detached)?;
        show_acceptance_overlay(payload, overlay);
        Ok(decision)
    }
    pub(crate) fn check_payload_accept_readonly_ref(
        &self,
        receiver: &crate::world::BuildingRef,
        source: &crate::world::BuildingRef,
        payload: &PayloadRef,
        units: &UnitWorld,
        game: &GameState,
        detached: Option<&Unit>,
    ) -> Result<(PayloadAcceptance, Option<&'static str>), PayloadRuntimeError> {
        let building =
            self.resolve_building_ref_with_detached(units, receiver, &[], detached.as_slice(), &[]);
        let source_build =
            self.resolve_building_ref_with_detached(units, source, &[], detached.as_slice(), &[]);
        let carried = self.building_owned_state(receiver);
        let content = payload_content_ref(self, units, payload, detached);
        let turret_accepts = if let Some(carried) = carried {
            carried
                .defense
                .as_ref()
                .and_then(|state| self.defense.accept_payload_state(building, state, &content))
        } else {
            self.defense.turrets.accept_payload(building, &content)
        };
        if let Some(accepted) = turret_accepts {
            return Ok((PayloadAcceptance::Complete(accepted), None));
        }
        let Some(definition) = self.payloads.definitions.get(&building.block.object_id()) else {
            return if PayloadRuntime::unported_override(self.resolve_block(&building.block)) {
                Err(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))
            } else {
                Ok((PayloadAcceptance::Complete(false), None))
            };
        };
        let guard = definition.borrow();
        let definition = &*guard;
        let state = if let Some(carried) = carried {
            carried.payloads.as_deref().unwrap()
        } else {
            &self.payloads.states[&building.id]
        };
        if let (PayloadDefinition::Extra(config), PayloadState::Extra(state)) = (definition, state)
        {
            let (accepted, overlay) = config.check_payload_accept(
                state,
                building,
                source,
                payload,
                self,
                units,
                &game.rules.borrow(),
                detached,
            );
            return Ok((
                match overlay {
                    Some(duration) => PayloadAcceptance::ReceiverOverlay {
                        receiver: receiver.clone(),
                        accepted,
                        duration,
                    },
                    None => PayloadAcceptance::Complete(accepted),
                },
                None,
            ));
        }
        let mut cannot_upgrade = false;
        let mut overlay = None;
        let accepted = match (definition, state) {
            (PayloadDefinition::Units(config), PayloadState::Units(state)) => config
                .check_payload_accept(
                    state,
                    self,
                    building,
                    source_build,
                    payload,
                    units,
                    game,
                    |value| overlay = Some(value),
                    || cannot_upgrade = true,
                    detached,
                ),
            (PayloadDefinition::UnitBlock(_), PayloadState::UnitBlock(state)) => state.payload.accept_payload(),
            (PayloadDefinition::Block(_), PayloadState::Block(state))
            | (PayloadDefinition::Void(_), PayloadState::Void(state)) => state.accept_payload(),
            (PayloadDefinition::Conveyor(block), PayloadState::Conveyor(state)) => {
                state.accept_payload(block, building, source == receiver, payload, self, units, detached)
            }
            (PayloadDefinition::Router(block), PayloadState::Router(state)) => {
                state.conveyor.accept_payload(
                    &block.conveyor,
                    building,
                    source == receiver,
                    payload,
                    self, units, detached,
                )
            }
            (
                PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_),
                PayloadState::Producer(_),
            ) => false,
            (PayloadDefinition::Loader(block), PayloadState::Loader(state)) => {
                block.accept_payload(state, payload, self, units, detached)
            }
            (PayloadDefinition::Unloader(block), PayloadState::Unloader(state)) => block
                .loader
                .accept_payload(&state.loader, payload, self, units, detached),
            _ => unreachable!("payload state matches its registered block"),
        };
        if cannot_upgrade {
            let PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) = definition else {
                unreachable!()
            };
            let reference = match &*payload.borrow() {
                Payload::Unit(payload) => payload.unit.clone(),
                _ => unreachable!(),
            };
            let unit = units.resolve_ref(self, &reference, detached);
            return Ok((
                PayloadAcceptance::CannotUpgrade {
                    receiver: receiver.clone(),
                    upgrade: config.upgrade(unit.type_ref()).unwrap(),
                },
                overlay,
            ));
        }
        Ok((PayloadAcceptance::Complete(accepted), overlay))
    }
    pub(crate) fn apply_payload_acceptance(
        &mut self,
        decision: &PayloadAcceptance,
        units: &mut UnitWorld,
        detached: Option<&mut Unit>,
    ) {
        if let PayloadAcceptance::ReceiverOverlay {
            receiver, duration, ..
        } = decision
        {
            super::update::with_payload_state(self, units, receiver, detached, |_, state| {
                let PayloadState::Extra(PayloadExtraState::Deconstructor(state)) = state else {
                    unreachable!()
                };
                state.overlay_time = *duration;
            });
        }
    }
    pub(crate) fn finish_payload_accept(
        &self,
        decision: &PayloadAcceptance,
        units: &UnitWorld,
        game: &GameState,
        detached_units: &[&Unit],
    ) -> (bool, bool) {
        match decision {
            PayloadAcceptance::Complete(accepted) => (*accepted, false),
            PayloadAcceptance::ReceiverOverlay { accepted, .. } => (*accepted, false),
            PayloadAcceptance::CannotUpgrade { receiver, upgrade } => {
                let building = self.resolve_building_ref_with_detached(
                    units,
                    receiver,
                    &[],
                    detached_units,
                    &[],
                );
                (
                    crate::world::blocks::units::Reconstructor::can_accept_target(
                        upgrade,
                        building.team,
                        units,
                        game,
                    ),
                    game.rules.borrow().is_unit_banned(upgrade),
                )
            }
        }
    }
    pub fn handle_payload(
        &mut self,
        id: EntityId,
        source: EntityId,
        payload: PayloadRef,
        units: &mut UnitWorld,
    ) -> Result<(), PayloadRuntimeError> {
        let receiver = self.buildings[&id].object_ref();
        let source = self.buildings[&source].object_ref();
        self.handle_payload_ref(&receiver, &source, payload, units, None)
    }
    pub fn handle_payload_ref(
        &mut self,
        receiver: &crate::world::BuildingRef,
        source: &crate::world::BuildingRef,
        payload: PayloadRef,
        units: &mut UnitWorld,
        mut detached: Option<&mut Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        // Ammo receivers read this call's current content from the same wrapper.
        let content = payload_content_ref(self, units, &payload, detached.as_deref());
        let handled = crate::world::building_ref::with_building_ref_detached(
            self, units, receiver, detached.as_deref_mut(), |target, world, _, _| {
                match target {
                    crate::world::building_ref::BuildingRefTarget::Live(id) => {
                        world.defense.turrets.handle_payload(&world.buildings[&id], &content)
                    }
                    crate::world::building_ref::BuildingRefTarget::Payload(receiver) => {
                        receiver.defense.as_mut().is_some_and(|state| {
                            world.defense.handle_payload_state(&receiver.build, state, &content)
                        })
                    }
                }
            },
        );
        if handled { return Ok(()); }
        let source_position = {
            let source = self.resolve_building_ref_with_detached(
                units, source, &[], detached.as_deref().as_slice(), &[],
            );
            (source.x, source.y)
        };
        let definition = {
            let building = super::update::resolve_payload_build(self, units, receiver, detached.as_deref());
            self.payloads.definitions.get(&building.block.object_id())
                .ok_or(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))?.clone()
        };
        let (position, rotation, hit_size) = payload_geometry(self, units, &payload, detached.as_deref());
        let time = self.time;
        super::update::with_payload_state_base(
            self, units, receiver, detached.as_deref_mut(), |base, building, state| {
                handle_payload_state(
                    &definition.borrow(), building, base, state, source == receiver,
                    source_position, payload, time, position, rotation, hit_size,
                );
            },
        );
        PayloadRuntime::update_payload_ref(self, units, receiver, detached.as_deref_mut());
        // Subclass continuations follow super.handlePayload's setter.
        super::update::with_payload_state(self, units, receiver, detached.as_deref_mut(), |building, state| {
            match state {
                PayloadState::Loader(state) => state.exporting = false,
                PayloadState::Unloader(state) => state.loader.exporting = false,
                PayloadState::Extra(PayloadExtraState::Deconstructor(state)) => state.accum = None,
                PayloadState::Router(state) if state.control_time < 0.0 => {
                    state.rec_dir = crate::world::Tile::relative_float(
                        source_position.0, source_position.1, building.x, building.y,
                    ) as i32;
                }
                _ => {}
            }
        });
        PayloadRuntime::check_router_match_ref(self, units, receiver, detached);
        Ok(())
    }
    pub fn handle_unit_payload(
        &mut self,
        id: EntityId,
        payload: PayloadRef,
        source_position: (f32, f32),
        units: &mut UnitWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<(), PayloadRuntimeError> {
        let receiver = self.buildings[&id].object_ref();
        self.control_select_unit_payload_ref(&receiver, payload, source_position, units, frame)
    }
    /// BuildingComp.handleUnitPayload's grabber and the concrete
    /// onControlSelect continuation, separated by Fx.unitDrop on the same unit.
    pub fn control_select_unit_payload_ref(
        &mut self,
        receiver: &crate::world::BuildingRef,
        payload: PayloadRef,
        source_position: (f32, f32),
        units: &mut UnitWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<(), PayloadRuntimeError> {
        let unit = match &*payload.borrow() {
            Payload::Unit(payload) => payload.unit.clone(),
            _ => unreachable!("BuildingComp.handleUnitPayload creates a UnitPayload"),
        };
        super::update::with_payload_state(self, units, receiver, None, |_, state| state.put(payload));
        let (x, y) = {
            let unit = units.resolve_ref(self, &unit, None);
            (unit.x, unit.y)
        };
        frame.emit_plain_effect(
            &self.timers, "unitDrop", x, y, 0.0, crate::arc::graphics::Color::WHITE,
        );
        let rotation = units.resolve_ref(self, &unit, None).rotation;
        let definition = {
            let building = super::update::resolve_payload_build(self, units, receiver, None);
            self.payloads.definitions.get(&building.block.object_id())
                .ok_or(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))?.clone()
        };
        super::update::with_payload_state_base(self, units, receiver, None, |base, building, state| {
            finish_control_select_unit_payload_state(
                &definition.borrow(), building, base, state, source_position, rotation,
            );
        });
        PayloadRuntime::check_router_match_ref(self, units, receiver, None);
        Ok(())
    }
    pub fn handle_unit_payload_ref(
        &mut self,
        receiver: &crate::world::BuildingRef,
        payload: PayloadRef,
        units: &mut UnitWorld,
        mut detached: Option<&mut Unit>,
    ) -> Result<(), PayloadRuntimeError> {
        let (position, rotation, _) = payload_geometry(self, units, &payload, detached.as_deref());
        let definition = {
            let building = super::update::resolve_payload_build(self, units, receiver, detached.as_deref());
            self.payloads.definitions.get(&building.block.object_id())
                .ok_or(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))?.clone()
        };
        super::update::with_payload_state_base(
            self, units, receiver, detached.as_deref_mut(), |base, building, state| {
                handle_unit_payload_state(&definition.borrow(), building, base, state, payload, position, rotation)
            },
        )?;
        PayloadRuntime::check_router_match_ref(self, units, receiver, detached);
        Ok(())
    }
    pub fn can_enter_unit_payload(
        &self,
        id: EntityId,
        unit: &Unit,
        unit_type: &UnitType,
        units: &UnitWorld,
        game: &GameState,
    ) -> Result<bool, PayloadRuntimeError> {
        let reference = self.buildings[&id].object_ref();
        self.can_enter_unit_payload_ref(&reference, unit, unit_type, units, game)
    }
    pub fn can_enter_unit_payload_ref(
        &self,
        reference: &crate::world::BuildingRef,
        unit: &Unit,
        unit_type: &UnitType,
        units: &UnitWorld,
        game: &GameState,
    ) -> Result<bool, PayloadRuntimeError> {
        let building = self.resolve_building_ref_with_detached(units, reference, &[], &[unit], &[]);
        let Some(definition) = self.payloads.definitions.get(&building.block.object_id()) else {
            return if PayloadRuntime::unported_override(self.resolve_block(&building.block)) {
                Err(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))
            } else {
                Ok(false)
            };
        };
        let state = super::update::payload_state(self, units, reference, Some(unit));
        if unit.spawned_by_core
            || !unit_type.allowed_in_payloads
            || state.payload().is_some()
        {
            return Ok(false);
        }
        let guard = definition.borrow();
        match &*guard {
            PayloadDefinition::Units(config) => {
                let PayloadState::Units(state) = state else {
                    unreachable!()
                };
                Ok(
                    config.accept_unit_payload(state, self, building, unit, units, game)
                        && if unit.is_grounded()
                            && !unit_type.allow_leg_step
                            && self.resolve_block(&building.block).solid
                        {
                            unit.within(
                                building.x,
                                building.y,
                                self.resolve_block(&building.block).size as f32 * TILE_SIZE * 0.7
                                    + unit.hit_size / 2.0,
                            )
                        } else {
                            self.tile(unit.tile_x(), unit.tile_y()).is_some_and(|tile| {
                                tile.build.as_ref() == Some(&building.reference)
                            })
                        },
                )
            }
            PayloadDefinition::Extra(config) => {
                let PayloadState::Extra(state) = state else {
                    unreachable!()
                };
                Ok(config.accept_unit_payload(
                    state,
                    unit,
                    unit_type,
                    &crate::content::runtime_context::RuntimeUnitRequirements {
                        world: self,
                        units,
                    },
                ) && if unit.is_grounded()
                    && !unit_type.allow_leg_step
                    && self.resolve_block(&building.block).solid
                {
                    unit.within(
                        building.x,
                        building.y,
                        self.resolve_block(&building.block).size as f32 * TILE_SIZE * 0.7
                            + unit.hit_size / 2.0,
                    )
                } else {
                    self.tile(unit.tile_x(), unit.tile_y())
                        .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference))
                })
            }
            PayloadDefinition::Block(_) | PayloadDefinition::UnitBlock(_) => Ok(false),
            PayloadDefinition::Void(block) => Ok(
                if unit.is_grounded()
                    && !unit_type.allow_leg_step
                    && self.resolve_block(&building.block).solid
                {
                    unit.within(
                        building.x,
                        building.y,
                        self.resolve_block(&building.block).size as f32 * TILE_SIZE * 0.7
                            + unit.hit_size / 2.0,
                    )
                } else {
                    self.tile(unit.tile_x(), unit.tile_y())
                        .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference))
                },
            ),
            PayloadDefinition::Conveyor(block) => Ok(unit.hit_size / TILE_SIZE
                <= block.payload_limit
                && self
                    .tile(unit.tile_x(), unit.tile_y())
                    .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference))),
            PayloadDefinition::Router(block) => Ok(unit.hit_size / TILE_SIZE
                <= block.conveyor.payload_limit
                && self
                    .tile(unit.tile_x(), unit.tile_y())
                    .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference))),
            PayloadDefinition::Constructor(_)
            | PayloadDefinition::SingleBlockProducer(_)
            | PayloadDefinition::Loader(_)
            | PayloadDefinition::Unloader(_) => Ok(false),
        }
    }
    pub fn take_payload_ref(
        &mut self,
        units: &mut UnitWorld,
        reference: &crate::world::BuildingRef,
        detached: Option<&mut Unit>,
    ) -> Result<Option<PayloadRef>, PayloadRuntimeError> {
        crate::world::building_ref::with_building_ref_detached(
            self, units, reference, detached, |target, world, _, _| match target {
                crate::world::building_ref::BuildingRefTarget::Live(id) => world.take_payload(id),
                crate::world::building_ref::BuildingRefTarget::Payload(owned) => owned.take_payload(world),
            },
        )
    }
    pub fn take_payload(&mut self, id: EntityId) -> Result<Option<PayloadRef>, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        if let Some(state) = self.payloads.states.get_mut(&id) {
            return Ok(state.take());
        }
        if PayloadRuntime::unported_override(self.resolve_block(&building.block)) {
            Err(PayloadRuntimeError::RuntimeUnavailable(building.block.id()))
        } else {
            Ok(None)
        }
    }
}
fn is_unloader(world: &World, source: TilePosition) -> bool {
    let source = world.build_at(source).unwrap();
    matches!(
        world.payloads.definitions.get(&source.block.object_id()).map(|definition| definition.borrow()),
        Some(ref definition) if matches!(&**definition, PayloadDefinition::Unloader(_))
    )
}

fn handle_payload_state(
    definition: &PayloadDefinition,
    building: &Building,
    base: &Block,
    state: &mut PayloadState,
    source_is_self: bool,
    source_position: (f32, f32),
    payload: PayloadRef,
    time: f32,
    payload_position: (f32, f32),
    payload_rotation: f32,
    unit_hit_size: Option<f32>,
) {
    match (definition, state) {
        (PayloadDefinition::Extra(config), PayloadState::Extra(state)) => config.handle_payload_fields(
            state, building, base, source_position, payload, payload_position, payload_rotation, unit_hit_size,
        ),
        (PayloadDefinition::Conveyor(block), PayloadState::Conveyor(state)) => state.handle_payload_fields(
            block, building, base, source_is_self, source_position, payload, time,
        ),
        (PayloadDefinition::Router(block), PayloadState::Router(state)) => state.conveyor.handle_payload_fields(
            &block.conveyor, building, base, source_is_self, source_position, payload, time,
        ),
        (definition, state) => state.block_state_mut().handle_payload_fields(
            building, base, super::update::payload_block(definition), source_position, payload,
            payload_position, payload_rotation, unit_hit_size,
        ),
    }
}
fn finish_control_select_unit_payload_state(
    definition: &PayloadDefinition,
    building: &Building,
    base: &Block,
    state: &mut PayloadState,
    source_position: (f32, f32),
    rotation: f32,
) {
    let finish = |state: &mut PayloadBlockState| {
        state.finish_unit_payload(building, base, source_position, rotation);
    };
    match (definition, state) {
        (PayloadDefinition::Extra(_), PayloadState::Extra(state)) => finish(state.base_mut()),
        (PayloadDefinition::Units(_), PayloadState::Units(state)) => finish(state.base_mut()),
        (PayloadDefinition::Block(_), PayloadState::Block(state)) => finish(state),
        (PayloadDefinition::UnitBlock(_), PayloadState::UnitBlock(state)) => finish(&mut state.payload),
        (PayloadDefinition::Void(_), PayloadState::Void(state)) => finish(state),
        (PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_), PayloadState::Producer(state)) => finish(&mut state.payload),
        (PayloadDefinition::Loader(_), PayloadState::Loader(state)) => finish(&mut state.base),
        (PayloadDefinition::Unloader(_), PayloadState::Unloader(state)) => finish(&mut state.loader.base),
        (PayloadDefinition::Conveyor(_), PayloadState::Conveyor(_)) => {}
        (PayloadDefinition::Router(block), PayloadState::Router(state)) => {
            state.rec_dir = building.rotation;
        }
        _ => unreachable!("payload state matches its registered control-select block"),
    }
}
fn handle_unit_payload_state(
    definition: &PayloadDefinition,
    building: &Building,
    base: &Block,
    state: &mut PayloadState,
    payload: PayloadRef,
    payload_position: (f32, f32),
    rotation: f32,
) -> Result<(), PayloadRuntimeError> {
    if !matches!(&*payload.borrow(), Payload::Unit(_)) {
        return Err(PayloadRuntimeError::InvalidPayloadKind(building.block.id()));
    }
    match (definition, state) {
        (PayloadDefinition::Conveyor(_), PayloadState::Conveyor(state)) => state.item = Some(payload),
        (PayloadDefinition::Router(_), PayloadState::Router(state)) => {
            state.conveyor.item = Some(payload);
            state.rec_dir = building.rotation;
        }
        (definition, state) => state.block_state_mut().handle_unit_payload_fields(
            building, base, super::update::payload_block(definition), payload, payload_position, rotation,
        ),
    }
    Ok(())
}

fn show_acceptance_overlay(payload: &PayloadRef, overlay: Option<&'static str>) {
    if let Some(overlay) = overlay {
        let mut wrapper = payload.borrow_mut();
        let Payload::Unit(payload) = &mut *wrapper else {
            unreachable!("only unit payload acceptance emits an overlay");
        };
        payload.show_overlay(overlay);
    }
}

/// Current Java payload.content() read, retaining the actual ContentRef.
pub(crate) fn payload_content_ref(
    world: &World, units: &UnitWorld, payload: &PayloadRef, detached: Option<&Unit>,
) -> super::PayloadContent {
    let references = match &*payload.borrow() {
        Payload::Unit(value) => (Some(value.unit.clone()), None),
        Payload::Build(value) => (None, Some(value.build.clone())),
    };
    if let Some(unit) = references.0 {
        super::PayloadContent::Unit(units.resolve_ref(world, &unit, detached).type_ref().clone())
    } else {
        let building = world.resolve_building_ref_with_detached(
            units, references.1.as_ref().unwrap(), &[], detached.as_slice(), &[],
        );
        super::PayloadContent::Block(building.block.clone())
    }
}

fn payload_geometry(
    world: &World, units: &UnitWorld, payload: &PayloadRef, detached: Option<&Unit>,
) -> ((f32, f32), f32, Option<f32>) {
    let reference = match &*payload.borrow() {
        Payload::Unit(value) => Some(value.unit.clone()),
        Payload::Build(_) => None,
    };
    let hit_size = reference.map(|reference| units.resolve_ref(world, &reference, detached).hit_size);
    (
        (payload.x_with_detached(world, units, detached, None), payload.y_with_detached(world, units, detached, None)),
        payload.rotation_with_detached(world, units, detached, None), hit_size,
    )
}
