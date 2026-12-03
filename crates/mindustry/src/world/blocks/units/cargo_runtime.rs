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
    entities::{
        CombatWorld, Unit, UnitCombatAccess, unit_creation::UnitCreateContext,
        unit_world::UnitWorld,
    },
    type_::UnitEntityKind,
    world::{
        Block, Building, BuildingRef,
        blocks::{defense::block_unit_world::resolve_building, distribution::transfer_refs},
    },
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fmt,
    io::{self, Read, Write},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub enum CargoDefinition {
    Loader(UnitCargoLoader),
    UnloadPoint(UnitCargoUnloadPoint),
}
impl CargoDefinition {
    pub fn block(&self) -> &Block {
        match self {
            Self::Loader(config) => &config.block,
            Self::UnloadPoint(config) => &config.block,
        }
    }
    pub fn block_mut(&mut self) -> &mut Block {
        match self {
            Self::Loader(config) => &mut config.block,
            Self::UnloadPoint(config) => &mut config.block,
        }
    }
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

#[derive(Clone, Debug)]
pub struct CargoSpawnEffect {
    pub x: f32,
    pub y: f32,
}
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
    pub definitions: BTreeMap<ContentId, CargoDefinition>,
    pub states: BTreeMap<EntityId, CargoStateRef>,
    pub spawn_effects: Vec<CargoSpawnEffect>,
}
impl CargoRuntime {
    pub fn create_state(&self, block: ContentId) -> Option<CargoStateRef> {
        self.definitions
            .get(&block)
            .map(CargoDefinition::create_state)
    }
    pub fn accept_item(&self, building: &Building) -> Option<bool> {
        match self.definitions.get(&building.block)? {
            CargoDefinition::Loader(config) => Some(config.accept_item(building)),
            CargoDefinition::UnloadPoint(_) => None,
        }
    }
    pub fn accept_stack(&self, building: &Building, amount: i32) -> Option<i32> {
        match self.definitions.get(&building.block)? {
            CargoDefinition::UnloadPoint(config) => Some(config.accept_stack(building, amount)),
            CargoDefinition::Loader(_) => None,
        }
    }
    pub fn outputs_items(&self, block: ContentId) -> Option<bool> {
        match self.definitions.get(&block)? {
            CargoDefinition::Loader(config) => Some(config.outputs_items()),
            CargoDefinition::UnloadPoint(config) => Some(config.block.has_items),
        }
    }
    pub fn configure(&mut self, id: EntityId, item: Option<ContentId>) {
        let mut body = self.states[&id].borrow_mut();
        let CargoState::UnloadPoint(state) = &mut *body else {
            unreachable!("item configuration belongs to UnitCargoUnloadPoint");
        };
        state.configure(item);
    }
    /// Original remote body: only UnitTransportSourceBuild implements UnitTetherBlock.
    pub fn unit_tether_block_spawned(
        world: &mut World,
        network_client: bool,
        tile: Option<TilePosition>,
        id: EntityId,
    ) -> bool {
        let Some(building) = tile.and_then(|tile| world.build_at(tile)) else {
            return false;
        };
        let (building_id, x, y) = (building.id, building.x, building.y);
        let Some(body) = world.cargo.states.get(&building_id) else {
            return false;
        };
        let mut body = body.borrow_mut();
        let CargoState::Loader(state) = &mut *body else {
            return false;
        };
        state.spawned(id, network_client);
        drop(body);
        world.cargo.spawn_effects.push(CargoSpawnEffect { x, y });
        true
    }
    /// Building.updateConsumption and timeScale have already run in Groups.build order.
    pub fn update_tile(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        delta: f32,
    ) -> Result<(), CargoRuntimeError> {
        let receiver = world.buildings[&id].object_ref();
        let body = Rc::clone(&world.cargo.states[&id]);
        match world.cargo.definitions[&world.buildings[&id].block] {
            CargoDefinition::Loader(_) => {
                Self::update_loader(world, units, frame, &receiver, &body, delta)
            }
            CargoDefinition::UnloadPoint(_) => {
                let mut access = UnitCombatAccess::new(units);
                Self::update_unload_point_ref(
                    world,
                    combat,
                    &mut access,
                    frame,
                    &receiver,
                    &body,
                    delta,
                    None,
                    None,
                )
                .map_err(CargoRuntimeError::Network)
            }
        }
    }
    fn update_loader(
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        body: &CargoStateRef,
        delta: f32,
    ) -> Result<(), CargoRuntimeError> {
        let building = world.resolve_building_ref(units, receiver, None);
        let CargoDefinition::Loader(config) = &world.cargo.definitions[&building.block] else {
            unreachable!("loader dispatch uses UnitCargoLoader");
        };
        let unit_type = config.unit_type;
        let ready = {
            let mut body = body.borrow_mut();
            let CargoState::Loader(state) = &mut *body else {
                unreachable!("loader owns UnitTransportSourceBuild");
            };
            state.update_reference(world, units, frame.services.net.client());
            let can_create = units.can_create_payload_unit(frame.state, building.team, unit_type);
            state.advance(config, building, can_create, delta)
        };
        let (team, x, y) = (building.team, building.x, building.y);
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
            let tile = world.resolve_building_ref(units, receiver, None).tile;
            crate::net::call::unit_tether_block_spawned(
                frame.services.net,
                Some(tile),
                unit_id,
                || {
                    Self::unit_tether_block_spawned(world, false, Some(tile), unit_id);
                    Ok(())
                },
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
            let CargoDefinition::UnloadPoint(config) = &world.cargo.definitions[&building.block]
            else {
                unreachable!("unload point dispatch uses UnitCargoUnloadPoint");
            };
            let mut body = body.borrow_mut();
            let CargoState::UnloadPoint(state) = &mut *body else {
                unreachable!("unload point owns UnitCargoUnloadPointBuild");
            };
            state.before_dump(config, building);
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
        let CargoDefinition::UnloadPoint(config) = &world.cargo.definitions[&building.block] else {
            unreachable!("unload point dispatch uses UnitCargoUnloadPoint");
        };
        let mut body = body.borrow_mut();
        let CargoState::UnloadPoint(state) = &mut *body else {
            unreachable!("unload point owns UnitCargoUnloadPointBuild");
        };
        state.after_dump(config, building, dumped, delta);
        Ok(())
    }
}
