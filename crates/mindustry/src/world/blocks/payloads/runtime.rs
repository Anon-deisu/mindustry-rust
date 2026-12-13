// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
use super::{
    payload_loader::{PayloadLoader, PayloadLoaderState},
    payload_unloader::{PayloadUnloader, PayloadUnloaderState},
    BlockProducer, BlockProducerState, Constructor, Payload, PayloadBlock, PayloadBlockState,
    PayloadConveyor, PayloadConveyorState, PayloadRouter, PayloadRouterState, PayloadVoid,
};
use crate::{
    core::World,
    entities::comp::unit_comp::Unit,
    type_::UnitType,
    world::{Block, Building, TILE_SIZE},
    ContentId, EntityId, TilePosition,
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
    Loader(PayloadLoader),
    Unloader(PayloadUnloader),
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
            Self::Loader(value) => &value.payload.block,
            Self::Unloader(value) => &value.loader.payload.block,
        }
    }
}
pub enum PayloadState {
    Block(PayloadBlockState),
    Conveyor(PayloadConveyorState),
    Router(PayloadRouterState),
    Void(PayloadBlockState),
    Producer(BlockProducerState),
    Loader(PayloadLoaderState),
    Unloader(PayloadUnloaderState),
}
impl PayloadState {
    pub(super) fn block_state_mut(&mut self) -> &mut PayloadBlockState {
        match self {
            Self::Block(state) | Self::Void(state) => state,
            Self::Producer(state) => &mut state.payload,
            Self::Loader(state) => &mut state.base,
            Self::Unloader(state) => &mut state.loader.base,
            _ => unreachable!("payload block state required"),
        }
    }
    pub fn put(&mut self, payload: Payload) {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload = Some(payload),
            Self::Conveyor(state) => state.item = Some(payload),
            Self::Router(state) => state.conveyor.item = Some(payload),
            Self::Producer(state) => state.payload.payload = Some(payload),
            Self::Loader(state) => state.base.payload = Some(payload),
            Self::Unloader(state) => state.loader.base.payload = Some(payload),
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
            Self::Loader(state) => state.base.payload.as_ref(),
            Self::Unloader(state) => state.loader.base.payload.as_ref(),
        }
    }
    pub fn payload_mut(&mut self) -> Option<&mut Payload> {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload.as_mut(),
            Self::Conveyor(state) => state.item.as_mut(),
            Self::Router(state) => state.conveyor.item.as_mut(),
            Self::Producer(state) => state.payload.payload.as_mut(),
            Self::Loader(state) => state.base.payload.as_mut(),
            Self::Unloader(state) => state.loader.base.payload.as_mut(),
        }
    }
    pub fn take(&mut self) -> Option<Payload> {
        match self {
            Self::Block(state) | Self::Void(state) => state.payload.take(),
            Self::Conveyor(state) => state.item.take(),
            Self::Router(state) => state.conveyor.item.take(),
            Self::Producer(state) => state.payload.payload.take(),
            Self::Loader(state) => state.base.payload.take(),
            Self::Unloader(state) => state.loader.base.payload.take(),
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
    pub fn state_revision(&self, block: ContentId) -> Option<i8> {
        self.definitions.get(&block).map(|definition| {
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
    pub fn refresh_block_base(&mut self, id: ContentId, block: &Block) {
        if let Some(definition) = self.definitions.get_mut(&id) {
            let target = match definition {
                PayloadDefinition::Block(value) => &mut value.block,
                PayloadDefinition::Conveyor(value) => &mut value.block,
                PayloadDefinition::Router(value) => &mut value.conveyor.block,
                PayloadDefinition::Void(value) => &mut value.payload.block,
                PayloadDefinition::Constructor(value) => &mut value.producer.payload.block,
                PayloadDefinition::SingleBlockProducer(value) => &mut value.producer.payload.block,
                PayloadDefinition::Loader(value) => &mut value.payload.block,
                PayloadDefinition::Unloader(value) => &mut value.loader.payload.block,
            };
            *target = block.clone();
        }
    }
    pub fn created(&mut self, id: EntityId, block: ContentId, rotation: i32) {
        let Some(state) = self.create_payload_state(block, rotation) else {
            return;
        };
        self.states.insert(id, state);
    }
    pub fn create_payload_state(&self, block: ContentId, rotation: i32) -> Option<PayloadState> {
        let definition = self.definitions.get(&block)?;
        Some(match definition {
            PayloadDefinition::Block(_) => PayloadState::Block(PayloadBlockState::default()),
            PayloadDefinition::Conveyor(_) => {
                PayloadState::Conveyor(PayloadConveyorState::default())
            }
            PayloadDefinition::Router(_) => PayloadState::Router(PayloadRouterState::new(rotation)),
            PayloadDefinition::Void(_) => PayloadState::Void(PayloadBlockState::default()),
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                PayloadState::Producer(BlockProducerState::default())
            }
            PayloadDefinition::Loader(_) => PayloadState::Loader(PayloadLoaderState::default()),
            PayloadDefinition::Unloader(_) => {
                PayloadState::Unloader(PayloadUnloaderState::default())
            }
        })
    }
    pub fn payload_should_consume(&self, building: &Building, state: &PayloadState) -> bool {
        match state {
            PayloadState::Producer(state) => {
                let recipe = match &self.definitions[&building.block] {
                    PayloadDefinition::SingleBlockProducer(block) => Some(block.result),
                    PayloadDefinition::Constructor(_) => state.recipe,
                    _ => unreachable!(),
                };
                building.enabled && recipe.is_some() && state.payload.payload.is_none()
            }
            PayloadState::Loader(state) => state.should_consume(),
            PayloadState::Unloader(state) => state.loader.should_consume(),
            PayloadState::Block(_)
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
        if let PayloadState::Producer(state) = &mut state {
            state.payload.carried = true;
        }
        if let PayloadState::Loader(state) = &mut state {
            state.base.carried = true;
        }
        if let PayloadState::Unloader(state) = &mut state {
            state.loader.base.carried = true;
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
    pub fn accept_item(
        world: &World,
        id: EntityId,
        source: TilePosition,
        item: ContentId,
    ) -> Option<bool> {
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
            PayloadDefinition::Loader(block) => {
                Some(block.accept_item(building, is_unloader(world, source)))
            }
            PayloadDefinition::Unloader(block) => Some(block.accept_item()),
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
        item: ContentId,
    ) -> bool {
        match &self.definitions[&building.block] {
            PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_) => {
                let PayloadState::Producer(state) = state else {
                    unreachable!()
                };
                let recipe = match &self.definitions[&building.block] {
                    PayloadDefinition::SingleBlockProducer(block) => Some(block.result),
                    PayloadDefinition::Constructor(_) => state.recipe,
                    _ => unreachable!(),
                };
                BlockProducer::accept_item(recipe.map(|id| world.block(id)), building, item)
            }
            PayloadDefinition::Loader(block) => block.accept_item(building, false),
            PayloadDefinition::Unloader(block) => block.accept_item(),
            PayloadDefinition::Block(_)
            | PayloadDefinition::Conveyor(_)
            | PayloadDefinition::Router(_)
            | PayloadDefinition::Void(_) => building.accept_item(world.block(building.block), item),
        }
    }
    pub fn payload_accept_liquid(
        &self,
        world: &World,
        building: &Building,
        _state: &PayloadState,
        liquid: ContentId,
    ) -> bool {
        match &self.definitions[&building.block] {
            PayloadDefinition::Loader(block) => block.accept_liquid(building, liquid, false),
            PayloadDefinition::Unloader(block) => block.accept_liquid(),
            PayloadDefinition::Block(_)
            | PayloadDefinition::Conveyor(_)
            | PayloadDefinition::Router(_)
            | PayloadDefinition::Void(_)
            | PayloadDefinition::Constructor(_)
            | PayloadDefinition::SingleBlockProducer(_) => {
                building.accept_liquid(world.block(building.block), liquid)
            }
        }
    }
    pub fn accept_liquid(
        world: &World,
        id: EntityId,
        source: TilePosition,
        liquid: ContentId,
    ) -> Option<bool> {
        let building = &world.buildings[&id];
        match world.payloads.definitions.get(&building.block)? {
            PayloadDefinition::Loader(block) => {
                Some(block.accept_liquid(building, liquid, is_unloader(world, source)))
            }
            PayloadDefinition::Unloader(block) => Some(block.accept_liquid()),
            _ => None,
        }
    }
    pub fn requested_power(world: &World, position: TilePosition) -> Option<f32> {
        let building = world.build_at(position).unwrap();
        world.payloads.definitions.get(&building.block)?;
        world.payloads.payload_requested_power(
            building,
            &world.payloads.states[&building.id],
            &world.blocks,
        )
    }
    pub fn payload_requested_power(
        &self,
        building: &Building,
        state: &PayloadState,
        blocks: &[Block],
    ) -> Option<f32> {
        match self.definitions.get(&building.block)? {
            PayloadDefinition::Loader(block) if block.load_power_dynamic => {
                let PayloadState::Loader(state) = state else {
                    unreachable!()
                };
                Some(block.power_usage(state, blocks))
            }
            _ => None,
        }
    }
    pub fn power_production(world: &World, position: TilePosition) -> Option<f32> {
        let building = world.build_at(position).unwrap();
        world.payloads.definitions.get(&building.block)?;
        world
            .payloads
            .payload_power_production(building, &world.payloads.states[&building.id])
    }
    pub fn payload_power_production(
        &self,
        building: &Building,
        state: &PayloadState,
    ) -> Option<f32> {
        match self.definitions.get(&building.block)? {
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
    pub fn configure_payload_router(
        &mut self,
        id: EntityId,
        sorted: Option<(crate::ctype::ContentType, ContentId)>,
    ) -> bool {
        let block = self.buildings[&id].block;
        if !matches!(
            self.payloads.definitions.get(&block),
            Some(PayloadDefinition::Router(_))
        ) {
            return false;
        }
        if sorted.is_some_and(|(kind, _)| {
            !matches!(
                kind,
                crate::ctype::ContentType::Block | crate::ctype::ContentType::Unit
            )
        }) {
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
            (PayloadDefinition::Loader(block), PayloadState::Loader(state)) => {
                block.accept_payload(state, payload, &self.blocks)
            }
            (PayloadDefinition::Unloader(block), PayloadState::Unloader(state)) => block
                .loader
                .accept_payload(&state.loader, payload, &self.blocks),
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
            (PayloadDefinition::Loader(block), PayloadState::Loader(state)) => {
                state.handle_payload(building, block, source_position, payload)
            }
            (PayloadDefinition::Unloader(block), PayloadState::Unloader(state)) => state
                .loader
                .handle_payload(building, &block.loader, source_position, payload),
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
            PayloadDefinition::Constructor(_)
            | PayloadDefinition::SingleBlockProducer(_)
            | PayloadDefinition::Loader(_)
            | PayloadDefinition::Unloader(_) => Ok(false),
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
fn is_unloader(world: &World, source: TilePosition) -> bool {
    let source = world.build_at(source).unwrap();
    matches!(
        world.payloads.definitions.get(&source.block),
        Some(PayloadDefinition::Unloader(_))
    )
}
