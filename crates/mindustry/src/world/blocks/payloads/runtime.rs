// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
use super::{
    BlockProducer, BlockProducerState, Constructor, Payload, PayloadBlock, PayloadBlockState,
    PayloadConveyor, PayloadConveyorState, PayloadRouter, PayloadRouterState, PayloadVoid,
};
use crate::{
    ContentId, EntityId,
    core::World,
    entities::comp::unit_comp::Unit,
    type_::UnitType,
    world::{Block, TILE_SIZE},
};
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Debug)]
pub enum PayloadDefinition {
    Block(PayloadBlock),
    Conveyor(PayloadConveyor),
    Router(PayloadRouter),
    Void(PayloadVoid),
    Constructor(Constructor),
    SingleBlockProducer(crate::world::blocks::production::SingleBlockProducer),
}
impl PayloadDefinition {
    pub fn block(&self) -> &Block {
        match self {
            Self::Block(value) => &value.block,
            Self::Conveyor(value) => &value.block,
            Self::Router(value) => &value.conveyor.block,
            Self::Void(value) => &value.payload.block,
            Self::Constructor(value) => &value.producer.payload.block,
            Self::SingleBlockProducer(value) => &value.producer.payload.block,
        }
    }
}
pub enum PayloadState {
    Block(PayloadBlockState),
    Conveyor(PayloadConveyorState),
    Router(PayloadRouterState),
    Void(PayloadBlockState),
    Producer(BlockProducerState),
}
impl PayloadState {
    pub(super) fn block_state_mut(&mut self) -> &mut PayloadBlockState {
        match self {
            Self::Block(state) | Self::Void(state) => state,
            Self::Producer(state) => &mut state.payload,
            _ => unreachable!("payload block state required"),
        }
    }
    pub fn put(&mut self, payload: Payload) {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload = Some(payload),
            Self::Conveyor(state) => state.item = Some(payload),
            Self::Router(state) => state.conveyor.item = Some(payload),
            Self::Producer(state) => state.payload.payload = Some(payload),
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
    pub fn payload(&self) -> Option<&Payload> {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload.as_ref(),
            Self::Conveyor(state) => state.item.as_ref(),
            Self::Router(state) => state.conveyor.item.as_ref(),
            Self::Producer(state) => state.payload.payload.as_ref(),
        }
    }
    pub fn payload_mut(&mut self) -> Option<&mut Payload> {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload.as_mut(),
            Self::Conveyor(state) => state.item.as_mut(),
            Self::Router(state) => state.conveyor.item.as_mut(),
            Self::Producer(state) => state.payload.payload.as_mut(),
        }
    }
    pub fn take(&mut self) -> Option<Payload> {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload.take(),
            Self::Conveyor(state) => state.item.take(),
            Self::Router(state) => state.conveyor.item.take(),
            Self::Producer(state) => state.payload.payload.take(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PayloadRuntimeError {
    RuntimeUnavailable(ContentId),
    InvalidPayloadKind(ContentId),
}
impl PayloadRuntimeError {
    pub fn block(&self) -> ContentId {
        match *self {
            Self::RuntimeUnavailable(id) | Self::InvalidPayloadKind(id) => id,
        }
    }
}
impl fmt::Display for PayloadRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RuntimeUnavailable(id) => {
                write!(f, "payload runtime for block {id} is not ported")
            }
            Self::InvalidPayloadKind(id) => write!(f, "block {id} cannot accept this payload kind"),
        }
    }
}
impl std::error::Error for PayloadRuntimeError {}
#[derive(Default)]
pub struct PayloadRuntime {
    pub definitions: BTreeMap<ContentId, PayloadDefinition>,
    pub states: BTreeMap<EntityId, PayloadState>,
    pub events: Vec<super::update::PayloadEvent>,
}
impl PayloadRuntime {
    pub fn state_revision(&self,block:ContentId)->Option<i8>{self.definitions.get(&block).map(|definition|if matches!(definition,PayloadDefinition::Router(_)){1}else{0})}
    pub fn refresh_block_base(&mut self, id: ContentId, block: &Block) {
        if let Some(definition) = self.definitions.get_mut(&id) {
            let target = match definition {
                PayloadDefinition::Block(value) => &mut value.block,
                PayloadDefinition::Conveyor(value) => &mut value.block,
                PayloadDefinition::Router(value) => &mut value.conveyor.block,
                PayloadDefinition::Void(value) => &mut value.payload.block,
                PayloadDefinition::Constructor(value) => &mut value.producer.payload.block,
                PayloadDefinition::SingleBlockProducer(value) => &mut value.producer.payload.block,
            };
            *target = block.clone();
        }
    }
    pub fn created(&mut self, id: EntityId, block: ContentId, rotation: i32) {
        let Some(definition) = self.definitions.get(&block) else {
            return;
        };
        let state = match definition {
            PayloadDefinition::Block(_) => PayloadState::Block(PayloadBlockState::default()),
            PayloadDefinition::Conveyor(_) => {
                PayloadState::Conveyor(PayloadConveyorState::default())
            }
            PayloadDefinition::Router(_) => PayloadState::Router(PayloadRouterState::new(rotation)),
            PayloadDefinition::Void(_) => PayloadState::Void(PayloadBlockState::default()),
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                PayloadState::Producer(BlockProducerState::default())
            }
        };
        self.states.insert(id, state);
    }
    pub fn take_payload_state(&mut self, id: EntityId) -> Option<PayloadState> {
        let mut state = self.states.remove(&id)?;
        if let PayloadState::Block(base) | PayloadState::Void(base) = &mut state {
            base.carried = true;
        }
        if let PayloadState::Producer(state) = &mut state {
            state.payload.carried = true;
        }
        Some(state)
    }
    pub fn restore_payload_state(&mut self, id: EntityId, state: PayloadState) {
        self.states.insert(id, state);
    }
    pub fn recipe(&self, id: EntityId, block: ContentId) -> Option<ContentId> {
        match &self.definitions[&block] {
            PayloadDefinition::SingleBlockProducer(def) => Some(def.result),
            PayloadDefinition::Constructor(_) => {
                let PayloadState::Producer(state) = &self.states[&id] else {
                    unreachable!()
                };
                state.recipe
            }
            _ => None,
        }
    }
    pub fn accept_item(world: &World, id: EntityId, item: ContentId) -> Option<bool> {
        let building = &world.buildings[&id];
        let definition = world.payloads.definitions.get(&building.block)?;
        match definition {
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                Some(BlockProducer::accept_item(
                    world
                        .payloads
                        .recipe(id, building.block)
                        .map(|id| world.block(id)),
                    building,
                    item,
                ))
            }
            _ => None,
        }
    }
    pub(super) fn unported_override(block: &Block) -> bool {
        matches!(
            block.subclass.as_deref(),
            Some(
                "PayloadBlock"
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
    pub fn configure_payload_constructor(
        &mut self,
        id: EntityId,
        recipe: Option<ContentId>,
        rules: &crate::game::Rules,
        visibility: Option<&crate::world::meta::VisibilityContext>,
        advanced_launch_pad_unlocked: bool,
        planet: Option<ContentId>,
        sun: ContentId,
    ) -> bool {
        let block = self.buildings[&id].block;
        let PayloadDefinition::Constructor(constructor) = &self.payloads.definitions[&block] else {
            return false;
        };
        let allowed = recipe.is_some_and(|id| {
            let block = self.block(id);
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

    pub fn building_payload(&self, id: EntityId) -> Result<Option<&Payload>, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        if let Some(state) = self.payloads.states.get(&id) {
            return Ok(state.payload());
        }
        if PayloadRuntime::unported_override(self.block(building.block)) {
            Err(PayloadRuntimeError::RuntimeUnavailable(building.block))
        } else {
            Ok(None)
        }
    }
    pub fn accept_payload(
        &self,
        id: EntityId,
        source: EntityId,
        payload: &Payload,
    ) -> Result<bool, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        let Some(definition) = self.payloads.definitions.get(&building.block) else {
            return if PayloadRuntime::unported_override(self.block(building.block)) {
                Err(PayloadRuntimeError::RuntimeUnavailable(building.block))
            } else {
                Ok(false)
            };
        };
        let state = &self.payloads.states[&id];
        Ok(match (definition, state) {
            (PayloadDefinition::Block(_), PayloadState::Block(state))
            | (PayloadDefinition::Void(_), PayloadState::Void(state)) => state.accept_payload(),
            (PayloadDefinition::Conveyor(block), PayloadState::Conveyor(state)) => {
                state.accept_payload(block, building, source, payload, &self.blocks)
            }
            (PayloadDefinition::Router(block), PayloadState::Router(state)) => state
                .conveyor
                .accept_payload(&block.conveyor, building, source, payload, &self.blocks),
            (
                PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_),
                PayloadState::Producer(_),
            ) => false,
            _ => unreachable!("payload state matches its registered block"),
        })
    }
    pub fn handle_payload(
        &mut self,
        id: EntityId,
        source: EntityId,
        payload: Payload,
    ) -> Result<(), PayloadRuntimeError> {
        let building = &self.buildings[&id];
        let block = building.block;
        let Some(definition) = self.payloads.definitions.get(&block) else {
            return Err(PayloadRuntimeError::RuntimeUnavailable(block));
        };
        let source_build = &self.buildings[&source];
        let source_position = (source_build.x, source_build.y);
        let relative = crate::world::Tile::relative_float(
            source_build.x,
            source_build.y,
            building.x,
            building.y,
        ) as i32;
        let state = self.payloads.states.get_mut(&id).unwrap();
        match (definition, state) {
            (PayloadDefinition::Block(block), PayloadState::Block(state)) => {
                state.handle_payload(building, block, source_position, payload)
            }
            (PayloadDefinition::Void(block), PayloadState::Void(state)) => {
                state.handle_payload(building, &block.payload, source_position, payload)
            }
            (PayloadDefinition::Conveyor(block), PayloadState::Conveyor(state)) => {
                state.handle_payload(block, building, source, source_position, payload, self.time)
            }
            (PayloadDefinition::Router(block), PayloadState::Router(state)) => {
                state.conveyor.handle_payload(
                    &block.conveyor,
                    building,
                    source,
                    source_position,
                    payload,
                    self.time,
                );
                if state.control_time < 0.0 {
                    state.rec_dir = relative;
                }
                state.check_match(block);
            }
            _ => unreachable!("payload state matches its registered block"),
        }
        Ok(())
    }
    pub fn handle_unit_payload(
        &mut self,
        id: EntityId,
        payload: Payload,
    ) -> Result<(), PayloadRuntimeError> {
        if !matches!(payload, Payload::Unit(_)) {
            return Err(PayloadRuntimeError::InvalidPayloadKind(
                self.buildings[&id].block,
            ));
        }
        let building = &self.buildings[&id];
        let block = building.block;
        let Some(definition) = self.payloads.definitions.get(&block) else {
            return Err(PayloadRuntimeError::RuntimeUnavailable(block));
        };
        match (definition, self.payloads.states.get_mut(&id).unwrap()) {
            (PayloadDefinition::Block(block), PayloadState::Block(state)) => {
                state.handle_unit_payload(building, block, payload)
            }
            (PayloadDefinition::Void(block), PayloadState::Void(state)) => {
                state.handle_unit_payload(building, &block.payload, payload)
            }
            (PayloadDefinition::Conveyor(_), PayloadState::Conveyor(state)) => {
                state.item = Some(payload)
            }
            (PayloadDefinition::Router(block), PayloadState::Router(state)) => {
                state.conveyor.item = Some(payload);
                state.rec_dir = building.rotation;
                state.check_match(block);
            }
            _ => unreachable!("payload state matches its registered block"),
        }
        Ok(())
    }
    pub fn can_enter_unit_payload(
        &self,
        id: EntityId,
        unit: &Unit,
        unit_type: &UnitType,
    ) -> Result<bool, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        let Some(definition) = self.payloads.definitions.get(&building.block) else {
            return if PayloadRuntime::unported_override(self.block(building.block)) {
                Err(PayloadRuntimeError::RuntimeUnavailable(building.block))
            } else {
                Ok(false)
            };
        };
        if unit.spawned_by_core
            || !unit_type.allowed_in_payloads
            || self.payloads.states[&id].payload().is_some()
        {
            return Ok(false);
        }
        match definition {
            PayloadDefinition::Block(_) => Ok(false),
            PayloadDefinition::Void(block) => Ok(
                if unit.is_grounded() && !unit_type.allow_leg_step && block.payload.block.solid {
                    unit.within(
                        building.x,
                        building.y,
                        block.payload.block.size as f32 * TILE_SIZE * 0.7 + unit.hit_size / 2.0,
                    )
                } else {
                    self.tile(unit.tile_x(), unit.tile_y())
                        .is_some_and(|tile| tile.build == Some(id))
                },
            ),
            PayloadDefinition::Conveyor(block) => Ok(unit.hit_size / TILE_SIZE
                <= block.payload_limit
                && self
                    .tile(unit.tile_x(), unit.tile_y())
                    .is_some_and(|tile| tile.build == Some(id))),
            PayloadDefinition::Router(block) => Ok(unit.hit_size / TILE_SIZE
                <= block.conveyor.payload_limit
                && self
                    .tile(unit.tile_x(), unit.tile_y())
                    .is_some_and(|tile| tile.build == Some(id))),
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                Ok(false)
            }
        }
    }
    pub fn take_payload(&mut self, id: EntityId) -> Result<Option<Payload>, PayloadRuntimeError> {
        let building = &self.buildings[&id];
        if let Some(state) = self.payloads.states.get_mut(&id) {
            return Ok(state.take());
        }
        if PayloadRuntime::unported_override(self.block(building.block)) {
            Err(PayloadRuntimeError::RuntimeUnavailable(building.block))
        } else {
            Ok(None)
        }
    }
}
