// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
use crate::{
    ContentId, EntityId, TeamId,
    core::World,
    ctype::ContentRef,
    entities::unit_world::UnitWorld,
    world::{
        Block, Building, ItemContext,
        blocks::{
            defense::runtime::DefensePayloadState, distribution::runtime::LogisticsState,
            logic::runtime::LogicState, production::runtime::ProductionPayloadState,
        },
    },
};
// Canonical Building body and subtype state; not a Java Payload wrapper.
pub struct BuildingOwnedState {
    pub build: Building,
    pub production: Option<Box<ProductionPayloadState>>,
    pub defense: Option<Box<DefensePayloadState>>,
    pub logistics: Option<Box<LogisticsState>>,
    pub logic: Option<Box<LogicState>>,
    pub payloads: Option<Box<super::runtime::PayloadState>>,
    pub construction: Option<Box<crate::world::blocks::construct_block::ConstructState>>,
    pub cargo: Option<crate::world::blocks::units::CargoStateRef>,
}
impl BuildingOwnedState {
    pub fn payload(
        &self,
        world: &World,
    ) -> Result<Option<&super::PayloadRef>, super::runtime::PayloadRuntimeError> {
        if let Some(state) = &self.payloads {
            return Ok(state.payload());
        }
        if super::runtime::PayloadRuntime::unported_override(world.resolve_block(&self.build.block)) {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block.id(),
            ))
        } else {
            Ok(None)
        }
    }
    pub fn take_payload(
        &mut self,
        world: &World,
    ) -> Result<Option<super::PayloadRef>, super::runtime::PayloadRuntimeError> {
        if let Some(state) = &mut self.payloads {
            return Ok(state.take());
        }
        if super::runtime::PayloadRuntime::unported_override(world.resolve_block(&self.build.block)) {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block.id(),
            ))
        } else {
            Ok(None)
        }
    }
    /// Completes block.newBuilding().create constructor state against the one
    /// shared random stream, before readAll or a constructor exports the payload.
    pub fn initialize_state(&mut self, world: &mut World, units: &mut UnitWorld) {
        self.initialize_transfer_state(world);
        if self.cargo.is_none() {
            self.cargo = world.cargo.create_state(&self.build.block);
        }
        if let Some(state) = &self.cargo {
            world.cargo.register_state_ref(&self.build.object_ref(), state);
        }
        if self.logistics.is_none() {
            self.logistics = world
                .logistics
                .create_payload_state(
                    world.blocks.resolve(&self.build.block),
                    world.items.len(),
                    &mut world.rng,
                )
                .map(Box::new);
        }
        if self.defense.is_none() {
            let base = world.blocks.resolve(&self.build.block);
            self.defense = world
                .defense
                .create_payload_state(&mut self.build, base, world.time, &mut world.rng, units, &world.processors.registry.item_builtin_reference(crate::content::Items::COPPER), &world.declared_sounds)
                .map(Box::new);
        }
        if self.logic.is_none() {
            self.logic = world
                .processors
                .definitions
                .get(&self.build.block.object_id())
                .map(|definition| {
                    Box::new(definition.borrow().new_saved_state(
                        self.build.object_ref(),
                        world.resolve_block(&self.build.block).privileged,
                        &world.processors.globals,
                    ))
                });
        }
    }
    fn is_defense(&self, world: &World) -> bool {
        world.defense.blocks.contains_key(&self.build.block.object_id())
            || world.defense.turrets.handles(&self.build.block)
    }
    pub(crate) fn initialize_transfer_state(&mut self, world: &World) {
        if self.production.is_none() {
            self.production = world
                .production
                .create_payload_state(&self.build.block, self.build.tile)
                .map(Box::new);
        }
        if self.payloads.is_none() {
            self.payloads = world
                .payloads
                .create_payload_state(&self.build.block, self.build.rotation)
                .map(Box::new);
        }
    }
    pub(crate) fn power_should_consume(
        &self,
        world: &World,
        units: &UnitWorld,
        game: &crate::game::GameState,
    ) -> Result<bool, super::runtime::PayloadRuntimeError> {
        if let Some(state) = &self.cargo {
            return Ok(state.borrow().should_consume(&self.build));
        }
        if let Some(state) = &self.production {
            return Ok(world.production.payload_should_consume(&self.build, state, world.resolve_block(&self.build.block), &game.env_attrs));
        }
        if let Some(state) = &self.logistics {
            return Ok(state.should_consume(&self.build));
        }
        if let Some(state) = &self.payloads {
            return Ok(world.payloads.payload_should_consume(
                world,
                &self.build,
                state,
                units,
                game,
            ));
        }
        if world.defense.blocks.contains_key(&self.build.block.object_id())
            || world.defense.turrets.blocks.contains_key(&self.build.block.object_id())
            || world
                .defense
                .turrets
                .point_blocks
                .contains_key(&self.build.block.object_id())
        {
            return self
                .defense
                .as_ref()
                .map(|state| state.should_consume(world, units, &self.build))
                .ok_or(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                    self.build.block.id(),
                ));
        }
        // No logic building in this revision overrides Building.shouldConsume.
        if world.processors.definitions.contains_key(&self.build.block.object_id()) {
            return Ok(self.build.should_consume());
        }
        Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
            self.build.block.id(),
        ))
    }
    pub fn accept_item(
        &mut self,
        world: &World,
        item: &crate::type_::ItemRef,
        item_context: ItemContext<'_>,
    ) -> Result<bool, super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if let Some(state) = &self.production {
            Ok(world
                .production
                .payload_accept_item(&self.build, state, world.resolve_block(&self.build.block), item))
        } else if let Some(state) = &self.logistics {
            state
                .payload_accept_item(world, &self.build, item, item_context)
                .map_err(|_| {
                    super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id())
                })
        } else if let Some(state) = &self.payloads {
            Ok(world
                .payloads
                .payload_accept_item(world, &self.build, state, item, item_context))
        } else if self.is_defense(world) {
            let state = self.defense.as_ref().ok_or(
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id()),
            )?;
            Ok(state.payload_accept_item(world, &self.build, item))
        } else {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block.id(),
            ))
        }
    }
    pub fn handle_item(
        &mut self,
        world: &mut World,
        item: &crate::type_::ItemRef,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<(), super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if self.production.is_some() {
            crate::world::blocks::production::runtime::ProductionRuntime::handle_payload_item(
                world,
                &mut self.build,
                item,
                frame,
            );
            Ok(())
        } else if let Some(state) = &mut self.logistics {
            state
                .payload_handle_item(world, &mut self.build, item, frame)
                .map_err(|_| {
                    super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id())
                })
        } else if self.payloads.is_some() {
            self.build.handle_item(item);
            Ok(())
        } else if self.is_defense(world) {
            let state = self.defense.as_mut().ok_or(
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id()),
            )?;
            state.payload_handle_item(world, &mut self.build, item);
            Ok(())
        } else {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block.id(),
            ))
        }
    }
    pub fn accept_liquid(
        &mut self,
        world: &World,
        liquid: &ContentRef,
    ) -> Result<bool, super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if let Some(state) = &self.production {
            Ok(world.production.payload_accept_liquid(
                &self.build,
                state,
                world.resolve_block(&self.build.block),
                world.liquids.resolve(liquid),
            ))
        } else if let Some(state) = &self.logistics {
            state
                .payload_accept_liquid(world, &mut self.build, liquid)
                .map_err(|_| {
                    super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id())
                })
        } else if let Some(state) = &self.payloads {
            Ok(world
                .payloads
                .payload_accept_liquid(world, &self.build, state, liquid))
        } else if self.is_defense(world) {
            let state = self.defense.as_ref().ok_or(
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id()),
            )?;
            Ok(state.payload_accept_liquid(world, &self.build, liquid))
        } else {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block.id(),
            ))
        }
    }
    pub fn remove_stack(
        &mut self,
        world: &mut World,
        item: &crate::type_::ItemRef,
        amount: i32,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<i32, super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if let Some(state) = &mut self.logistics {
            return state
                .payload_remove_stack(world, &mut self.build, item, amount, frame)
                .map_err(|_| {
                    super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id())
                });
        }
        if let Some(definition) = world.defense.turrets.blocks.get(&self.build.block.object_id()) {
            if let crate::world::blocks::defense::turrets::TurretDefinition::Item(turret) = &*definition.borrow() {
                return Ok(turret.remove_stack(item, amount));
            }
        }
        // These registered classes have no removeStack override in the source.
        if self.production.is_some()
            || self.payloads.is_some()
            || self.is_defense(world)
            || world.processors.definitions.contains_key(&self.build.block.object_id())
        {
            return Ok(self.build.remove_stack(item, amount));
        }
        Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
            self.build.block.id(),
        ))
    }
    pub fn handle_liquid(
        &mut self,
        world: &mut World,
        liquid: &ContentRef,
        amount: f32,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> Result<(), super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if self.production.is_some() {
            crate::world::blocks::production::runtime::ProductionRuntime::handle_payload_liquid(
                world,
                &mut self.build,
                liquid,
                amount,
                frame,
            );
            Ok(())
        } else if let Some(state) = &mut self.logistics {
            state.payload_handle_liquid(&mut self.build, liquid, amount);
            Ok(())
        } else if self.payloads.is_some() {
            self.build.handle_liquid(liquid, amount);
            Ok(())
        } else if self.is_defense(world) {
            let state = self.defense.as_mut().ok_or(
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id()),
            )?;
            state.payload_handle_liquid(world, &mut self.build, liquid, amount);
            Ok(())
        } else {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block.id(),
            ))
        }
    }
    pub fn remove(&mut self, world: &mut World) {
        if self.build.added {
            if let Some(group) = self.build.update_group.take() {
                group.remove(self.build.id);
            }
            world.building_group.remove(self.build.id);
            self.build.added = false;
            world
                .events
                .push(crate::core::world::WorldEvent::BuildingRemoved(
                    self.build.id,
                ));
        }
        self.build.stop_sound_loop();
        if let Some(state) = self.logic.as_deref_mut() {
            world.processors.remove_entity_state(state);
        }
    }
    /// pickedUp runs before removal; onRemoved observes that same subtype state,
    /// and afterPickedUp runs only after the original body leaves its tile.
    pub fn capture_ref(
        world: &mut World, reference: &crate::world::BuildingRef,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        mut detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        world.with_building_owned_state_mut(access.world, reference, |state, world, _| {
            use crate::world::blocks::production::runtime::{ProductionBlock, ProductionState};
            use crate::world::blocks::defense::runtime::DefenseState;
            use crate::world::blocks::distribution::runtime::LogisticsState;
            use super::runtime::PayloadState;
            if let Some(production) = state.production.as_mut() {
                if world.production.blocks.get(&state.build.block.object_id()).is_some_and(|config| {
                    matches!(&*config.borrow(), ProductionBlock::AttributeCrafter(_))
                }) {
                    if let ProductionState::Crafter { warmup, attrsum, .. } = &mut production.state {
                        *warmup = 0.0; *attrsum = 0.0;
                    }
                }
                match &mut production.state {
                    ProductionState::Drill { dominant_item, .. } | ProductionState::BurstDrill { dominant_item, .. } => *dominant_item = None,
                    ProductionState::Pump { amount, .. } => *amount = 0.0,
                    ProductionState::SolidPump { boost, valid_tiles, .. } | ProductionState::Fracker { boost, valid_tiles, .. } => { *boost = 0.0; *valid_tiles = 0.0; }
                    _ => {}
                }
            }
            match state.defense.as_mut().and_then(|defense| defense.defense.as_mut()) {
                Some(DefenseState::ShieldWall { radius, .. }) => *radius = 0.0,
                Some(DefenseState::Force { radscl, warmup, .. }) => { *radscl = 0.0; *warmup = 0.0; }
                _ => {}
            }
            match state.logistics.as_deref_mut() {
                Some(LogisticsState::ItemBridge(bridge) | LogisticsState::LiquidBridge(bridge)) => bridge.picked_up(),
                Some(LogisticsState::BufferedItemBridge(bridge)) => bridge.bridge.picked_up(),
                Some(LogisticsState::BeamNode(node)) => { node.links.fill(None); node.dests.fill(None); }
                _ => {}
            }
            if let Some(payload) = state.payloads.as_deref_mut() {
                match payload {
                    PayloadState::Block(base) | PayloadState::Void(base) => base.carried = true,
                    PayloadState::UnitBlock(state) => state.payload.carried = true,
                    PayloadState::Producer(state) => state.payload.carried = true,
                    PayloadState::Loader(state) => state.base.carried = true,
                    PayloadState::Unloader(state) => state.loader.base.carried = true,
                    PayloadState::Units(state) => state.base_mut().carried = true,
                    PayloadState::Extra(state) => state.base_mut().carried = true,
                    _ => {}
                }
            }
        });
        let build = world.resolve_building_ref_with_detached(
            access.world, reference, &[], detached_unit.as_deref().as_slice(), &[],
        );
        let tile = build.tile_ref().clone();
        let air = world.block_ref(crate::content::Blocks::AIR);
        world.set_block_on_tile(&tile, air, crate::game::team::DERELICT, 0,
            combat, access, frame, detached_unit.as_deref_mut())?;
        world.with_building_owned_state_mut(access.world, reference, |state, world, _| {
            let mut logistics = state.logistics.take().map(|state| *state);
            world.finish_logistics_pickup(&mut state.build, &mut logistics);
            state.logistics = logistics.map(Box::new);
            if let Some(logic) = &mut state.logic { logic.after_picked_up(); }
        });
        Ok(())
    }
    pub fn new(
        block: &Block, team: TeamId, content_counts: (usize, usize), graph_id: i32,
        empty_tile: crate::world::TileRef,
        liquids: &crate::type_::LiquidStore,
    ) -> Self {
        let mut building = Building::new(block, team, content_counts, graph_id, liquids);
        building.set_id(crate::entities::entity_group::next_id());
        building.bind_tile_ref(empty_tile);
        Self::from_building(building)
    }
    pub fn from_building(build: Building) -> Self {
        Self {
            build,
            production: None,
            defense: None,
            logistics: None,
            logic: None,
            payloads: None,
            construction: None,
            cargo: None,
        }
    }
    pub fn set(&mut self, x: f32, y: f32) {
        self.build.x = x;
        self.build.y = y;
    }
}

/// Owning store selected before an exact move. Wrapper fields are never taken.
pub(crate) enum BuildingOwnedLocation {
    Live { key: EntityId },
    Retired { object: u64 },
}

impl World {
    /// Lease the original complete state without pickup, remove or initializer hooks.
    pub(crate) fn take_building_owned_state(
        &mut self,
        reference: &crate::world::BuildingRef,
    ) -> (BuildingOwnedState, BuildingOwnedLocation) {
        if let Some(key) = self.buildings.iter().find_map(|(&key, building)| {
            (building.reference == *reference).then_some(key)
        }) {
            let build = self.buildings.remove(&key).unwrap();
            let defense = DefensePayloadState {
                defense: self.defense.states.remove(&key),
                turret: self.defense.turrets.states.remove(&key),
                point: self.defense.turrets.point_states.remove(&key),
                tractor: self.defense.turrets.tractor_states.remove(&key),
            };
            let has_defense = defense.defense.is_some() || defense.turret.is_some()
                || defense.point.is_some() || defense.tractor.is_some();
            let state = BuildingOwnedState {
                build,
                production: self.production.detach_payload_state(key).map(Box::new),
                defense: has_defense.then(|| Box::new(defense)),
                logistics: self.logistics.states.take_object(reference).map(Box::new),
                logic: self.processors.states.remove(&key).map(Box::new),
                payloads: self.payloads.states.remove(&key).map(Box::new),
                construction: self.construction.states.remove(&key).map(Box::new),
                cargo: self.cargo.states.remove(&key),
            };
            (state, BuildingOwnedLocation::Live { key })
        } else {
            let object = reference.object_id();
            let state = self.retired_buildings.remove(&object).unwrap();
            (state, BuildingOwnedLocation::Retired { object })
        }
    }

    pub(crate) fn restore_building_owned_state(
        &mut self,
        state: BuildingOwnedState,
        location: BuildingOwnedLocation,
    ) {
        match location {
            BuildingOwnedLocation::Live { key } => {
                // A callback may install a different object at the reusable ID.
                // The detached original remains its own complete body allocation.
                if self.buildings.contains_key(&key) {
                    self.retired_buildings.insert(state.build.object_id, state);
                    return;
                }
                let BuildingOwnedState {
                    build, production, defense, logistics, logic,
                    payloads, construction, cargo,
                } = state;
                let reference = build.object_ref();
                if let Some(state) = production { self.production.restore_payload_state(key, *state); }
                if let Some(state) = defense { self.defense.restore_payload_state(key, *state); }
                if let Some(state) = logistics { self.logistics.states.restore_ref(&reference, *state); }
                if let Some(state) = logic { self.processors.states.insert(key, *state); }
                if let Some(state) = payloads { self.payloads.states.insert(key, *state); }
                if let Some(state) = construction { self.construction.states.insert(key, *state); }
                if let Some(state) = cargo {
                    self.cargo.register_state_ref(&reference, &state);
                    self.cargo.states.insert(key, state);
                }
                self.buildings.insert(key, build);
            }
            BuildingOwnedLocation::Retired { object } => {
                self.retired_buildings.insert(object, state);
            }
        }
    }

    /// Callback owns the original fields by value and returns those same fields.
    /// Its explicit state argument is the detached receiver for nested operations.
    pub fn with_building_owned_state<R>(
        &mut self,
        units: &mut UnitWorld,
        reference: &crate::world::BuildingRef,
        action: impl FnOnce(BuildingOwnedState, &mut World, &mut UnitWorld) -> (BuildingOwnedState, R),
    ) -> R {
        let (state, location) = self.take_building_owned_state(reference);
        let (state, result) = action(state, self, units);
        self.restore_building_owned_state(state, location);
        result
    }

    pub fn with_building_owned_state_mut<R>(
        &mut self,
        units: &mut UnitWorld,
        reference: &crate::world::BuildingRef,
        action: impl FnOnce(&mut BuildingOwnedState, &mut World, &mut UnitWorld) -> R,
    ) -> R {
        self.with_building_owned_state(units, reference, |mut state, world, units| {
            let result = action(&mut state, world, units);
            (state, result)
        })
    }
}
