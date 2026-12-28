// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
// Source: core/src/mindustry/world/blocks/units/UnitBlock.java
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
use super::reconstructor::{Reconstructor, ReconstructorBuild};
use super::unit_block::{UnitBlock, UnitBuild};
use super::unit_factory::{UnitFactory, UnitFactoryBuild};
use super::{
    unit_assembler::{UnitAssembler, UnitAssemblerBuild, payload_key},
    unit_assembler_module::{UnitAssemblerModule, UnitAssemblerModuleBuild},
};
use crate::{
    ContentId, EntityId, TeamId,
    ai::types::ControllerState,
    arc::math::Mathf,
    core::World,
    ctype::ContentRef,
    entities::unit_world::UnitWorld,
    game::{GameState, Rules},
    world::{
        Block, Building, BuildingCreateContext, ItemContext,
        blocks::payloads::{
            Payload, PayloadBlock, PayloadBlockState, PayloadContent, PayloadDefinition,
            PayloadRuntimeError, PayloadState, UnitPayload,
        },
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub enum UnitDefinition {
    Block(UnitBlock),
    Factory(UnitFactory),
    Reconstructor(Reconstructor),
    Assembler(UnitAssembler),
    AssemblerModule(UnitAssemblerModule),
}
pub enum UnitState {
    Block(UnitBuild),
    Factory(UnitFactoryBuild),
    Reconstructor(ReconstructorBuild),
    Assembler(UnitAssemblerBuild),
    AssemblerModule(UnitAssemblerModuleBuild),
}
#[derive(Clone, Debug)]
pub struct UnitProductionEvent {
    pub unit: crate::entities::unit_ref::UnitRef,
    pub building: crate::world::BuildingRef,
    pub sound: String,
    pub x: f32,
    pub y: f32,
    pub pitch: f32,
    pub volume: f32,
    pub reconstruction: bool,
    pub assembly: bool,
    pub rotation: f32,
    pub unit_type: ContentId,
}

/// UnitType.create(team) plus the concrete source controller, without adding to Groups.unit.
pub(crate) fn create_unit_payload_base(
    world: &mut World,
    units: &UnitWorld,
    rules: &Rules,
    block: ContentId,
    unit_type: ContentId,
    team: TeamId,
) -> Result<UnitPayload, PayloadRuntimeError> {
    let newborn = units
        .create_detached(unit_type, team, rules, world)
        .map_err(|error| PayloadRuntimeError::Event {
            block,
            error: error.to_string(),
        })?;
    let mut payload = UnitPayload::new(newborn.unit);
    payload.controller_state = Some(Box::new(newborn.controller));
    Ok(payload)
}
pub(crate) fn create_unit_payload(
    world: &mut World,
    units: &UnitWorld,
    rules: &Rules,
    block: ContentId,
    unit_type: ContentId,
    team: TeamId,
    command_source: &crate::world::BuildingRef,
    detached: Option<&crate::entities::Unit>,
) -> Result<UnitPayload, PayloadRuntimeError> {
    let mut payload = create_unit_payload_base(world, units, rules, block, unit_type, team)?;
    let definition = units.unit_type(unit_type);
    if let ControllerState::Command(ai) = payload.controller_state.as_deref_mut().unwrap() {
        // UnitType.create runs before the source reads commandPos; keep the
        // actual receiver available and observe any creation callback changes.
        let PayloadState::Units(state) =
            super::super::payloads::update::payload_state(world, units, command_source, detached)
        else {
            unreachable!("unit production receiver retains its original unit state")
        };
        let command_position = state.command_position();
        if let Some(position) = command_position {
            let position = *position.borrow();
            ai.command_position_forwarded_world(
                position,
                &payload.unit,
                world,
                &world.unit_commands,
            );
        }
        let PayloadState::Units(state) =
            super::super::payloads::update::payload_state(world, units, command_source, detached)
        else {
            unreachable!("unit production receiver retains its original unit state")
        };
        let command = match state {
            UnitState::Factory(state) => state.command,
            UnitState::Reconstructor(state) => state.command,
            _ => unreachable!("factory/reconstructor production command dispatch"),
        };
        if let Some(command) = command.or(definition.default_command) {
            ai.command(command, &mut payload.unit, definition);
        }
    }
    Ok(payload)
}

impl UnitDefinition {
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        if let Self::Assembler(config) = self {
            for plan in &config.plans {
                for stack in plan.requirements.borrow().iter() {
                    let stack = stack.borrow();
                    if let PayloadContent::Block(reference) = &stack.item {
                        visitor(reference);
                    }
                }
            }
        }
    }
    pub fn payload_block(&self) -> &PayloadBlock {
        match self {
            Self::Block(config) => &config.payload,
            Self::Factory(factory) => &factory.unit.payload,
            Self::Reconstructor(config) => &config.unit.payload,
            Self::Assembler(config) => &config.payload,
            Self::AssemblerModule(config) => &config.payload,
        }
    }
    pub fn after_patch(&mut self, base: &mut Block, item_count: usize) {
        match self {
            Self::Factory(config) => config.init_capacities(base, item_count),
            Self::Reconstructor(config) => config.init_capacities(base, item_count),
            Self::Assembler(config) => config.init_capacities(base, item_count),
            Self::Block(_) | Self::AssemblerModule(_) => {}
        }
    }
    pub fn check_content_array_capacity(&mut self, items: usize) {
        match self {
            Self::Factory(config) => config.check_content_array_capacity(items),
            Self::Reconstructor(config) => config.check_content_array_capacity(items),
            Self::Assembler(config) => config.check_content_array_capacity(items),
            Self::Block(_) | Self::AssemblerModule(_) => {}
        }
    }
    pub fn can_place_on(
        &self,
        world: &World,
        base: &Block,
        team: TeamId,
        x: i32,
        y: i32,
        rotation: i32,
    ) -> Option<bool> {
        match self {
            Self::Assembler(config) => Some(config.can_place_on(
                base,
                world,
                team,
                x as f32 * crate::world::TILE_SIZE + base.offset,
                y as f32 * crate::world::TILE_SIZE + base.offset,
                rotation,
                world.build(x, y).map(|building| building.id),
            )),
            Self::AssemblerModule(config) => {
                Some(config.can_place_on(base, world, team, x, y, rotation))
            }
            Self::Block(_) | Self::Factory(_) | Self::Reconstructor(_) => None,
        }
    }
    pub fn create_state(&self) -> UnitState {
        match self {
            Self::Block(_) => UnitState::Block(UnitBuild::default()),
            Self::Factory(_) => UnitState::Factory(UnitFactoryBuild::default()),
            Self::Reconstructor(_) => UnitState::Reconstructor(ReconstructorBuild::default()),
            Self::Assembler(_) => UnitState::Assembler(UnitAssemblerBuild::default()),
            Self::AssemblerModule(_) => {
                UnitState::AssemblerModule(UnitAssemblerModuleBuild::default())
            }
        }
    }
    pub fn revision(&self) -> u8 {
        match self {
            Self::Factory(_) => UnitFactoryBuild::VERSION,
            Self::Reconstructor(_) => ReconstructorBuild::VERSION,
            Self::Assembler(_) => UnitAssemblerBuild::VERSION,
            Self::Block(_) | Self::AssemblerModule(_) => 0,
        }
    }
    pub fn consumption_inputs(
        &self,
        state: &UnitState,
        rules: &Rules,
        team: TeamId,
    ) -> crate::world::consumers::ConsumptionInputs {
        match (self, state) {
            (Self::Factory(factory), UnitState::Factory(state)) => {
                factory.consumption_inputs(state, rules, team)
            }
            (Self::Reconstructor(config), UnitState::Reconstructor(_)) => {
                config.consumption_inputs(rules, team)
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => {
                config.consumption_inputs(state, rules, team)
            }
            (Self::Block(_), UnitState::Block(_))
            | (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => {
                crate::world::consumers::ConsumptionInputs::default()
            }
            _ => unreachable!("unit block definition matches its state"),
        }
    }
    pub fn accept_item(
        &self,
        base: &Block,
        state: &UnitState,
        building: &Building,
        item: ContentId,
        context: ItemContext<'_>,
    ) -> bool {
        let rules = context.rules;
        match (self, state) {
            (Self::Factory(factory), UnitState::Factory(state)) => {
                state.accept_item(factory, building, item, rules)
            }
            (Self::Reconstructor(config), UnitState::Reconstructor(_)) => {
                config.accept_item(base, building, item, rules)
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => {
                state.accept_item(config, building, item, rules)
            }
            (Self::Block(_), UnitState::Block(_))
            | (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => {
                building.accept_item(base, item)
            }
            _ => unreachable!("unit block definition matches its state"),
        }
    }
    pub fn maximum_accepted(
        &self,
        base: &Block,
        item: ContentId,
        team: TeamId,
        context: ItemContext<'_>,
    ) -> i32 {
        let rules = context.rules;
        match self {
            Self::Factory(factory) => factory.maximum_accepted(item, team, rules),
            Self::Reconstructor(config) => config.maximum_accepted(item, team, rules),
            Self::Assembler(config) => config.maximum_accepted(item, team, rules),
            Self::Block(_) | Self::AssemblerModule(_) => base.item_capacity,
        }
    }
    pub fn created(&self, state: &mut UnitState, context: BuildingCreateContext<'_>) {
        match (self, state) {
            (Self::Factory(factory), UnitState::Factory(state)) => state.created(factory, context),
            (Self::Block(_), UnitState::Block(_))
            | (Self::Reconstructor(_), UnitState::Reconstructor(_))
            | (Self::Assembler(_), UnitState::Assembler(_))
            | (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => {}
            _ => unreachable!("unit block definition matches its state"),
        }
    }
    pub fn should_consume(
        &self,
        state: &UnitState,
        _world: &World,
        building: &Building,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        match (self, state) {
            (Self::Factory(_), UnitState::Factory(state)) => {
                state.should_consume(building, &game.rules, game.tick)
            }
            (Self::Reconstructor(_), UnitState::Reconstructor(state)) => {
                state.should_consume(building, &game.rules, game.tick)
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => {
                state.should_consume(config, building, units, game)
            }
            (Self::Block(_), UnitState::Block(_))
            | (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => {
                building.should_consume()
            }
            _ => unreachable!("unit definition matches state"),
        }
    }
    pub fn payload_efficiency(
        &self,
        state: &UnitState,
        building: &Building,
        rules: &Rules,
    ) -> Option<f32> {
        match (self, state) {
            (Self::Assembler(config), UnitState::Assembler(state)) => {
                Some(state.payload_efficiency(config, building.team, rules))
            }
            _ => None,
        }
    }
    pub fn is_unit_block(&self) -> bool {
        matches!(
            self,
            Self::Block(_) | Self::Factory(_) | Self::Reconstructor(_)
        )
    }
    pub fn removed(world: &mut World, units: &mut UnitWorld, id: EntityId) {
        Self::removed_access(
            world,
            &mut crate::entities::unit_combat_access::UnitCombatAccess::new(units),
            id,
            None,
        );
    }
    pub fn removed_access(
        world: &mut World,
        units: &mut crate::entities::unit_combat_access::UnitCombatAccess<'_>,
        id: EntityId,
        detached: Option<&mut crate::entities::Unit>,
    ) {
        let reference = world.buildings[&id].object_ref();
        Self::removed_ref_access(world, units, &reference, detached);
    }
    pub fn removed_ref_access(
        world: &mut World,
        units: &mut crate::entities::unit_combat_access::UnitCombatAccess<'_>,
        reference: &crate::world::BuildingRef,
        detached: Option<&mut crate::entities::Unit>,
    ) {
        if let Some(PayloadState::Units(UnitState::AssemblerModule(state))) =
            world.payloads.states.get(&reference.id())
        {
            if let Some(link) = state.link.clone() {
                super::unit_assembler_module::remove_module_access(
                    world, units, &link, reference, detached,
                );
            }
        }
    }
    pub fn accept_payload(
        &self,
        state: &UnitState,
        world: &World,
        building: &Building,
        source: &Building,
        payload: &mut Payload,
        units: &UnitWorld,
        game: &GameState,
        mut cannot_upgrade: impl FnMut(),
    ) -> bool {
        let mut overlay = None;
        let mut warning = false;
        let accepted = self.check_payload_accept(
            state,
            world,
            building,
            source,
            payload,
            units,
            game,
            |region| overlay = Some(region),
            || warning = true,
            None,
        );
        if let Some(region) = overlay {
            let Payload::Unit(payload) = payload else {
                unreachable!("only unit payload admission has an overlay");
            };
            payload.show_overlay(region);
        }
        if warning {
            cannot_upgrade();
        }
        accepted
    }
    pub fn check_payload_accept(
        &self,
        state: &UnitState,
        world: &World,
        building: &Building,
        source: &Building,
        payload: &Payload,
        units: &UnitWorld,
        game: &GameState,
        show_overlay: impl FnMut(&'static str),
        cannot_upgrade: impl FnMut(),
        detached: Option<&crate::entities::Unit>,
    ) -> bool {
        match (self, state) {
            (Self::Block(_), UnitState::Block(state)) => state.payload.accept_payload(),
            (Self::Factory(_), UnitState::Factory(_)) => false,
            (Self::Reconstructor(config), UnitState::Reconstructor(state)) => match payload {
                Payload::Unit(payload) => state.check_payload_accept(
                    config,
                    building,
                    source,
                    payload,
                    units,
                    game,
                    show_overlay,
                    cannot_upgrade,
                ),
                Payload::Build(_) => false,
            },
            (Self::Assembler(config), UnitState::Assembler(state)) => state.accept_content(
                config,
                building,
                &payload_key(payload),
                world
                    .payloads
                    .definitions
                    .get(&source.block.object_id())
                    .is_some_and(|definition| {
                        matches!(
                            &*definition.borrow(),
                            PayloadDefinition::Units(Self::AssemblerModule(_))
                        )
                    }),
                &game.rules,
            ),
            (Self::AssemblerModule(_), UnitState::AssemblerModule(state)) => {
                if state.payload.payload.is_some() {
                    return false;
                }
                let Some(link) = &state.link else {
                    return false;
                };
                let (target, state) = super::unit_assembler_module::assembler_state_with_detached(
                    world, units, link, detached,
                );
                let definition = world.payloads.definitions[&target.block.object_id()].borrow();
                let PayloadDefinition::Units(Self::Assembler(config)) = &*definition else {
                    unreachable!("module link points to assembler");
                };
                state.accept_content(config, target, &payload_key(payload), true, &game.rules)
            }
            _ => unreachable!("unit block definition matches its state"),
        }
    }
    pub fn accept_borrowed_unit_payload(
        &self,
        state: &UnitState,
        world: &World,
        building: &Building,
        source: &Building,
        unit: &crate::entities::Unit,
        units: &UnitWorld,
        game: &GameState,
        mut cannot_upgrade: impl FnMut(),
        detached: Option<&crate::entities::Unit>,
    ) -> bool {
        match (self, state) {
            (Self::Block(_), UnitState::Block(state)) => state.payload.accept_payload(),
            (Self::Factory(_), UnitState::Factory(_)) => false,
            (Self::Reconstructor(config), UnitState::Reconstructor(state)) => {
                if !state.accepts_source(building, source) {
                    return false;
                }
                let Some(upgrade) = config.upgrade(unit.type_id) else {
                    return false;
                };
                if Reconstructor::needs_upgrade_warning(upgrade, building.team, units, game) {
                    cannot_upgrade();
                    return false;
                }
                Reconstructor::can_accept_target(upgrade, building.team, units, game)
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => state.accept_content(
                config,
                building,
                &PayloadContent::Unit(unit.type_id),
                world
                    .payloads
                    .definitions
                    .get(&source.block.object_id())
                    .is_some_and(|definition| {
                        matches!(
                            &*definition.borrow(),
                            PayloadDefinition::Units(Self::AssemblerModule(_))
                        )
                    }),
                &game.rules,
            ),
            (Self::AssemblerModule(_), UnitState::AssemblerModule(state)) => {
                if state.payload.payload.is_some() {
                    return false;
                }
                let Some(link) = &state.link else {
                    return false;
                };
                let (building, state) = super::unit_assembler_module::assembler_state_with_detached(
                    world, units, link, detached,
                );
                let definition = world.payloads.definitions[&building.block.object_id()].borrow();
                let PayloadDefinition::Units(Self::Assembler(config)) = &*definition else {
                    unreachable!("module links to assembler");
                };
                state.accept_content(
                    config,
                    building,
                    &PayloadContent::Unit(unit.type_id),
                    true,
                    &game.rules,
                )
            }
            _ => unreachable!("unit block owns its state"),
        }
    }
    pub fn accept_unit_payload(
        &self,
        state: &UnitState,
        world: &World,
        building: &Building,
        unit: &crate::entities::comp::unit_comp::Unit,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        match (self, state) {
            (Self::Block(_), UnitState::Block(_)) | (Self::Factory(_), UnitState::Factory(_)) => {
                false
            }
            (Self::Reconstructor(config), UnitState::Reconstructor(_)) => {
                config.accept_unit_payload(unit.type_id, building.team, units, game)
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => state
                .plan(config)
                .requirements
                .borrow()
                .iter()
                .any(|stack| {
                    let stack = stack.borrow();
                    stack.item == PayloadContent::Unit(unit.type_id)
                        && state.blocks.get(&stack.item)
                            < Mathf::round(stack.amount as f32 * game.rules.unit_cost(building.team))
                }),
            (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => false,
            _ => unreachable!("unit block definition matches its state"),
        }
    }
    pub fn outputs_items(&self, base: &Block) -> bool {
        match self {
            Self::Factory(factory) => factory.outputs_items(),
            Self::Block(_)
            | Self::Reconstructor(_)
            | Self::Assembler(_)
            | Self::AssemblerModule(_) => base.has_items,
        }
    }

    /// Only updateTile: parent payload update and Building.updateConsumption
    /// are performed by the canonical PayloadRuntime before this entry.
    pub fn update_tile(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        id: EntityId,
        delta: f32,
    ) -> Result<Option<UnitProductionEvent>, PayloadRuntimeError> {
        let receiver = world.buildings[&id].object_ref();
        Self::update_tile_ref(world, units, combat, frame, &receiver, delta, None)
    }
}

impl UnitState {
    pub fn base(&self) -> &PayloadBlockState {
        match self {
            Self::Block(state) => &state.payload,
            Self::Factory(state) => &state.unit.payload,
            Self::Reconstructor(state) => &state.unit.payload,
            Self::Assembler(state) => &state.payload,
            Self::AssemblerModule(state) => &state.payload,
        }
    }
    pub fn base_mut(&mut self) -> &mut PayloadBlockState {
        match self {
            Self::Block(state) => &mut state.payload,
            Self::Factory(state) => &mut state.unit.payload,
            Self::Reconstructor(state) => &mut state.unit.payload,
            Self::Assembler(state) => &mut state.payload,
            Self::AssemblerModule(state) => &mut state.payload,
        }
    }
    pub fn spawned(&mut self) {
        match self {
            Self::Block(state) => state.spawned(),
            Self::Factory(state) => state.unit.spawned(),
            Self::Reconstructor(state) => state.unit.spawned(),
            Self::Assembler(_) | Self::AssemblerModule(_) => {
                unreachable!("unitBlockSpawn only targets UnitBlock subclasses")
            }
        }
    }
    pub fn write_extra(&self, output: &mut dyn Write) -> io::Result<()> {
        match self {
            Self::Factory(state) => state.write_extra(output),
            Self::Reconstructor(state) => state.write_extra(output),
            Self::Assembler(state) => state.write_extra(output),
            Self::Block(_) | Self::AssemblerModule(_) => Ok(()),
        }
    }
    pub fn read_extra(
        &mut self,
        input: &mut dyn Read,
        revision: u8,
        map_content: &mut dyn FnMut(crate::ctype::ContentType, ContentId) -> Option<PayloadContent>,
    ) -> io::Result<()> {
        match self {
            Self::Factory(state) => state.read_extra(input, revision, &mut |id| {
                map_content(crate::ctype::ContentType::UnitCommand, id).map(|content| match content
                {
                    PayloadContent::Other(key) => key.id,
                    _ => unreachable!("UnitCommand is non-Block content"),
                })
            }),
            Self::Reconstructor(state) => state.read_extra(input, revision, &mut |id| {
                map_content(crate::ctype::ContentType::UnitCommand, id).map(|content| match content
                {
                    PayloadContent::Other(key) => key.id,
                    _ => unreachable!("UnitCommand is non-Block content"),
                })
            }),
            Self::Assembler(state) => state.read_extra(input, revision, map_content),
            Self::Block(_) | Self::AssemblerModule(_) => Ok(()),
        }
    }
}
