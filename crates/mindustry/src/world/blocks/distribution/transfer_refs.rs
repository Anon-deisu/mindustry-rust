// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/distribution/Sorter.java
// Source: core/src/mindustry/world/blocks/distribution/OverflowGate.java
//! Virtual transfers resolve both Java receivers through their canonical owning slots.

use super::{
    ItemWorldView, TransportKind,
    item_bridge::BridgeWorldView,
    runtime::{LogisticsBlock, LogisticsState},
};
use crate::{
    ContentId, TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        Block, Building, BuildingRef, ItemContext,
        blocks::{
            defense::{
                block_unit_world::{self, resolve_building, resolve_building_mut},
                turrets::TurretDefinition,
            },
            payloads::{
                BuildPayload,
                runtime::{PayloadDefinition, PayloadState},
            },
            production::runtime::{ProductionBlock, ProductionState},
        },
        building_ref::find_in_unit,
        edges,
    },
};
use std::{cell::RefCell, collections::BTreeMap, io};

/// An object identity, never a tile coordinate. The view retains its strong reference.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct RefKey(u64);

pub(crate) struct TransferView<'a, 'units> {
    pub world: &'a World,
    pub access: &'a UnitCombatAccess<'units>,
    pub detached_unit: Option<&'a Unit>,
    pub detached_building: Option<&'a Building>,
    references: RefCell<BTreeMap<u64, BuildingRef>>,
}
impl<'a, 'units> TransferView<'a, 'units> {
    pub fn new(
        world: &'a World,
        access: &'a UnitCombatAccess<'units>,
        detached_unit: Option<&'a Unit>,
        detached_building: Option<&'a Building>,
    ) -> Self {
        Self {
            world,
            access,
            detached_unit,
            detached_building,
            references: RefCell::new(BTreeMap::new()),
        }
    }
    pub fn capture(&self, reference: &BuildingRef) -> RefKey {
        self.references
            .borrow_mut()
            .insert(reference.object_id(), reference.clone());
        RefKey(reference.object_id())
    }
    pub fn reference(&self, key: RefKey) -> BuildingRef {
        self.references.borrow()[&key.0].clone()
    }
    pub fn payload(&self, key: RefKey) -> Option<&'a BuildPayload> {
        let reference = self.reference(key);
        self.detached_unit
            .and_then(|unit| find_in_unit(unit, &reference))
            .or_else(|| {
                block_unit_world::building_ref_parts(self.world, self.access)
                    .find_payload(&reference)
            })
    }
    pub fn state(&self, key: RefKey) -> Option<&'a LogisticsState> {
        super::state_refs::state(
            self.world,
            self.access,
            &self.reference(key),
            self.detached_unit,
            self.detached_building,
        )
    }
    pub fn production_state(&self, key: RefKey) -> Option<&'a ProductionState> {
        if let Some(payload) = self.payload(key) {
            payload.production.as_ref().map(|state| &state.state)
        } else {
            self.world.production.states.get(&self.building(key).id)
        }
    }
    pub fn payload_state(&self, key: RefKey) -> Option<&'a PayloadState> {
        if let Some(payload) = self.payload(key) {
            payload.payloads.as_deref()
        } else {
            self.world.payloads.states.get(&self.building(key).id)
        }
    }
    pub fn tile_key(&self, tile: TilePosition) -> Option<RefKey> {
        self.world
            .current_build_ref(tile)
            .map(|reference| self.capture(&reference))
    }
    pub fn nearby_key(&self, key: RefKey, direction: i32) -> Option<RefKey> {
        let building = self.building(key);
        let size = self.world.resolve_block(&building.block).size;
        let (dx, dy) = match direction.rem_euclid(4) {
            0 => (size / 2 + 1, 0),
            1 => (0, size / 2 + 1),
            2 => (-(size + 1) / 2, 0),
            _ => (0, -(size + 1) / 2),
        };
        self.world
            .tile(building.tile_x() + dx, building.tile_y() + dy)
            .and_then(|tile| tile.build.as_ref())
            .map(|reference| self.capture(reference))
    }
    pub fn relative_direction(&self, source: RefKey, destination: RefKey) -> i32 {
        let source = self.world.resolve_tile(self.building(source).tile_ref());
        let destination = self
            .world
            .resolve_tile(self.building(destination).tile_ref());
        source.absolute_relative_to(
            destination.x as i32,
            destination.y as i32,
            self.world.resolve_block(&source.block).size,
        ) as i32
    }
    pub fn source_is_unloader(&self, source: RefKey) -> bool {
        self.world
            .payloads
            .definitions
            .get(&self.building(source).block.object_id())
            .is_some_and(|definition| {
                matches!(&*definition.borrow(), PayloadDefinition::Unloader(_))
            })
    }
}

impl ItemWorldView<RefKey> for TransferView<'_, '_> {
    fn building(&self, key: RefKey) -> &Building {
        resolve_building(
            self.world,
            self.access,
            &self.reference(key),
            self.detached_unit,
            self.detached_building,
        )
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block {
        self.world.resolve_block(reference)
    }
    fn kind(&self, key: RefKey) -> TransportKind {
        match self.state(key) {
            Some(LogisticsState::Conveyor(_)) => TransportKind::Conveyor,
            Some(LogisticsState::Router(_)) => TransportKind::Router,
            Some(LogisticsState::OverflowGate) => TransportKind::OverflowGate,
            Some(LogisticsState::Junction(_)) => TransportKind::Junction,
            Some(LogisticsState::Duct(_)) => TransportKind::Duct,
            _ => TransportKind::Other,
        }
    }
    fn same_at(&self, key: RefKey, tile: TilePosition) -> bool {
        self.world.current_build_ref(tile).as_ref() == Some(&self.reference(key))
    }
    fn nearby(&self, key: RefKey, direction: i32) -> Option<RefKey> {
        self.nearby_key(key, direction)
    }
    fn relative_direction(&self, source: RefKey, destination: RefKey) -> i32 {
        TransferView::relative_direction(self, source, destination)
    }
    fn proximity(&self, key: RefKey) -> Vec<RefKey> {
        self.building(key)
            .proximity
            .iter()
            .map(|reference| self.capture(reference))
            .collect()
    }
    fn facing_direction(&self, source: RefKey, destination: RefKey) -> i32 {
        let source = self.world.resolve_tile(self.building(source).tile_ref());
        let destination = self
            .world
            .resolve_tile(self.building(destination).tile_ref());
        edges::get_facing_edge_tile(self.world, source, destination)
            .relative_to(destination.x as i32, destination.y as i32) as i32
    }
    fn relative_to_edge(&self, destination: RefKey, source: RefKey) -> i32 {
        super::DirectionBridge::relative_to_edge(
            self.world,
            self.building(destination),
            self.building(source),
        )
    }
    fn accept_item(
        &self,
        destination: RefKey,
        source: RefKey,
        item: ContentId,
        context: ItemContext<'_>,
    ) -> bool {
        let building = self.building(destination);
        if let Some(accepted) = self
            .world
            .cargo
            .accept_item(self.world.resolve_block(&building.block), building)
        {
            return accepted;
        }
        if let Some(definition) = self
            .world
            .defense
            .turrets
            .blocks
            .get(&building.block.object_id())
        {
            match &*definition.borrow() {
                TurretDefinition::Item(config) => {
                    let state = if let Some(payload) = self.payload(destination) {
                        payload.defense.as_ref().unwrap().turret.as_ref().unwrap()
                    } else {
                        &self.world.defense.turrets.states[&building.id]
                    };
                    return config.accept_item(state, item);
                }
                TurretDefinition::Liquid(_) | TurretDefinition::ContinuousLiquid(_) => {
                    return false;
                }
                _ => {}
            }
        }
        if let Some(state) = self.production_state(destination) {
            if let Some(result) = self.world.production.accept_item_state(building, state) {
                return result;
            }
        }
        if let Some(definition) = self
            .world
            .payloads
            .definitions
            .get(&building.block.object_id())
        {
            match &*definition.borrow() {
                PayloadDefinition::Loader(config) => {
                    return config.accept_item(
                        self.world.resolve_block(&building.block),
                        building,
                        self.source_is_unloader(source),
                    );
                }
                PayloadDefinition::Unloader(config) => return config.accept_item(),
                PayloadDefinition::Constructor(_)
                | PayloadDefinition::SingleBlockProducer(_)
                | PayloadDefinition::Units(_) => {
                    return self.world.payloads.payload_accept_item(
                        self.world,
                        building,
                        self.payload_state(destination).unwrap(),
                        item,
                        context,
                    );
                }
                _ => {}
            }
        }
        match self.state(destination) {
            Some(LogisticsState::ItemSource(_)) => false,
            Some(LogisticsState::ItemVoid(state)) => state.accept_item(building),
            Some(LogisticsState::MassDriver(state)) => {
                let definition_body = self.world.logistics.definition(&building.block).unwrap();
                let LogisticsBlock::MassDriver(config) = &*definition_body else {
                    unreachable!()
                };
                state.accept_item_building(config, self.world, building)
            }
            Some(LogisticsState::StackConveyor(state)) => {
                let definition_body = self.world.logistics.definition(&building.block).unwrap();
                let LogisticsBlock::StackConveyor(config) = &*definition_body else {
                    unreachable!()
                };
                state.accept_item(config, self, destination, source, item, context)
            }
            Some(LogisticsState::LaunchPad(state)) => {
                let definition_body = self.world.logistics.definition(&building.block).unwrap();
                let LogisticsBlock::LaunchPad(config) = &*definition_body else {
                    unreachable!()
                };
                state.accept_item(
                    config,
                    self.world.resolve_block(&building.block),
                    building,
                    item,
                )
            }
            Some(LogisticsState::DuctBridge(state)) => {
                let definition_body = self.world.logistics.definition(&building.block).unwrap();
                let LogisticsBlock::DuctBridge(config) = &*definition_body else {
                    unreachable!()
                };
                state.accept_item_buildings(config, self.world, building, self.building(source))
            }
            Some(
                LogisticsState::ItemBridge(state)
                | LogisticsState::BufferedItemBridge(super::BufferedItemBridgeBuild {
                    bridge: state,
                    ..
                })
                | LogisticsState::LiquidBridge(state),
            ) => state.accept_item(
                &self.bridge_definition(destination).unwrap(),
                self,
                destination,
                source,
            ),
            Some(LogisticsState::Conveyor(state)) => {
                if matches!(
                    self.world.logistics.definition(&building.block).as_deref(),
                    Some(LogisticsBlock::ArmoredConveyor(_))
                ) {
                    super::armored_conveyor::accept_item(state, self, destination, source)
                } else {
                    state.accept_item(self, destination, source)
                }
            }
            Some(LogisticsState::Router(state)) => state.accept_item(self, destination, source),
            Some(LogisticsState::Junction(state)) => state.accept_item(self, destination, source),
            Some(LogisticsState::Duct(state)) => {
                let definition_body = self.world.logistics.definition(&building.block).unwrap();
                let LogisticsBlock::Duct(config) = &*definition_body else {
                    unreachable!()
                };
                state.accept_item(config, self, destination, source)
            }
            Some(LogisticsState::DuctRouter(state)) => state.accept_item(self, destination, source),
            Some(LogisticsState::StackRouter(state)) => {
                state.accept_item(self, destination, source, item)
            }
            Some(LogisticsState::DuctJunction(state)) => {
                state.accept_item(self, destination, source)
            }
            Some(LogisticsState::OverflowDuct(state)) => {
                state.accept_item(self, destination, source)
            }
            Some(LogisticsState::OverflowGate) => {
                let definition_body = self.world.logistics.definition(&building.block).unwrap();
                let LogisticsBlock::OverflowGate(config) = &*definition_body else {
                    unreachable!()
                };
                super::OverflowGateBuild::accept_item(
                    config,
                    self,
                    destination,
                    source,
                    item,
                    context,
                )
            }
            Some(LogisticsState::Sorter(state)) => {
                let definition_body = self.world.logistics.definition(&building.block).unwrap();
                let LogisticsBlock::Sorter(config) = &*definition_body else {
                    unreachable!()
                };
                state.accept_item(config, self, destination, source, item, context)
            }
            Some(LogisticsState::Storage {
                linked_core: Some(core),
            }) => self.accept_item(self.capture(core), source, item, context),
            Some(LogisticsState::Storage { linked_core: None }) => {
                building.items.as_ref().unwrap().get(item)
                    < self.world.resolve_block(&building.block).item_capacity
            }
            Some(LogisticsState::Core(state)) => state.accept_item(
                building.items.as_ref().unwrap().get(item),
                context.rules.core_incinerates,
            ),
            _ => {
                building.items.is_some()
                    && building.accept_item(self.world.resolve_block(&building.block), item)
            }
        }
    }
}

pub fn accept_item_ref(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    destination: &BuildingRef,
    source: &BuildingRef,
    item: ContentId,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) -> bool {
    let view = TransferView::new(world, access, detached_unit, detached_building);
    view.accept_item(
        view.capture(destination),
        view.capture(source),
        item,
        ItemContext {
            rules: &frame.state.rules,
        },
    )
}

pub fn handle_item_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    destination: &BuildingRef,
    source: &BuildingRef,
    item: ContentId,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    let building = resolve_building(
        world,
        access,
        destination,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let (id, block, x, y) = (building.id, building.block.clone(), building.x, building.y);
    if matches!(
        world.logistics.definition(&block).as_deref(),
        Some(LogisticsBlock::ItemVoid(_))
    ) {
        let LogisticsState::ItemVoid(state) = super::state_refs::state_mut(
            world,
            access,
            destination,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
        .unwrap() else {
            unreachable!()
        };
        state.handle_item(item);
        return Ok(());
    }
    // Capture the original definition handle before the actual event callbacks.
    let turret_definition = world
        .defense
        .turrets
        .blocks
        .get(&block.object_id())
        .cloned();
    if turret_definition
        .as_ref()
        .is_some_and(|definition| matches!(&*definition.borrow(), TurretDefinition::Item(_)))
    {
        if item == crate::content::Items::PYRATITE {
            frame.fire_trigger_with_detached(
                world,
                access,
                crate::game::event_type::Trigger::FlameAmmo,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
        }
        if turret_state(
            world,
            access,
            destination,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        )
        .total_ammo
            == 0
        {
            frame.fire_trigger_with_detached(
                world,
                access,
                crate::game::event_type::Trigger::ResupplyTurret,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
        }
        let definition = turret_definition.unwrap();
        let configuration = definition.borrow();
        let TurretDefinition::Item(config) = &*configuration else {
            unreachable!()
        };
        config.handle_item_ammo(
            turret_state_mut(
                world,
                access,
                destination,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            ),
            item,
        );
        return Ok(());
    }
    if world.production.handle_incineration_at(
        &mut world.rng,
        &block,
        id,
        x,
        y,
        false,
        &world.timers,
        frame,
    ) {
        return Ok(());
    }
    enum ItemHandler {
        LinkedCore(BuildingRef),
        Core,
        Routing,
        State,
        Plain,
    }
    let handler = match super::state_refs::state(
        world,
        access,
        destination,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    ) {
        Some(LogisticsState::Storage {
            linked_core: Some(core),
        }) => ItemHandler::LinkedCore(core.clone()),
        Some(LogisticsState::Core(_)) => ItemHandler::Core,
        Some(LogisticsState::OverflowGate | LogisticsState::Sorter(_)) => ItemHandler::Routing,
        Some(_) => ItemHandler::State,
        None => ItemHandler::Plain,
    };
    match handler {
        ItemHandler::LinkedCore(core) => {
            let LogisticsState::Core(core_state) = super::state_refs::state(
                world,
                access,
                &core,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            )
            .unwrap() else {
                unreachable!()
            };
            let full = resolve_building(
                world,
                access,
                &core,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            )
            .items
            .as_ref()
            .unwrap()
            .get(item)
                >= core_state.storage_capacity;
            if full {
                super::state_refs::incinerate_effect(
                    world,
                    access,
                    frame,
                    destination,
                    source,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
            }
            let LogisticsState::Core(core_state) = super::state_refs::state_mut(
                world,
                access,
                &core,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )
            .unwrap() else {
                unreachable!()
            };
            core_state.no_effect = true;
            handle_item_ref(
                world,
                combat,
                access,
                frame,
                &core,
                source,
                item,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
        }
        ItemHandler::Core => {
            super::state_refs::handle_core_item(
                world,
                access,
                frame,
                destination,
                source,
                item,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            );
        }
        ItemHandler::Routing => {
            let target = {
                let view = TransferView::new(
                    world,
                    access,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let key = view.capture(destination);
                let from = view.capture(source);
                let mut rotation = view.building(key).rotation;
                let target = match view.state(key).unwrap() {
                    LogisticsState::OverflowGate => {
                        let definition_body = world.logistics.definition(&block).unwrap();
                        let LogisticsBlock::OverflowGate(config) = &*definition_body else {
                            unreachable!()
                        };
                        super::OverflowGateBuild::tile_target(
                            config,
                            &view,
                            key,
                            from,
                            item,
                            &mut rotation,
                            true,
                            ItemContext {
                                rules: &frame.state.rules,
                            },
                        )
                    }
                    LogisticsState::Sorter(state) => {
                        let definition_body = world.logistics.definition(&block).unwrap();
                        let LogisticsBlock::Sorter(config) = &*definition_body else {
                            unreachable!()
                        };
                        Some(
                            state
                                .tile_target(
                                    config,
                                    &view,
                                    key,
                                    from,
                                    item,
                                    &mut rotation,
                                    true,
                                    ItemContext {
                                        rules: &frame.state.rules,
                                    },
                                )
                                .unwrap(),
                        )
                    }
                    _ => unreachable!(),
                }
                .map(|key| view.reference(key));
                (target, rotation)
            };
            resolve_building_mut(
                world,
                access,
                destination,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
            )
            .rotation = target.1;
            if let Some(target) = target.0 {
                handle_item_ref(
                    world,
                    combat,
                    access,
                    frame,
                    &target,
                    destination,
                    item,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                )?;
            }
        }
        ItemHandler::State => {
            let (direction, source_tile) = {
                let view = TransferView::new(
                    world,
                    access,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let from = view.capture(source);
                let to = view.capture(destination);
                let direction = match view.state(to).unwrap() {
                    LogisticsState::Duct(_) => view.relative_to_edge(to, from),
                    LogisticsState::Conveyor(_) => view.facing_direction(from, to),
                    LogisticsState::DuctJunction(_) | LogisticsState::Junction(_) => {
                        view.relative_direction(from, to)
                    }
                    _ => -1,
                };
                (direction, view.building(from).tile_ref_opt().cloned())
            };
            let time = world.time;
            let timers = world.timers.clone();
            let definition = world.logistics.definitions[&block.object_id()].clone();
            // Mutate the original Building and its original subclass slot together.
            super::state_refs::with_build_state(
                world,
                access,
                destination,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
                |building, state| match state.unwrap() {
                    LogisticsState::StackConveyor(state) => {
                        state.handle_item(building, item, |building| {
                            super::state_refs::stack_effect(
                                &timers,
                                frame,
                                &definition,
                                building,
                                true,
                            );
                        });
                    }
                    LogisticsState::Conveyor(state) => {
                        state.handle_item_building(building, direction, item)
                    }
                    LogisticsState::Router(state) => {
                        state.handle_item_building(building, source_tile, item)
                    }
                    LogisticsState::Duct(state) => {
                        state.handle_item_building(building, direction, item)
                    }
                    LogisticsState::DuctRouter(state) => state.handle_item_building(building, item),
                    LogisticsState::StackRouter(state) => {
                        state.router.handle_item_building(building, item)
                    }
                    LogisticsState::DuctJunction(state) => {
                        state.handle_item_building(building, direction, item)
                    }
                    LogisticsState::OverflowDuct(state) => {
                        state.handle_item_building(building, item)
                    }
                    LogisticsState::Junction(state) => {
                        state.handle_item_direction(direction, item, time)
                    }
                    _ => building.handle_item(item),
                },
            );
        }
        ItemHandler::Plain => resolve_building_mut(
            world,
            access,
            destination,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
        .handle_item(item),
    }
    Ok(())
}

pub(crate) fn increment_dump(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    source: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) {
    let building = resolve_building_mut(world, access, source, detached_unit, detached_building);
    if !building.proximity.is_empty() {
        building.cdump = (building.cdump + 1) % building.proximity.len() as i32;
    }
}

pub(crate) fn can_dump(
    view: &TransferView<'_, '_>,
    source: RefKey,
    destination: RefKey,
    item: ContentId,
) -> bool {
    let building = view.building(source);
    if let Some(definition) = view
        .world
        .production
        .blocks
        .get(&building.block.object_id())
    {
        if let ProductionBlock::Separator(_) = &*definition.borrow() {
            return crate::world::blocks::production::SeparatorBuild::can_dump(
                view.block(&building.block),
                item,
            );
        }
    }
    match view.state(source) {
        Some(
            LogisticsState::ItemBridge(state)
            | LogisticsState::BufferedItemBridge(super::BufferedItemBridgeBuild {
                bridge: state,
                ..
            })
            | LogisticsState::LiquidBridge(state),
        ) => state.check_dump(
            &view.bridge_definition(source).unwrap(),
            view,
            source,
            destination,
        ),
        _ => true,
    }
}

pub fn dump_item_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    item: Option<ContentId>,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<bool> {
    let building = resolve_building(
        world,
        access,
        source,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    if !world.resolve_block(&building.block).has_items
        || building.items.as_ref().unwrap().total() == 0
        || building.proximity.is_empty()
        || item.is_some_and(|item| !building.items.as_ref().unwrap().has(item))
    {
        return Ok(false);
    }
    let dump = building.cdump as usize;
    let item_count = world.items.len();
    let mut i = 0;
    loop {
        let building = resolve_building(
            world,
            access,
            source,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        if i >= building.proximity.len() {
            break;
        }
        let target = building.proximity[(i + dump) % building.proximity.len()].clone();
        let range = item.map_or(0..item_count, |item| item as usize..item as usize + 1);
        for item in range {
            let item = item as ContentId;
            let accepted = {
                let view = TransferView::new(
                    world,
                    access,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let from = view.capture(source);
                let to = view.capture(&target);
                view.building(from).items.as_ref().unwrap().has(item)
                    && view.accept_item(
                        to,
                        from,
                        item,
                        ItemContext {
                            rules: &frame.state.rules,
                        },
                    )
                    && can_dump(&view, from, to, item)
            };
            if accepted {
                handle_item_ref(
                    world,
                    combat,
                    access,
                    frame,
                    &target,
                    source,
                    item,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                )?;
                resolve_building_mut(
                    world,
                    access,
                    source,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                )
                .items
                .as_mut()
                .unwrap()
                .remove(item, 1);
                increment_dump(
                    world,
                    access,
                    source,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                );
                return Ok(true);
            }
        }
        increment_dump(
            world,
            access,
            source,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        );
        i += 1;
    }
    Ok(false)
}

pub fn dump_accumulate_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    source: &BuildingRef,
    item: Option<ContentId>,
    delta: f32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<bool> {
    let building = resolve_building_mut(
        world,
        access,
        source,
        detached_unit.as_deref_mut(),
        detached_building.as_deref_mut(),
    );
    building.dump_accum += building.delta(delta);
    let mut result = false;
    while resolve_building(
        world,
        access,
        source,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    )
    .dump_accum
        >= 1.0
    {
        result |= dump_item_ref(
            world,
            combat,
            access,
            frame,
            source,
            item,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        resolve_building_mut(
            world,
            access,
            source,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )
        .dump_accum -= 1.0;
    }
    Ok(result)
}

impl BridgeWorldView<RefKey> for TransferView<'_, '_> {
    fn bridge_world(&self) -> &World {
        self.world
    }
    fn bridge_key(&self, reference: &BuildingRef) -> RefKey {
        self.capture(reference)
    }
    fn bridge_state(&self, key: RefKey) -> Option<&super::ItemBridgeBuild> {
        self.state(key)?.item_bridge()
    }
}

fn turret_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
    detached_building: Option<&'a Building>,
) -> &'a crate::world::blocks::defense::turrets::TurretBuild {
    let payload = detached_unit
        .and_then(|unit| find_in_unit(unit, reference))
        .or_else(|| block_unit_world::building_ref_parts(world, access).find_payload(reference));
    if let Some(payload) = payload {
        payload.defense.as_ref().unwrap().turret.as_ref().unwrap()
    } else {
        &world.defense.turrets.states
            [&resolve_building(world, access, reference, detached_unit, detached_building).id]
    }
}
fn turret_state_mut<'a>(
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a mut Unit>,
    detached_building: Option<&'a mut Building>,
) -> &'a mut crate::world::blocks::defense::turrets::TurretBuild {
    let carried = detached_unit
        .as_deref()
        .and_then(|unit| find_in_unit(unit, reference))
        .or_else(|| block_unit_world::building_ref_parts(world, access).find_payload(reference))
        .is_some();
    if carried {
        block_unit_world::building_ref_parts_mut(world, access)
            .find_payload(reference, detached_unit, None)
            .unwrap()
            .defense
            .as_mut()
            .unwrap()
            .turret
            .as_mut()
            .unwrap()
    } else {
        let id = resolve_building(
            world,
            access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        )
        .id;
        world.defense.turrets.states.get_mut(&id).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entities::UnitWorld,
        world::{BlockClass, BlockStore, Definition, blocks::production::Separator},
    };

    #[test]
    fn conveyor_and_duct_keep_relative_minus_one_for_self_input() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let belt = blocks.declare(Block::new(1, "belt"), BlockClass::Conveyor);
        let duct = blocks.declare(Block::new(2, "duct"), BlockClass::Duct);
        let mut world = World::new(blocks, 1, 0);
        world.resize(2, 1);
        world.register_logistics_block(&belt, LogisticsBlock::Conveyor(Default::default()));
        world.register_logistics_block(&duct, LogisticsBlock::Duct(Default::default()));
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let access = UnitCombatAccess::new(&mut units);
        let rules = crate::game::Rules::default();
        for (x, reference, expected) in [
            (0, belt, [true, false, true, false]),
            (1, duct, [true, false, true, true]),
        ] {
            let block = world.blocks.resolve(&reference);
            let mut building = Building::new(block, 1, (1, 0), 0);
            building.set_id(x + 1);
            let tile = world.tiles.getn_mut(x, 0);
            tile.block = reference;
            tile.build = Some(building.object_ref());
            building.set_tile(tile, block, 0);
            world.buildings.insert(building.id, building);
            world.initialize_new_logistics_state_for(x + 1);
            for (rotation, accepted) in expected.into_iter().enumerate() {
                world.build_mut(x, 0).unwrap().rotation = rotation as i32;
                let view = TransferView::new(&world, &access, None, None);
                let building = world.build(x, 0).unwrap();
                let key = view.capture(&building.reference);
                assert_eq!(view.relative_to_edge(key, key), -1);
                assert_eq!(
                    view.accept_item(key, key, 0, ItemContext { rules: &rules }),
                    accepted
                );
                assert_eq!(
                    view.state(key)
                        .unwrap()
                        .payload_accept_item(&world, building, 0, ItemContext { rules: &rules })
                        .unwrap(),
                    accepted,
                );
            }
        }
    }

    #[test]
    fn overflow_gate_routes_across_a_gap_from_the_receivers_facing_edge() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let router = blocks.declare(Block::new(1, "router"), BlockClass::Router);
        let gate = blocks.declare(Block::new(2, "overflow-gate"), BlockClass::OverflowGate);
        let mut world = World::new(blocks, 1, 0);
        world.resize(4, 1);
        world.register_logistics_block(&router, LogisticsBlock::Router(Default::default()));
        world.register_logistics_block(&gate, LogisticsBlock::OverflowGate(Default::default()));
        for (x, reference) in [(0, router.clone()), (2, gate), (3, router)] {
            let block = world.blocks.resolve(&reference);
            let mut building = Building::new(block, 1, (1, 0), 0);
            building.set_id(x + 1);
            let tile = world.tiles.getn_mut(x, 0);
            tile.block = reference;
            tile.build = Some(building.object_ref());
            building.set_tile(tile, block, 0);
            world.buildings.insert(building.id, building);
            world.initialize_new_logistics_state_for(x + 1);
        }
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let access = UnitCombatAccess::new(&mut units);
        let view = TransferView::new(&world, &access, None, None);
        let gate = view.capture(&world.build(2, 0).unwrap().reference);
        let source = view.capture(&world.build(0, 0).unwrap().reference);
        let rules = crate::game::Rules::default();
        assert_eq!(view.facing_direction(source, gate), -1);
        assert_eq!(view.relative_to_edge(gate, source), 2);
        assert!(view.accept_item(gate, source, 0, ItemContext { rules: &rules }));
        assert!(!view.accept_item(gate, gate, 0, ItemContext { rules: &rules }));
    }

    #[test]
    fn separator_dump_obeys_the_live_block_filter_without_fixed_item_stacks() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "separator");
        let separator = Separator::new(&mut block);
        block.item_filter = vec![true, false];
        let block = blocks.declare(block, BlockClass::Separator);
        let mut world = World::new(blocks, 2, 0);
        world.production.blocks.insert(
            block.object_id(),
            Definition::new(block.clone(), ProductionBlock::Separator(separator)),
        );
        let source = Building::new(world.resolve_block(&block), 1, (2, 0), 0);
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let access = UnitCombatAccess::new(&mut units);
        let may_dump = |world: &World, item| {
            let view = TransferView::new(world, &access, None, Some(&source));
            let from = view.capture(&source.object_ref());
            can_dump(&view, from, from, item)
        };
        assert!(!may_dump(&world, 0));
        assert!(may_dump(&world, 1));
        world.blocks.resolve_mut(&block).item_filter[1] = true;
        assert!(!may_dump(&world, 1));
    }
}
