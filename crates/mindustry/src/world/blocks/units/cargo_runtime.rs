// Source: core/src/mindustry/world/blocks/units/UnitCargoLoader.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (dumpAccumulate/dump)
use super::{
    unit_cargo_loader::{UnitCargoLoader, UnitTransportSourceBuild},
    unit_cargo_unload_point::{UnitCargoUnloadPoint, UnitCargoUnloadPointBuild},
};
use crate::{
    ContentId, EntityId, TilePosition,
    ai::types::command_ai::CommandError,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{
        CombatWorld, Unit, UnitCombatAccess, unit_creation::UnitCreateContext,
        unit_world::UnitWorld,
    },
    type_::UnitEntityKind,
    world::{
        Block, Building, BuildingRef, Definition,
        blocks::{defense::block_unit_world::resolve_building, distribution::transfer_refs},
    },
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fmt,
    io::{self, Read, Write},
    rc::{Rc, Weak},
};

#[derive(Clone, Debug)]
pub enum CargoDefinition {
    Loader(UnitCargoLoader),
    UnloadPoint(UnitCargoUnloadPoint),
}
impl CargoDefinition {
    pub fn visit_block_refs(&self, _: &mut dyn FnMut(&ContentRef)) {}
    pub fn create_state(&self) -> CargoStateRef {
        Rc::new(RefCell::new(match self {
            Self::Loader(_) => CargoState::Loader(UnitTransportSourceBuild::default()),
            Self::UnloadPoint(_) => CargoState::UnloadPoint(UnitCargoUnloadPointBuild::default()),
        }))
    }
}
#[derive(Clone, Debug)]
pub enum CargoState {
    Loader(UnitTransportSourceBuild),
    UnloadPoint(UnitCargoUnloadPointBuild),
}
impl CargoState {
    pub fn should_consume(&self, building: &Building) -> bool {
        match self {
            Self::Loader(state) => state.should_consume(),
            Self::UnloadPoint(_) => building.enabled,
        }
    }
    pub fn write(&self, output: &mut dyn Write) -> io::Result<()> {
        match self {
            Self::Loader(state) => state.write(output),
            Self::UnloadPoint(state) => state.write(output),
        }
    }
    pub fn read(
        &mut self,
        input: &mut dyn Read,
        map_item: &mut dyn FnMut(ContentId) -> Option<ContentId>,
    ) -> io::Result<()> {
        match self {
            Self::Loader(state) => state.read(input),
            Self::UnloadPoint(state) => state.read(input, map_item),
        }
    }
}
/// Shared original subclass body, never a cloned state snapshot.
pub type CargoStateRef = Rc<RefCell<CargoState>>;

#[derive(Debug)]
pub enum CargoRuntimeError {
    Controller(CommandError),
    Network(io::Error),
}
impl fmt::Display for CargoRuntimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Controller(error) => fmt::Display::fmt(error, f),
            Self::Network(error) => fmt::Display::fmt(error, f),
        }
    }
}
impl std::error::Error for CargoRuntimeError {}

#[derive(Default)]
pub struct CargoRuntime {
    pub definitions: BTreeMap<u64, Definition<CargoDefinition>>,
    pub states: BTreeMap<EntityId, CargoStateRef>,
    pub state_refs: RefCell<BTreeMap<u64, Weak<RefCell<CargoState>>>>,
}
impl CargoRuntime {
    /// UnitCargoLoader overrides BuildingComp.shouldConsume with `unit ==
    /// null`; use that state for its ambient construction loop.
    pub fn ambient_volume(&self, world: &World, building: &Building) -> Option<f32> {
        let definition = self.definitions.get(&building.block.object_id())?.borrow();
        if !matches!(&*definition, CargoDefinition::Loader(_)) {
            return None;
        }
        let state = self.states.get(&building.id)?.borrow();
        Some(if state.should_consume(building) {
            world.resolve_block(&building.block).ambient_sound_volume * building.efficiency
        } else {
            0.0
        })
    }

    /// Lookup follows the same subclass allocation when its Building is a payload
    /// or retired. The live map or owning BuildPayload holds the strong reference.
    pub fn state_ref(&self, reference: &BuildingRef) -> CargoStateRef {
        self.state_refs.borrow()[&reference.object_id()]
            .upgrade()
            .unwrap()
    }
    pub fn register_state_ref(&self, reference: &BuildingRef, state: &CargoStateRef) {
        self.state_refs
            .borrow_mut()
            .insert(reference.object_id(), Rc::downgrade(state));
    }
    pub fn insert_state(&mut self, reference: &BuildingRef, state: CargoStateRef) {
        self.register_state_ref(reference, &state);
        self.states.insert(reference.id(), state);
    }
    pub fn remove_state(&mut self, reference: &BuildingRef) -> Option<CargoStateRef> {
        self.states.remove(&reference.id())
    }
    pub fn state_revision(&self, block: &ContentRef) -> Option<i8> {
        self.definitions
            .contains_key(&block.object_id())
            .then_some(0)
    }
    pub fn write_state(&self, building: &Building, output: &mut dyn Write) -> io::Result<bool> {
        if !self.definitions.contains_key(&building.block.object_id()) {
            return Ok(false);
        }
        self.state_ref(&building.object_ref())
            .borrow()
            .write(output)?;
        Ok(true)
    }
    pub fn read_state(
        &self,
        building: &Building,
        input: &mut dyn Read,
        map_item: &mut dyn FnMut(ContentId) -> Option<ContentId>,
    ) -> io::Result<bool> {
        if !self.definitions.contains_key(&building.block.object_id()) {
            return Ok(false);
        }
        self.state_ref(&building.object_ref())
            .borrow_mut()
            .read(input, map_item)?;
        Ok(true)
    }
    pub fn create_state(&self, block: &ContentRef) -> Option<CargoStateRef> {
        self.definitions
            .get(&block.object_id())
            .map(|definition| definition.borrow().create_state())
    }
    pub fn accept_item(&self, base: &Block, building: &Building) -> Option<bool> {
        match &*self.definitions.get(&building.block.object_id())?.borrow() {
            CargoDefinition::Loader(config) => Some(config.accept_item(base, building)),
            CargoDefinition::UnloadPoint(_) => None,
        }
    }
    pub fn accept_stack(&self, base: &Block, building: &Building, amount: i32) -> Option<i32> {
        match &*self.definitions.get(&building.block.object_id())?.borrow() {
            CargoDefinition::UnloadPoint(config) => {
                Some(config.accept_stack(base, building, amount))
            }
            CargoDefinition::Loader(_) => None,
        }
    }
    pub fn outputs_items(&self, base: &Block) -> Option<bool> {
        match &*self
            .definitions
            .get(&base.reference().object_id())?
            .borrow()
        {
            CargoDefinition::Loader(config) => Some(config.outputs_items()),
            CargoDefinition::UnloadPoint(config) => Some(base.has_items),
        }
    }
    pub fn configure_ref(&self, reference: &BuildingRef, item: Option<ContentId>) {
        let body = self.state_ref(reference);
        let mut body = body.borrow_mut();
        let CargoState::UnloadPoint(state) = &mut *body else {
            unreachable!("item configuration belongs to UnitCargoUnloadPoint");
        };
        state.configure(item);
    }
    /// UnitCargoLoader.unitTetherBlockSpawned dispatches the current tile's
    /// UnitTetherBlock. Both original implementors share this generated RPC.
    pub fn unit_tether_block_spawned(
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        tile: Option<TilePosition>,
        id: EntityId,
    ) -> bool {
        Self::unit_tether_block_spawned_with_detached(world, frame, tile, id, None)
    }
    fn unit_tether_block_spawned_with_detached(
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        tile: Option<TilePosition>,
        id: EntityId,
        detached: Option<&Building>,
    ) -> bool {
        use crate::world::blocks::defense::runtime::{DefenseBlock, DefenseState};
        let Some(occupant) = tile
            .and_then(|tile| world.tile_at(tile))
            .and_then(|tile| tile.build.as_ref())
        else {
            return false;
        };
        // Resolve the current tile occupant; an updating detached receiver is
        // applicable only while that same object still occupies the tile.
        let building =
            if let Some(building) = detached.filter(|building| building.reference == *occupant) {
                building
            } else {
                &world.buildings[&occupant.id()]
            };
        let (reference, block, x, y) = (
            building.object_ref(),
            building.block.clone(),
            building.x,
            building.y,
        );
        let cargo = world
            .cargo
            .definitions
            .get(&block.object_id())
            .is_some_and(|definition| matches!(&*definition.borrow(), CargoDefinition::Loader(_)));
        let dummy = world
            .defense
            .blocks
            .get(&block.object_id())
            .is_some_and(|definition| {
                matches!(&*definition.borrow(), DefenseBlock::TargetDummy(_))
            });
        if !cargo && !dummy {
            return false;
        }
        // spawned() creates Fx.spawn before changing buildProgress/readUnitId.
        frame.emit_position_effect(
            world,
            "spawn",
            x,
            y,
            0.0,
            crate::arc::graphics::Color::WHITE,
        );
        let client = frame.services.net.client();
        if cargo {
            let body = world.cargo.state_ref(&reference);
            let mut body = body.borrow_mut();
            let CargoState::Loader(state) = &mut *body else {
                unreachable!("UnitCargoLoader owns UnitTransportSourceBuild");
            };
            state.spawned(id, client);
        } else if client {
            let DefenseState::TargetDummy(state) =
                world.defense.states.get_mut(&reference.id()).unwrap()
            else {
                unreachable!("TargetDummy owns TargetDummyBuild");
            };
            state.read_unit_id = id;
        }
        true
    }
    /// Generated Call order: local body, then packet construction and send.
    pub fn call_unit_tether_block_spawned(
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        tile: Option<TilePosition>,
        id: EntityId,
    ) -> io::Result<()> {
        Self::call_unit_tether_block_spawned_with_detached(world, frame, tile, id, None)
    }
    pub fn call_unit_tether_block_spawned_with_detached(
        world: &mut World,
        frame: &mut UnitFrameContext<'_, '_>,
        tile: Option<TilePosition>,
        id: EntityId,
        detached: Option<&Building>,
    ) -> io::Result<()> {
        use crate::net::{rpc::RpcPacket, rpc_schema::RpcId};
        if frame
            .services
            .net
            .invokes_locally(RpcId::UnitTetherBlockSpawned)
        {
            Self::unit_tether_block_spawned_with_detached(world, frame, tile, id, detached);
        }
        if frame.services.net.transmits(RpcId::UnitTetherBlockSpawned) {
            let packet = RpcPacket::new(RpcId::UnitTetherBlockSpawned, |out| {
                out.write_i32(tile.unwrap_or(-1))?;
                out.write_i32(id)
            })?;
            frame.services.net.send_rpc(&packet)?;
        }
        Ok(())
    }
    /// Building.updateConsumption and timeScale have already run in Groups.build order.
    pub fn update_tile_ref(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
    ) -> Result<(), CargoRuntimeError> {
        let body = world.cargo.state_ref(receiver);
        let loader = matches!(&*body.borrow(), CargoState::Loader(_));
        match loader {
            true => Self::update_loader(world, units, frame, receiver, &body, delta, None, None),
            false => {
                let mut access = UnitCombatAccess::new(units);
                Self::update_unload_point_ref(
                    world,
                    combat,
                    &mut access,
                    frame,
                    receiver,
                    &body,
                    delta,
                    None,
                    None,
                )
                .map_err(CargoRuntimeError::Network)
            }
        }
    }
    /// BuildPayload.updatePayload invokes the same Building update and subclass
    /// methods on the carried object, whose tile is the original empty tile.
    pub fn update_payload(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        building: &mut Building,
        body: &CargoStateRef,
        delta: f32,
        mut detached_unit: Option<&mut Unit>,
    ) -> Result<(), CargoRuntimeError> {
        use crate::world::consumers::{ConsumerContext, ConsumptionState};
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(building);
        consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
        consumption.should_consume = body.borrow().should_consume(building);
        if let Some(pass) = building.update_consumption(
            world.resolve_block(&building.block),
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        ) {
            pass.finish(
                world,
                combat,
                &mut UnitCombatAccess::new(units),
                frame,
                detached_unit.as_deref_mut(),
                Some(building),
            )
            .map_err(CargoRuntimeError::Network)?;
        }
        if building.enabled || !world.resolve_block(&building.block).no_update_disabled {
            let receiver = building.object_ref();
            let loader = matches!(
                &*world.cargo.definitions[&building.block.object_id()].borrow(),
                CargoDefinition::Loader(_)
            );
            match loader {
                true => Self::update_loader(
                    world,
                    units,
                    frame,
                    &receiver,
                    body,
                    delta,
                    detached_unit.as_deref(),
                    Some(building),
                ),
                false => Self::update_unload_point_ref(
                    world,
                    combat,
                    &mut UnitCombatAccess::new(units),
                    frame,
                    &receiver,
                    body,
                    delta,
                    detached_unit,
                    Some(building),
                )
                .map_err(CargoRuntimeError::Network),
            }
        } else {
            Ok(())
        }
    }
    fn update_loader(
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        body: &CargoStateRef,
        delta: f32,
        detached_unit: Option<&Unit>,
        detached_building: Option<&Building>,
    ) -> Result<(), CargoRuntimeError> {
        let access = UnitCombatAccess::new(units);
        let building = resolve_building(world, &access, receiver, detached_unit, detached_building);
        let definition = world.cargo.definitions[&building.block.object_id()].borrow();
        let CargoDefinition::Loader(config) = &*definition else {
            unreachable!("loader dispatch uses UnitCargoLoader");
        };
        let unit_type = config.unit_type;
        let ready = {
            let mut body = body.borrow_mut();
            let CargoState::Loader(state) = &mut *body else {
                unreachable!("loader owns UnitTransportSourceBuild");
            };
            state.update_reference(
                world,
                access.world,
                frame.services.net.client(),
                detached_unit,
            );
            let can_create =
                access
                    .world
                    .can_create_payload_unit(frame.state, building.team, unit_type);
            state.advance(config, building, can_create, delta)
        };
        let (team, x, y) = (building.team, building.x, building.y);
        drop(definition);
        drop(access);
        if ready && !frame.services.net.client() {
            let mut created = units
                .create_detached(unit_type, team, &frame.state.rules, world)
                .map_err(CargoRuntimeError::Network)?;
            if created.unit.entity_kind == UnitEntityKind::BuildingTetherPayload {
                created.unit.tether_building = Some(receiver.clone());
            }
            created.unit.x = x;
            created.unit.y = y;
            created.unit.rotation = 90.0;
            {
                // Source assigns the parent's unit field before Unit.add hooks.
                let mut body = body.borrow_mut();
                let CargoState::Loader(state) = &mut *body else {
                    unreachable!("loader owns UnitTransportSourceBuild");
                };
                state.unit = Some(created.unit.unit_ref());
            }
            units
                .add_detached(created, &mut UnitCreateContext { world, frame })
                .map_err(CargoRuntimeError::Network)?;
            let unit_id = {
                let body = body.borrow();
                let CargoState::Loader(state) = &*body else {
                    unreachable!("loader owns UnitTransportSourceBuild");
                };
                state.unit.as_ref().unwrap().current_id()
            };
            let access = UnitCombatAccess::new(units);
            let tile =
                resolve_building(world, &access, receiver, detached_unit, detached_building).tile;
            Self::call_unit_tether_block_spawned_with_detached(
                world,
                frame,
                Some(tile),
                unit_id,
                detached_building,
            )
            .map_err(CargoRuntimeError::Network)?;
        }
        Ok(())
    }
    /// Retains the original subclass body across synchronous dump callbacks.
    /// Payload/retired callers supply the same handle held in their owning bundle.
    pub fn update_unload_point_ref(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        body: &CargoStateRef,
        delta: f32,
        mut detached_unit: Option<&mut Unit>,
        mut detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        {
            let building = resolve_building(
                world,
                access,
                receiver,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            let definition = world.cargo.definitions[&building.block.object_id()].borrow();
            let CargoDefinition::UnloadPoint(config) = &*definition else {
                unreachable!("unload point dispatch uses UnitCargoUnloadPoint");
            };
            let mut body = body.borrow_mut();
            let CargoState::UnloadPoint(state) = &mut *body else {
                unreachable!("unload point owns UnitCargoUnloadPointBuild");
            };
            state.before_dump(world.resolve_block(&building.block), building);
        }
        // The one BuildingComp dump implementation preserves canDump, item
        // iteration, cdump and re-resolution of the receiver after each callback.
        let dumped = transfer_refs::dump_accumulate_ref(
            world,
            combat,
            access,
            frame,
            receiver,
            None,
            delta,
            detached_unit.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        let building = resolve_building(
            world,
            access,
            receiver,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let definition = world.cargo.definitions[&building.block.object_id()].borrow();
        let CargoDefinition::UnloadPoint(config) = &*definition else {
            unreachable!("unload point dispatch uses UnitCargoUnloadPoint");
        };
        let mut body = body.borrow_mut();
        let CargoState::UnloadPoint(state) = &mut *body else {
            unreachable!("unload point owns UnitCargoUnloadPointBuild");
        };
        state.after_dump(
            config,
            world.resolve_block(&building.block),
            building,
            dumped,
            delta,
        );
        Ok(())
    }
}
