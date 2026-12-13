// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
use crate::{
    ContentId, EntityId, TeamId,
    core::World,
    entities::unit_world::UnitWorld,
    world::{
        Block, Building,
        blocks::{
            defense::runtime::DefensePayloadState, distribution::runtime::LogisticsState,
            logic::runtime::LogicState, production::runtime::ProductionPayloadState,
        },
    },
};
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
}
impl BuildPayload {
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
    pub fn initialize_state(&mut self, world: &mut World) {
        self.initialize_transfer_state(world);
        if self.defense.is_none() {
            self.defense = world
                .defense
                .create_payload_state(self.build.block, &mut world.rng)
                .map(Box::new);
        }
        if self.logic.is_none() {
            self.logic = world
                .processors
                .definitions
                .get(&self.build.block)
                .map(|definition| {
                    Box::new(definition.new_saved_state(
                        self.build.id,
                        world.block(self.build.block).privileged,
                        &world.processors.globals,
                    ))
                });
        }
    }
    fn is_defense(&self, world: &World) -> bool {
        world.defense.blocks.contains_key(&self.build.block)
            || world.defense.turrets.handles(self.build.block)
    }
    pub(crate) fn initialize_transfer_state(&mut self, world: &World) {
        if self.production.is_none() {
            self.production = world
                .production
                .create_payload_state(self.build.block, self.build.tile)
                .map(Box::new);
        }
        if self.logistics.is_none() {
            self.logistics = world
                .logistics
                .create_payload_state(world.block(self.build.block), world.items.len())
                .map(Box::new);
        }
        if self.payloads.is_none() {
            self.payloads = world
                .payloads
                .create_payload_state(self.build.block, self.build.rotation)
                .map(Box::new);
        }
    }
    pub(crate) fn power_should_consume(
        &self,
        world: &World,
    ) -> Result<bool, super::runtime::PayloadRuntimeError> {
        if let Some(state) = &self.production {
            return Ok(world.production.payload_should_consume(&self.build, state));
        }
        if let Some(state) = &self.logistics {
            return Ok(state.should_consume(&self.build));
        }
        if let Some(state) = &self.payloads {
            return Ok(world.payloads.payload_should_consume(&self.build, state));
        }
        if world.defense.blocks.contains_key(&self.build.block)
            || world.defense.turrets.blocks.contains_key(&self.build.block)
            || world
                .defense
                .turrets
                .point_blocks
                .contains_key(&self.build.block)
        {
            return self
                .defense
                .as_ref()
                .map(|state| state.should_consume(world, &self.build))
                .ok_or(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                    self.build.block,
                ));
        }
        // No logic building in this revision overrides Building.shouldConsume.
        if world.processors.definitions.contains_key(&self.build.block) {
            return Ok(self.build.should_consume());
        }
        Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
            self.build.block,
        ))
    }
    pub fn accept_item(
        &mut self,
        world: &World,
        item: ContentId,
    ) -> Result<bool, super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if let Some(state) = &self.production {
            Ok(world
                .production
                .payload_accept_item(&self.build, state, item))
        } else if let Some(state) = &self.logistics {
            state
                .payload_accept_item(world, &self.build, item)
                .map_err(|_| {
                    super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block)
                })
        } else if let Some(state) = &self.payloads {
            Ok(world
                .payloads
                .payload_accept_item(world, &self.build, state, item))
        } else if self.is_defense(world) {
            let state = self.defense.as_ref().ok_or(
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block),
            )?;
            Ok(state.payload_accept_item(world, &self.build, item))
        } else {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block,
            ))
        }
    }
    pub fn handle_item(
        &mut self,
        world: &mut World,
        item: ContentId,
    ) -> Result<(), super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if self.production.is_some() {
            crate::world::blocks::production::runtime::ProductionRuntime::handle_payload_item(
                world,
                &mut self.build,
                item,
            );
            Ok(())
        } else if let Some(state) = &mut self.logistics {
            state
                .payload_handle_item(&mut self.build, item)
                .map_err(|_| {
                    super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block)
                })
        } else if self.payloads.is_some() {
            self.build.handle_item(item);
            Ok(())
        } else if self.is_defense(world) {
            let state = self.defense.as_mut().ok_or(
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block),
            )?;
            state.payload_handle_item(world, &mut self.build, item);
            Ok(())
        } else {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block,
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
                &world.liquids[liquid as usize],
            ))
        } else if let Some(state) = &self.logistics {
            state
                .payload_accept_liquid(world, &mut self.build, liquid)
                .map_err(|_| {
                    super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block)
                })
        } else if let Some(state) = &self.payloads {
            Ok(world
                .payloads
                .payload_accept_liquid(world, &self.build, state, liquid))
        } else if self.is_defense(world) {
            let state = self.defense.as_ref().ok_or(
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block),
            )?;
            Ok(state.payload_accept_liquid(world, &self.build, liquid))
        } else {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block,
            ))
        }
    }
    pub fn handle_liquid(
        &mut self,
        world: &mut World,
        liquid: ContentId,
        amount: f32,
    ) -> Result<(), super::runtime::PayloadRuntimeError> {
        self.initialize_transfer_state(world);
        if self.production.is_some() {
            crate::world::blocks::production::runtime::ProductionRuntime::handle_payload_liquid(
                world,
                &mut self.build,
                liquid,
                amount,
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
                super::runtime::PayloadRuntimeError::RuntimeUnavailable(self.build.block),
            )?;
            state.payload_handle_liquid(&mut self.build, liquid, amount);
            Ok(())
        } else {
            Err(super::runtime::PayloadRuntimeError::RuntimeUnavailable(
                self.build.block,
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
        if let Some(group) = self.build.update_group.take() {
            group.remove(self.build.id);
        }
        world
            .events
            .push(crate::core::world::WorldEvent::BuildingRemoved(
                self.build.id,
            ));
    }
    /// Moves implemented subclass state before world removal runs its hooks.
    pub fn capture(world: &mut World, id: EntityId) -> Self {
        let building = &world.buildings[&id];
        let block = building.block;
        let position = building.tile;
        let production = world.production.take_payload_state(id, block).map(Box::new);
        let defense = Some(Box::new(world.defense.take_payload_state(id)));
        let mut logistics = world.take_logistics_payload_state(position);
        let logic = world.processors.take_payload_state(id).map(Box::new);
        let payloads = world.payloads.take_payload_state(id).map(Box::new);
        let mut build = world.take_building(id).unwrap();
        build.proximity.clear();
        world.tile_changes = world.tile_changes.wrapping_add(1);
        world
            .events
            .push(crate::core::world::WorldEvent::TileChanged(position));
        world.rebuild_proximity();
        build.update_group = None;
        world.finish_logistics_pickup(&mut build, &mut logistics);
        Self {
            build,
            production,
            defense,
            logistics: logistics.map(Box::new),
            logic,
            payloads,
        }
    }
    /// Places the same Building and all transient state at its new tile.
    pub fn place(self, world: &mut World, x: i32, y: i32, rotation: i32) -> EntityId {
        let id = world
            .set_block_with(
                x,
                y,
                self.build.block,
                self.build.team,
                rotation,
                Some(self.build),
            )
            .unwrap();
        if let Some(state) = self.production {
            world.production.restore_payload_state(id, *state);
        }
        if let Some(state) = self.defense {
            world.defense.restore_payload_state(id, *state);
        }
        if let Some(state) = self.logic {
            world
                .processors
                .restore_payload_state(id, world.tiles.getn(x, y).pos(), *state);
        }
        if let Some(state) = self.payloads {
            world.payloads.restore_payload_state(id, *state);
        }
        world.restore_logistics_payload_state(
            world.tiles.getn(x, y).pos(),
            self.logistics.map(|state| *state),
        );
        world.rebuild_proximity();
        id
    }
    pub fn new(block: &Block, team: TeamId, content_counts: (usize, usize), graph_id: i32) -> Self {
        let mut building = Building::new(block, team, content_counts, graph_id);
        building.id = crate::entities::entity_group::next_id();
        let empty = i16::MAX as i32 - 20;
        building.tile = (empty << 16) | (empty & 0xffff);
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
        }
    }
    pub fn set(&mut self, x: f32, y: f32) {
        self.build.x = x;
        self.build.y = y;
    }
}
