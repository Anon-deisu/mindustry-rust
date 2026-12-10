// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
// Source: core/src/mindustry/world/blocks/units/UnitBlock.java
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
use super::reconstructor::{Reconstructor, ReconstructorBuild};
use super::unit_factory::{UnitFactory, UnitFactoryBuild};
use super::{
    unit_assembler::{UnitAssembler, UnitAssemblerBuild, payload_key},
    unit_assembler_module::{UnitAssemblerModule, UnitAssemblerModuleBuild},
};
use crate::{
    ContentId, EntityId, TeamId,
    ai::types::ControllerState,
    arc::math::{Mathf, Vec2},
    core::World,
    ctype::ContentRef,
    entities::unit_world::UnitWorld,
    game::{GameState, Rules},
    world::{
        Block, Building, BuildingCreateContext, ItemContext,
        blocks::payloads::{
            Payload, PayloadRef, PayloadBlock, PayloadBlockState, PayloadContent, PayloadDefinition,
            PayloadRuntimeError, PayloadState,
        },
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub enum UnitDefinition {
    Factory(UnitFactory),
    Reconstructor(Reconstructor),
    Assembler(UnitAssembler),
    AssemblerModule(UnitAssemblerModule),
}
pub enum UnitState {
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
    pub unit_type: ContentRef,
}

/// UnitType.create(team) plus the concrete source controller, without adding to Groups.unit.
pub(crate) fn create_unit_payload_base(
    world: &mut World,
    units: &mut UnitWorld,
    rules: &Rules,
    block: ContentId,
    unit_type: &ContentRef,
    team: TeamId,
) -> Result<crate::entities::UnitRef, PayloadRuntimeError> {
    let newborn = units.create_detached_ref(unit_type, team, rules, world)
        .map_err(|error| PayloadRuntimeError::Event { block, error: error.to_string() })?;
    let reference = newborn.unit.unit_ref();
    units.retain_removed_with_controller(newborn.unit, Some(Box::new(newborn.controller)));
    Ok(reference)
}
pub(crate) fn create_unit_payload(
    world: &mut World,
    units: &mut UnitWorld,
    rules: &Rules,
    block: ContentId,
    unit_type: &ContentRef,
    team: TeamId,
    command_source: &crate::world::BuildingRef,
    detached: Option<&crate::entities::Unit>,
) -> Result<crate::entities::UnitRef, PayloadRuntimeError> {
    let reference = create_unit_payload_base(world, units, rules, block, unit_type, team)?;
    configure_created_unit(world, units, &reference, command_source, detached);
    Ok(reference)
}
pub(crate) fn configure_created_unit(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &crate::entities::UnitRef,
    command_source: &crate::world::BuildingRef,
    detached: Option<&crate::entities::Unit>,
) {
    let mut controller = units.take_controller_ref(world, &reference).unwrap();
    if let ControllerState::Command(ai) = controller.as_mut() {
        let PayloadState::Units(state) =
            super::super::payloads::update::payload_state(world, units, command_source, detached)
        else { unreachable!("unit production receiver retains its original unit state") };
        if let Some(position) = state.command_position() {
            let position = *position.borrow();
            ai.command_position_forwarded_world(
                position, units.resolve_ref(world, &reference, detached), world, &world.unit_commands,
            );
        }
        let PayloadState::Units(state) =
            super::super::payloads::update::payload_state(world, units, command_source, detached)
        else { unreachable!("unit production receiver retains its original unit state") };
        let command = match state {
            UnitState::Factory(state) => state.command,
            UnitState::Reconstructor(state) => state.command,
            _ => unreachable!("factory/reconstructor production command dispatch"),
        };
        let default_command = units.resolve_unit_type(units.resolve_ref(world, reference, None).type_ref()).default_command;
        if let Some(command) = command.or(default_command) {
            units.with_unit_ref_mut_access(world, &reference, |unit, _, units| {
                let definition = units.resolve_unit_type(unit.type_ref());
                ai.command(command, unit, definition);
            });
        }
    }
    units.put_controller_ref(world, &reference, controller);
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
            Self::Factory(factory) => &factory.unit.payload,
            Self::Reconstructor(config) => &config.unit.payload,
            Self::Assembler(config) => &config.payload,
            Self::AssemblerModule(config) => &config.payload,
        }
    }
    pub fn after_patch(&mut self, base: &mut Block, item_store: &crate::type_::ItemStore) {
        match self {
            Self::Factory(config) => config.init_capacities(base, item_store),
            Self::Reconstructor(config) => config.init_capacities(base, item_store),
            Self::Assembler(config) => config.init_capacities(base, item_store),
            Self::AssemblerModule(_) => {}
        }
    }
    pub fn check_content_array_capacity(&mut self, items: usize) {
        match self {
            Self::Factory(config) => config.check_content_array_capacity(items),
            Self::Reconstructor(config) => config.check_content_array_capacity(items),
            Self::Assembler(config) => config.check_content_array_capacity(items),
            Self::AssemblerModule(_) => {}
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
            Self::Factory(_) | Self::Reconstructor(_) => None,
        }
    }
    pub fn create_state(&self) -> UnitState {
        match self {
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
            Self::AssemblerModule(_) => 0,
        }
    }

    pub fn accept_item(
        &self,
        base: &Block,
        state: &UnitState,
        building: &Building,
        item: &ContentRef,
        item_store: &crate::type_::ItemStore,
        context: ItemContext<'_>,
    ) -> bool {
        let rules = context.rules;
        match (self, state) {
            (Self::Factory(factory), UnitState::Factory(state)) => {
                state.accept_item(factory, building, item, rules, item_store)
            }
            (Self::Reconstructor(config), UnitState::Reconstructor(_)) => {
                config.accept_item(base, building, item, rules, item_store)
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => {
                state.accept_item(config, building, item, rules, item_store)
            }
            (Self::AssemblerModule(config), UnitState::AssemblerModule(_)) => {
                building.accept_item(base, item)
            }
            _ => unreachable!("unit block definition matches its state"),
        }
    }
    pub fn maximum_accepted(
        &self,
        base: &Block,
        item: &ContentRef,
        team: TeamId,
        item_store: &crate::type_::ItemStore,
        context: ItemContext<'_>,
    ) -> i32 {
        let rules = context.rules;
        match self {
            Self::Factory(factory) => factory.maximum_accepted(item, team, rules, item_store),
            Self::Reconstructor(config) => config.maximum_accepted(item, team, rules, item_store),
            Self::Assembler(config) => config.maximum_accepted(item, team, rules, item_store),
            Self::AssemblerModule(_) => base.item_capacity,
        }
    }
    pub fn created(&self, state: &mut UnitState, context: BuildingCreateContext<'_>) {
        match (self, state) {
            (Self::Factory(factory), UnitState::Factory(state)) => state.created(factory, context),
            (Self::Reconstructor(_), UnitState::Reconstructor(_))
            | (Self::Assembler(_), UnitState::Assembler(_))
            | (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => {}
            _ => unreachable!("unit block definition matches its state"),
        }
    }
    pub fn is_unit_block(&self) -> bool {
        matches!(self, Self::Factory(_) | Self::Reconstructor(_))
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
        payload: &PayloadRef,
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
            let payload = payload.borrow();
            let Payload::Unit(payload) = &*payload else {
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
        payload: &PayloadRef,
        units: &UnitWorld,
        game: &GameState,
        show_overlay: impl FnMut(&'static str),
        cannot_upgrade: impl FnMut(),
        detached: Option<&crate::entities::Unit>,
    ) -> bool {
        match (self, state) {
            (Self::Factory(_), UnitState::Factory(_)) => false,
            (Self::Reconstructor(config), UnitState::Reconstructor(state)) => {
                let reference = match &*payload.borrow() {
                    Payload::Unit(payload) => Some(payload.unit.clone()),
                    Payload::Build(_) => None,
                };
                reference.is_some_and(|reference| state.check_payload_accept(
                    config, building, source, &reference, world, units, game,
                    show_overlay, cannot_upgrade,
                ))
            },
            (Self::Assembler(config), UnitState::Assembler(state)) => state.accept_content(
                config,
                building,
                &payload_key(payload, world, units),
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
                &game.rules.borrow(),
                world,
                units,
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
                state.accept_content(config, target, &payload_key(payload, world, units), true, &game.rules.borrow(), world, units)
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
            (Self::Factory(_), UnitState::Factory(_)) => false,
            (Self::Reconstructor(config), UnitState::Reconstructor(state)) => {
                if state.unit.payload.payload.is_some()
                    || (!building.enabled && building.reference != source.reference)
                    || crate::world::Tile::relative(
                        building.tile_x(),
                        building.tile_y(),
                        source.tile_x(),
                        source.tile_y(),
                    ) as i32
                        == building.rotation
                {
                    return false;
                }
                let Some(upgrade) = config.upgrade(unit.type_ref()) else {
                    return false;
                };
                if Reconstructor::needs_upgrade_warning(&upgrade, building.team, units, game) {
                    cannot_upgrade();
                    return false;
                }
                Reconstructor::can_accept_target(&upgrade, building.team, units, game)
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => state.accept_content(
                config,
                building,
                &PayloadContent::Unit(unit.type_ref().clone()),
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
                &game.rules.borrow(),
                world,
                units,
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
                    &PayloadContent::Unit(unit.type_ref().clone()),
                    true,
                    &game.rules.borrow(),
                    world,
                    units,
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
            (Self::Factory(_), UnitState::Factory(_)) => false,
            (Self::Reconstructor(config), UnitState::Reconstructor(_)) => {
                config.accept_unit_payload(unit.type_ref(), building.team, units, game)
            }
            (Self::Assembler(config), UnitState::Assembler(state)) => {
                state.plan(config).requirements.borrow().iter().any(|stack| {
                    let stack = stack.borrow();
                    stack.item == PayloadContent::Unit(unit.type_ref().clone())
                        && state.blocks.get(&stack.item)
                            < Mathf::round(
                                stack.amount as f32 * game.rules.borrow().unit_cost(building.team),
                            )
                })
            }
            (Self::AssemblerModule(_), UnitState::AssemblerModule(_)) => false,
            _ => unreachable!("unit block definition matches its state"),
        }
    }
    pub fn outputs_items(&self, base: &Block) -> bool {
        match self {
            Self::Factory(factory) => factory.outputs_items(),
            Self::Reconstructor(_) => base.has_items,
            Self::Assembler(_) => base.has_items,
            Self::AssemblerModule(_) => base.has_items,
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
            Self::Factory(state) => &state.unit.payload,
            Self::Reconstructor(state) => &state.unit.payload,
            Self::Assembler(state) => &state.payload,
            Self::AssemblerModule(state) => &state.payload,
        }
    }
    pub fn base_mut(&mut self) -> &mut PayloadBlockState {
        match self {
            Self::Factory(state) => &mut state.unit.payload,
            Self::Reconstructor(state) => &mut state.unit.payload,
            Self::Assembler(state) => &mut state.payload,
            Self::AssemblerModule(state) => &mut state.payload,
        }
    }
    pub fn spawned(&mut self) {
        match self {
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
            Self::AssemblerModule(_) => Ok(()),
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
            Self::AssemblerModule(_) => Ok(()),
        }
    }
}
