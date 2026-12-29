// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/world/blocks/ConstructBlock.java (ConstructBuild)
use crate::{
    ContentId, EntityId, TeamId,
    core::World,
    entities::unit_world::UnitWorld,
    world::{
        Block, Building, ItemContext,
        blocks::{
            defense::runtime::DefensePayloadState, distribution::runtime::LogisticsState,
            logic::runtime::LogicState, production::runtime::ProductionPayloadState,
        },
    },
};
impl World {
    /// Building.dropped dispatch, including subclasses inheriting PowerNodeBuild.dropped.
    pub fn dropped_payload(
        &mut self,
        id: EntityId,
    ) -> Result<(), super::runtime::PayloadRuntimeError> {
        if crate::world::blocks::logic::runtime::LogicRuntime::dropped_payload(self, id)? {
            return Ok(());
        }
        let building = &self.buildings[&id];
        let block = self.resolve_block(&building.block);
        if matches!(
            block.subclass.as_deref(),
            Some("StackConveyor" | "PowerNode" | "LongPowerNode" | "PowerSource")
        ) && !self
            .logistics
            .definitions
            .contains_key(&building.block.object_id())
        {
            return Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                building.block.id(),
            ));
        }
        self.logistics_dropped(building.tile);
        Ok(())
    }
}
/// The original owning slot, retained while a delayed callback borrows the
/// carried building by value. No second building or payload registry is created.
pub struct BuildPayloadLocation {
    root: PayloadRoot,
    children: Vec<PayloadChild>,
}
enum PayloadRoot {
    Unit(EntityId, usize),
    Building(EntityId),
}
enum PayloadChild {
    Unit(usize),
    Building,
}

impl BuildPayloadLocation {
    pub fn restore(self, world: &mut World, units: &mut UnitWorld, payload: BuildPayload) {
        let payload = super::Payload::Build(payload);
        if self.children.is_empty() {
            match self.root {
                PayloadRoot::Unit(id, index) => {
                    units
                        .units
                        .get_mut(&id)
                        .unwrap()
                        .payloads
                        .insert(index, payload);
                }
                PayloadRoot::Building(id) => {
                    world.payloads.states.get_mut(&id).unwrap().put(payload)
                }
            }
        } else {
            restore_descendant(self.root.payload_mut(world, units), &self.children, payload);
        }
    }
}
impl PayloadRoot {
    fn payload_mut<'a>(
        &self,
        world: &'a mut World,
        units: &'a mut UnitWorld,
    ) -> &'a mut super::Payload {
        match *self {
            Self::Unit(id, index) => &mut units.units.get_mut(&id).unwrap().payloads[index],
            Self::Building(id) => world
                .payloads
                .states
                .get_mut(&id)
                .unwrap()
                .payload_mut()
                .unwrap(),
        }
    }
    fn take(&self, world: &mut World, units: &mut UnitWorld) -> super::Payload {
        match *self {
            Self::Unit(id, index) => units.units.get_mut(&id).unwrap().payloads.remove(index),
            Self::Building(id) => world.payloads.states.get_mut(&id).unwrap().take().unwrap(),
        }
    }
}

fn locate_descendant(payload: &super::Payload, id: EntityId) -> Option<Vec<PayloadChild>> {
    match payload {
        super::Payload::Build(build) if build.build.id == id => Some(Vec::new()),
        super::Payload::Build(build) => {
            let mut path = locate_descendant(build.payloads.as_ref()?.payload()?, id)?;
            path.insert(0, PayloadChild::Building);
            Some(path)
        }
        super::Payload::Unit(unit) => {
            for (index, child) in unit.unit.payloads.iter().enumerate() {
                if let Some(mut path) = locate_descendant(child, id) {
                    path.insert(0, PayloadChild::Unit(index));
                    return Some(path);
                }
            }
            None
        }
    }
}
fn find_descendant(payload: &super::Payload, id: EntityId) -> Option<&BuildPayload> {
    match payload {
        super::Payload::Build(build) if build.build.id == id => Some(build),
        super::Payload::Build(build) => find_descendant(build.payloads.as_ref()?.payload()?, id),
        super::Payload::Unit(unit) => unit
            .unit
            .payloads
            .iter()
            .find_map(|payload| find_descendant(payload, id)),
    }
}
fn take_descendant(payload: &mut super::Payload, children: &[PayloadChild]) -> super::Payload {
    match (&children[0], payload) {
        (PayloadChild::Unit(index), super::Payload::Unit(unit)) => {
            if children.len() == 1 {
                unit.unit.payloads.remove(*index)
            } else {
                take_descendant(&mut unit.unit.payloads[*index], &children[1..])
            }
        }
        (PayloadChild::Building, super::Payload::Build(build)) => {
            let state = build.payloads.as_mut().unwrap();
            if children.len() == 1 {
                state.take().unwrap()
            } else {
                take_descendant(state.payload_mut().unwrap(), &children[1..])
            }
        }
        _ => unreachable!("payload location describes its owning payload kind"),
    }
}
fn restore_descendant(
    payload: &mut super::Payload,
    children: &[PayloadChild],
    carried: super::Payload,
) {
    match (&children[0], payload) {
        (PayloadChild::Unit(index), super::Payload::Unit(unit)) => {
            if children.len() == 1 {
                unit.unit.payloads.insert(*index, carried);
            } else {
                restore_descendant(&mut unit.unit.payloads[*index], &children[1..], carried);
            }
        }
        (PayloadChild::Building, super::Payload::Build(build)) => {
            let state = build.payloads.as_mut().unwrap();
            if children.len() == 1 {
                state.put(carried);
            } else {
                restore_descendant(state.payload_mut().unwrap(), &children[1..], carried);
            }
        }
        _ => unreachable!("payload location describes its owning payload kind"),
    }
}

pub struct BuildPayload {
    pub build: Building,
    pub production: Option<Box<ProductionPayloadState>>,
    pub defense: Option<Box<DefensePayloadState>>,
    pub logistics: Option<Box<LogisticsState>>,
    pub logic: Option<Box<LogicState>>,
    pub payloads: Option<Box<super::runtime::PayloadState>>,
    pub construction: Option<Box<crate::world::blocks::construct_block::ConstructState>>,
    pub cargo: Option<crate::world::blocks::units::CargoStateRef>,
}
impl BuildPayload {
    pub fn payload(
        &self,
        world: &World,
    ) -> Result<Option<&super::Payload>, super::runtime::PayloadRuntimeError> {
        if let Some(state) = &self.payloads {
            return Ok(state.payload());
        }
        if super::runtime::PayloadRuntime::unported_override(world.resolve_block(&self.build.block))
        {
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
    ) -> Result<Option<super::Payload>, super::runtime::PayloadRuntimeError> {
        if let Some(state) = &mut self.payloads {
            return Ok(state.take());
        }
        if super::runtime::PayloadRuntime::unported_override(world.resolve_block(&self.build.block))
        {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block.id(),
            ))
        } else {
            Ok(None)
        }
    }
    pub fn find_carried<'a>(
        world: &'a World,
        units: &'a UnitWorld,
        id: EntityId,
    ) -> Option<&'a Self> {
        units
            .units
            .values()
            .find_map(|unit| {
                unit.payloads
                    .iter()
                    .find_map(|payload| find_descendant(payload, id))
            })
            .or_else(|| {
                world.payloads.states.values().find_map(|state| {
                    state
                        .payload()
                        .and_then(|payload| find_descendant(payload, id))
                })
            })
    }
    /// Completes block.newBuilding().create constructor state against the one
    /// shared random stream, before readAll or a constructor exports the payload.
    pub fn initialize_state(&mut self, world: &mut World, units: &mut UnitWorld) {
        self.initialize_transfer_state(world);
        if self.cargo.is_none() {
            self.cargo = world.cargo.create_state(&self.build.block);
        }
        if let Some(state) = &self.cargo {
            world
                .cargo
                .register_state_ref(&self.build.object_ref(), state);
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
                .create_payload_state(&mut self.build, base, world.time, &mut world.rng, units)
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
    pub(super) fn is_defense(&self, world: &World) -> bool {
        world
            .defense
            .blocks
            .contains_key(&self.build.block.object_id())
            || world.defense.turrets.handles(&self.build.block)
    }
    pub(crate) fn initialize_transfer_state(&mut self, world: &World) {
        if self.construction.is_none()
            && world.resolve_block(&self.build.block).subclass.as_deref() == Some("ConstructBlock")
        {
            self.construction = Some(Box::new(
                crate::world::blocks::construct_block::ConstructState::new(
                    world.block_ref(crate::content::Blocks::AIR),
                ),
            ));
        }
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
            return Ok(world.production.payload_should_consume(
                &self.build,
                state,
                world.resolve_block(&self.build.block),
                &game.env_attrs,
            ));
        }
        if let Some(state) = &self.logistics {
            if let LogisticsState::LaunchPad(state) = state.as_ref() {
                let config = world.logistics.definition(&self.build.block).unwrap();
                let crate::world::blocks::distribution::runtime::LogisticsBlock::LaunchPad(config) =
                    &*config
                else {
                    unreachable!()
                };
                return Ok(state.should_consume(config));
            }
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
        if self.is_defense(world) {
            let defense = self.defense.as_ref().ok_or(
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block.id()),
            )?;
            if let Some(crate::world::blocks::defense::runtime::DefenseState::RepairTurret(state)) =
                &defense.defense
            {
                let power = world
                    .resolve_block(&self.build.block)
                    .cons_power
                    .as_ref()
                    .unwrap()
                    .power();
                return Ok(power.repair_demand(&self.build, state));
            }
            return Ok(defense.should_consume(world, units, &self.build));
        }
        // No logic building in this revision overrides Building.shouldConsume.
        if world
            .processors
            .definitions
            .contains_key(&self.build.block.object_id())
        {
            return Ok(self.build.should_consume());
        }
        Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
            self.build.block.id(),
        ))
    }
    pub fn accept_item(
        &mut self,
        world: &World,
        item: ContentId,
        item_context: ItemContext<'_>,
    ) -> Result<bool, super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if let Some(state) = &self.production {
            Ok(world.production.payload_accept_item(
                &self.build,
                state,
                world.resolve_block(&self.build.block),
                item,
            ))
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
        item: ContentId,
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
        liquid: ContentId,
    ) -> Result<bool, super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if let Some(state) = &self.production {
            Ok(world.production.payload_accept_liquid(
                &self.build,
                state,
                world.resolve_block(&self.build.block),
                &world.liquids[liquid as usize],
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
        item: ContentId,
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
        if let Some(definition) = world
            .defense
            .turrets
            .blocks
            .get(&self.build.block.object_id())
        {
            if let crate::world::blocks::defense::turrets::TurretDefinition::Item(turret) =
                &*definition.borrow()
            {
                return Ok(turret.remove_stack(item, amount));
            }
        }
        // These registered classes have no removeStack override in the source.
        if self.production.is_some()
            || self.payloads.is_some()
            || self.is_defense(world)
            || world
                .processors
                .definitions
                .contains_key(&self.build.block.object_id())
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
        liquid: ContentId,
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
    /// Finds the same carried building referenced by a delayed building task,
    /// including payload blocks and recursively carried units or buildings.
    pub fn take_carried(
        world: &mut World,
        units: &mut UnitWorld,
        id: EntityId,
    ) -> Option<(Self, BuildPayloadLocation)> {
        let mut location = None;
        'units: for (&unit_id, unit) in &units.units {
            for (index, payload) in unit.payloads.iter().enumerate() {
                if let Some(children) = locate_descendant(payload, id) {
                    location = Some(BuildPayloadLocation {
                        root: PayloadRoot::Unit(unit_id, index),
                        children,
                    });
                    break 'units;
                }
            }
        }
        if location.is_none() {
            for (&building_id, state) in &world.payloads.states {
                if let Some(children) = state
                    .payload()
                    .and_then(|payload| locate_descendant(payload, id))
                {
                    location = Some(BuildPayloadLocation {
                        root: PayloadRoot::Building(building_id),
                        children,
                    });
                    break;
                }
            }
        }
        let location = location?;
        let payload = if location.children.is_empty() {
            location.root.take(world, units)
        } else {
            take_descendant(location.root.payload_mut(world, units), &location.children)
        };
        let super::Payload::Build(payload) = payload else {
            unreachable!("located building payload")
        };
        Some((payload, location))
    }
    pub fn remove(&mut self, world: &mut World) {
        if !self.build.added {
            return;
        }
        if let Some(group) = self.build.update_group.take() {
            group.remove(self.build.id);
        }
        self.build.added = false;
        world
            .events
            .push(crate::core::world::WorldEvent::BuildingRemoved(
                self.build.id,
            ));
    }
    /// pickedUp runs before removal; onRemoved observes that same subtype state,
    /// and afterPickedUp runs only after the original body leaves its tile.
    pub fn capture(
        world: &mut World,
        id: EntityId,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Self> {
        let building = &world.buildings[&id];
        let reference = building.object_ref();
        let block = building.block.clone();
        let position = building.tile;
        if let Some(state) = world.production.take_payload_state(id, &block) {
            world.production.restore_payload_state(id, state);
        }
        let defense = world.defense.take_payload_state(id);
        world.defense.restore_payload_state(id, defense);
        if let Some(state) = world.take_logistics_payload_state(position) {
            world
                .logistics
                .states
                .insert_for(&reference, position, state);
        }
        if let Some(state) = world.payloads.take_payload_state(id) {
            world.payloads.restore_payload_state(id, state);
        }
        let mut payload = world
            .take_building_bundle(id, combat, access, frame, detached_unit)?
            .unwrap();
        // Tile.remove already performs its exact neighbour updates and tile
        // notifications; pickup must not repeat them over every building.
        let mut logistics = payload.logistics.take().map(|state| *state);
        world.finish_logistics_pickup(&mut payload.build, &mut logistics);
        payload.logistics = logistics.map(Box::new);
        if let Some(state) = &mut payload.logic {
            state.after_picked_up();
        }
        Ok(payload)
    }
    /// Places the same Building and all transient state at its new tile.
    pub fn place(
        self,
        world: &mut World,
        x: i32,
        y: i32,
        rotation: i32,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<EntityId> {
        let id = world
            .set_block_with(
                x,
                y,
                self.build.block.clone(),
                self.build.team,
                rotation,
                Some(self),
                combat,
                access,
                frame,
            )?
            .unwrap();
        world.dropped_payload(id).map_err(std::io::Error::other)?;
        Ok(id)
    }
    /// A synthetic Building.create starts on emptyTile, not in the tile or
    /// entity groups. Its own power graph and subclass state exist immediately.
    pub(crate) fn create(
        world: &mut World,
        units: &mut UnitWorld,
        block: &crate::ctype::ContentRef,
        team: TeamId,
    ) -> Self {
        let graph_id = if world.resolve_block(block).has_power {
            let graph = crate::world::blocks::power::PowerGraph::new();
            let id = graph.id();
            world.logistics.graphs.insert(id, graph);
            id
        } else {
            0
        };
        let mut payload = Self::new(
            world.resolve_block(block),
            team,
            (world.item_count, world.liquid_count),
            graph_id,
            world.empty_tile_ref(),
        );
        payload.initialize_state(world, units);
        payload
    }
    pub fn new(
        block: &Block,
        team: TeamId,
        content_counts: (usize, usize),
        graph_id: i32,
        empty_tile: crate::world::TileRef,
    ) -> Self {
        let mut building = Building::new(block, team, content_counts, graph_id);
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
