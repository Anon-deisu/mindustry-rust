// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Runtime ownership and dispatch for the translated distribution subclasses.

use super::{BufferedItemBridge, BufferedItemBridgeBuild, ItemBridge, ItemBridgeBuild};
use super::{
    Conveyor, ConveyorActivity, ConveyorBuild, ConveyorWorld, Duct, DuctBuild, DuctJunction,
    DuctJunctionBuild, DuctRouter, DuctRouterBuild, ItemWorld, Junction, JunctionBuild,
    OverflowDuct, OverflowDuctBuild, OverflowGate, OverflowGateBuild, Router, RouterBuild,
    RouterControl, Sorter, SorterBuild, TransportKind,
};
use super::{DirectionBridgeBuild, DirectionLiquidBridge, DuctBridge, DuctBridgeBuild};
use super::{DirectionalUnloader, DirectionalUnloaderBuild};
use super::{StackRouter, StackRouterBuild};
use crate::world::blocks::liquid::LiquidBridge;
use crate::world::blocks::storage::{Unloader, UnloaderBuild};
use crate::world::blocks::{
    liquid::{
        Conduit, ConduitBuild, LiquidJunctionBuild, LiquidRouter, LiquidRouterBuild, LiquidWorld,
    },
    power::{
        Battery, ConsumeGenerator, ConsumeGeneratorBuild, GeneratorBuild, PowerDiode,
        PowerEnvironment, PowerEvent, PowerGraph, PowerNode, PowerWorld, SolarGenerator,
        ThermalGenerator, ThermalGeneratorBuild,
    },
    production::runtime::ProductionRuntime,
    storage::{CoreBlock, CoreBuild, StorageBlock},
};
use crate::{
    ContentId, TeamId, TilePosition,
    core::World,
    world::{Block, Building, edges, meta::BlockGroup},
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};

#[derive(Debug, Clone)]
pub enum LogisticsBlock {
    DuctBridge(DuctBridge),
    DirectionLiquidBridge(DirectionLiquidBridge),
    ItemBridge(ItemBridge),
    BufferedItemBridge(BufferedItemBridge),
    LiquidBridge(LiquidBridge),
    Conveyor(Conveyor),
    ArmoredConveyor(Conveyor),
    Router(Router),
    Junction(Junction),
    OverflowGate(OverflowGate),
    Sorter(Sorter),
    Conduit(Conduit),
    ArmoredConduit(Conduit),
    LiquidRouter(LiquidRouter),
    LiquidJunction,
    Storage(StorageBlock),
    Core(CoreBlock),
    PowerNode(PowerNode),
    PowerDiode(PowerDiode),
    Battery(Battery),
    SolarGenerator(SolarGenerator),
    ThermalGenerator(ThermalGenerator),
    ConsumeGenerator(ConsumeGenerator),
    Duct(Duct),
    DuctJunction(DuctJunction),
    DuctRouter(DuctRouter),
    StackRouter(StackRouter),
    OverflowDuct(OverflowDuct),
    Unloader(Unloader),
    DirectionalUnloader(DirectionalUnloader),
}

#[derive(Debug, Clone)]
pub enum LogisticsState {
    DuctBridge(DuctBridgeBuild),
    DirectionLiquidBridge(DirectionBridgeBuild),
    ItemBridge(ItemBridgeBuild),
    BufferedItemBridge(BufferedItemBridgeBuild),
    LiquidBridge(ItemBridgeBuild),
    Conveyor(ConveyorBuild),
    Router(RouterBuild),
    Junction(JunctionBuild),
    OverflowGate,
    Sorter(SorterBuild),
    Conduit(ConduitBuild),
    LiquidRouter,
    LiquidJunction,
    Storage { linked_core: Option<TilePosition> },
    Core(CoreBuild),
    PowerNode,
    PowerDiode,
    Battery,
    SolarGenerator(GeneratorBuild),
    ThermalGenerator(ThermalGeneratorBuild),
    ConsumeGenerator(ConsumeGeneratorBuild),
    Duct(DuctBuild),
    DuctJunction(DuctJunctionBuild),
    DuctRouter(DuctRouterBuild),
    StackRouter(StackRouterBuild),
    OverflowDuct(OverflowDuctBuild),
    Unloader(UnloaderBuild),
    DirectionalUnloader(DirectionalUnloaderBuild),
}

#[derive(Debug, Clone, Copy)]
pub enum LiquidEvent {
    PuddleDeposit {
        source: TilePosition,
        destination: TilePosition,
        liquid: ContentId,
        amount: f32,
    },
    Contact {
        source: TilePosition,
        destination: TilePosition,
        liquid: ContentId,
        other: ContentId,
    },
}

#[derive(Debug, Default)]
pub struct LogisticsRuntime {
    pub definitions: BTreeMap<ContentId, LogisticsBlock>,
    pub states: BTreeMap<TilePosition, LogisticsState>,
    pub router_controls: BTreeMap<TilePosition, RouterControl>,
    pub graphs: BTreeMap<i32, PowerGraph>,
    pub power_production: BTreeMap<TilePosition, f32>,
    pub cheating_teams: BTreeSet<TeamId>,
    pub liquid_events: Vec<LiquidEvent>,
    /// Legacy overflow gates discarded their former buffered inventory on read.
    pub clear_items_after_read: BTreeSet<TilePosition>,
    pub core_incinerates: bool,
    pub core_build_config: bool,
    pub editor: bool,
    pub power_environment: PowerEnvironment,
    pub power_events: Vec<PowerEvent>,
    pub pending_power_autolinks: BTreeSet<TilePosition>,
    pub core_spawn_events: Vec<crate::world::blocks::storage::core_block::CoreSpawnEvent>,
    pub allow_core_unloaders: bool,
    pub item_taken_events: Vec<(TilePosition, ContentId)>,
}

impl LogisticsRuntime {
    pub fn create_payload_state(&self, block: &Block, item_count: usize) -> Option<LogisticsState> {
        let definition = self.definitions.get(&block.id)?;
        let mut state = definition.state(item_count);
        if let LogisticsState::Core(core) = &mut state {
            core.storage_capacity = block.item_capacity;
        }
        Some(state)
    }
    pub fn remap_item_ids(
        &mut self,
        position: TilePosition,
        map: impl FnMut(ContentId) -> Option<ContentId>,
    ) {
        let Some(state) = self.states.get_mut(&position) else {
            return;
        };
        state.remap_item_ids(map);
    }
    pub fn read_state<R: Read>(
        &mut self,
        position: TilePosition,
        block: ContentId,
        input: &mut R,
        revision: i8,
    ) -> io::Result<bool> {
        if !self.definitions.contains_key(&block) {
            return Ok(false);
        }
        let state = self.states.get_mut(&position).unwrap();
        state.read_saved(input, revision as u8)?;
        if matches!(state, LogisticsState::OverflowGate) {
            self.clear_items_after_read.insert(position);
        }
        Ok(true)
    }

    pub fn write_state<W: Write>(
        &self,
        position: TilePosition,
        output: &mut W,
    ) -> io::Result<Option<u8>> {
        let Some(state) = self.states.get(&position) else {
            return Ok(None);
        };
        let revision = state.write_saved(output)?;
        Ok(Some(revision))
    }
}

impl LogisticsBlock {
    /// Constructor defaults, applied before content-specific overrides.
    pub fn apply(&self, block: &mut Block) {
        match self {
            Self::DuctBridge(config) => config.apply(block),
            Self::DirectionLiquidBridge(config) => config.apply(block),
            Self::ItemBridge(config) => config.apply(block),
            Self::BufferedItemBridge(config) => config.apply(block),
            Self::LiquidBridge(config) => config.apply(block),
            Self::Unloader(config) => config.apply(block),
            Self::DirectionalUnloader(config) => config.apply(block),
            Self::Conveyor(_) | Self::ArmoredConveyor(_) => {
                block.rotate = true;
                block.update = true;
                block.group = BlockGroup::Transportation;
                block.has_items = true;
                block.item_capacity = 3;
                block.priority = -1.0;
                block.conveyor_placement = true;
                block.under_bullets = true;
                block.unloadable = false;
                block.no_update_disabled = false;
                if matches!(self, Self::ArmoredConveyor(_)) {
                    block.no_side_blend = true;
                }
            }
            Self::Router(_) => {
                block.solid = false;
                block.under_bullets = true;
                block.update = true;
                block.has_items = true;
                block.item_capacity = 1;
                block.group = BlockGroup::Transportation;
                block.unloadable = false;
                block.no_update_disabled = true;
                block.draw_cached = true;
                block.draw_dynamic = false;
            }
            Self::Junction(_) => {
                block.update = true;
                block.solid = false;
                block.under_bullets = true;
                block.group = BlockGroup::Transportation;
                block.unloadable = false;
                block.no_update_disabled = true;
                block.draw_cached = true;
                block.draw_dynamic = false;
            }
            Self::OverflowGate(_) => {
                block.has_items = true;
                block.under_bullets = true;
                block.update = false;
                block.destructible = true;
                block.group = BlockGroup::Transportation;
                block.instant_transfer = true;
                block.unloadable = false;
                block.can_overdrive = false;
                block.item_capacity = 0;
                block.draw_cached = true;
                block.draw_dynamic = false;
            }
            Self::Sorter(_) => {
                block.update = false;
                block.destructible = true;
                block.under_bullets = true;
                block.instant_transfer = true;
                block.group = BlockGroup::Transportation;
                block.configurable = true;
                block.unloadable = false;
                block.save_config = true;
                block.clear_on_double_tap = true;
                block.draw_cached = true;
                block.draw_dynamic = false;
            }
            Self::Conduit(_)
            | Self::ArmoredConduit(_)
            | Self::LiquidRouter(_)
            | Self::LiquidJunction => {
                block.update = true;
                block.solid = true;
                block.has_liquids = true;
                block.group = BlockGroup::Liquids;
                block.outputs_liquid = true;
                block.env_enabled |= 2 | 4;
                match self {
                    Self::Conduit(_) | Self::ArmoredConduit(_) => {
                        block.rotate = true;
                        block.solid = false;
                        block.floating = true;
                        block.under_bullets = true;
                        block.conveyor_placement = true;
                        block.no_update_disabled = true;
                        block.can_overdrive = false;
                        block.priority = -1.0;
                        block.draw_cached = true;
                        block.timers += 1;
                    }
                    Self::LiquidRouter(_) => {
                        block.no_update_disabled = true;
                        block.can_overdrive = false;
                        block.floating = true;
                    }
                    Self::LiquidJunction => {
                        block.floating = true;
                        block.destructible = true;
                        block.update = false;
                        block.draw_cached = true;
                        block.draw_dynamic = false;
                    }
                    _ => unreachable!(),
                }
            }
            Self::Storage(config) => {
                config.apply(block);
            }
            Self::Core(config) => config.apply(block),
            Self::PowerNode(config) => config.apply(block),
            Self::PowerDiode(config) => config.apply(block),
            Self::Battery(config) => config.apply(block),
            Self::SolarGenerator(config) => config.apply(block),
            Self::ThermalGenerator(config) => config.apply(block),
            Self::ConsumeGenerator(config) => config.apply(block),
            Self::Duct(config) => config.apply(block),
            Self::DuctJunction(config) => config.apply(block),
            Self::DuctRouter(config) => config.apply(block),
            Self::StackRouter(config) => config.apply(block),
            Self::OverflowDuct(config) => config.apply(block),
        }
    }

    pub fn state(&self, item_count: usize) -> LogisticsState {
        match self {
            Self::DuctBridge(_) => LogisticsState::DuctBridge(DuctBridgeBuild::default()),
            Self::DirectionLiquidBridge(_) => {
                LogisticsState::DirectionLiquidBridge(DirectionBridgeBuild::default())
            }
            Self::ItemBridge(_) => LogisticsState::ItemBridge(ItemBridgeBuild::default()),
            Self::LiquidBridge(_) => LogisticsState::LiquidBridge(ItemBridgeBuild::default()),
            Self::BufferedItemBridge(config) => {
                LogisticsState::BufferedItemBridge(BufferedItemBridgeBuild::new(config))
            }
            Self::Unloader(_) => LogisticsState::Unloader(UnloaderBuild::default()),
            Self::DirectionalUnloader(_) => {
                LogisticsState::DirectionalUnloader(DirectionalUnloaderBuild::default())
            }
            Self::Duct(_) => LogisticsState::Duct(DuctBuild::default()),
            Self::DuctJunction(_) => LogisticsState::DuctJunction(DuctJunctionBuild::default()),
            Self::DuctRouter(_) => LogisticsState::DuctRouter(DuctRouterBuild::default()),
            Self::StackRouter(_) => LogisticsState::StackRouter(StackRouterBuild::default()),
            Self::OverflowDuct(_) => LogisticsState::OverflowDuct(OverflowDuctBuild::default()),
            Self::Conveyor(_) | Self::ArmoredConveyor(_) => {
                LogisticsState::Conveyor(ConveyorBuild::default())
            }
            Self::Router(_) => LogisticsState::Router(RouterBuild::new(item_count)),
            Self::Junction(config) => LogisticsState::Junction(JunctionBuild::new(config)),
            Self::OverflowGate(_) => LogisticsState::OverflowGate,
            Self::Sorter(_) => LogisticsState::Sorter(SorterBuild::default()),
            Self::Conduit(_) | Self::ArmoredConduit(_) => {
                LogisticsState::Conduit(ConduitBuild::default())
            }
            Self::LiquidRouter(_) => LogisticsState::LiquidRouter,
            Self::LiquidJunction => LogisticsState::LiquidJunction,
            Self::Storage(_) => LogisticsState::Storage { linked_core: None },
            Self::Core(_) => LogisticsState::Core(CoreBuild::new(0)),
            Self::PowerNode(_) => LogisticsState::PowerNode,
            Self::PowerDiode(_) => LogisticsState::PowerDiode,
            Self::Battery(_) => LogisticsState::Battery,
            Self::SolarGenerator(_) => LogisticsState::SolarGenerator(GeneratorBuild::default()),
            Self::ThermalGenerator(_) => {
                LogisticsState::ThermalGenerator(ThermalGeneratorBuild::default())
            }
            Self::ConsumeGenerator(_) => {
                LogisticsState::ConsumeGenerator(ConsumeGeneratorBuild::default())
            }
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        match self {
            Self::DuctBridge(config) => config.bridge.init(block),
            Self::DirectionLiquidBridge(config) => config.bridge.init(block),
            Self::ItemBridge(config) => config.init(block),
            Self::BufferedItemBridge(config) => config.bridge.init(block),
            Self::LiquidBridge(config) => config.bridge.init(block),
            Self::PowerNode(config) => config.init(block),
            Self::Battery(config) => config.init(),
            Self::ThermalGenerator(config) => config.init(block),
            Self::ConsumeGenerator(config) => config.init(block),
            Self::DuctJunction(config) => config.init(block),
            _ => {}
        }
    }
}

impl World {
    pub fn finish_logistics_read(&mut self, position: TilePosition) {
        if matches!(
            self.logistics.states.get(&position),
            Some(LogisticsState::Duct(_))
        ) {
            let current = self
                .build_at(position)
                .unwrap()
                .items
                .as_ref()
                .unwrap()
                .first();
            let Some(LogisticsState::Duct(state)) = self.logistics.states.get_mut(&position) else {
                unreachable!()
            };
            state.current = current;
        }
        if self.logistics.clear_items_after_read.remove(&position) {
            self.build_at_mut(position)
                .unwrap()
                .items
                .as_mut()
                .unwrap()
                .clear();
        }
    }
    pub fn register_logistics_block(&mut self, id: ContentId, mut definition: LogisticsBlock) {
        definition.apply(&mut self.blocks[id as usize]);
        definition.init(&mut self.blocks[id as usize]);
        self.logistics.definitions.insert(id, definition);
    }

    pub fn logistics_created(&mut self, position: TilePosition) {
        let b = self.build_at(position).unwrap();
        let id = b.block;
        let has_power = b.power.is_some();
        if let Some(definition) = self.logistics.definitions.get(&id) {
            let mut state = definition.state(self.item_count);
            if let LogisticsState::Core(core) = &mut state {
                core.storage_capacity = self.block(id).item_capacity;
            }
            self.logistics.states.insert(position, state);
        }
        if has_power {
            let mut graph = PowerGraph::new();
            graph.add(self, position);
            graph.check_add();
            self.logistics.graphs.insert(graph.id(), graph);
            self.logistics.power_production.insert(position, 0.0);
            if !self.is_generating() {
                self.logistics.pending_power_autolinks.insert(position);
            }
        }
    }

    pub fn logistics_removed(&mut self, position: TilePosition) {
        let core_team = if matches!(
            self.logistics.states.get(&position),
            Some(LogisticsState::Core(_))
        ) {
            let team = self.build_at(position).unwrap().team;
            self.detach_core_storage(position);
            Some(team)
        } else {
            None
        };
        if let Some(power) = self.build_at(position).unwrap().power.as_ref() {
            let id = power.graph;
            if let Some(mut graph) = self.logistics.graphs.remove(&id) {
                for branch in graph.remove(self, position, 1.0) {
                    self.logistics.graphs.insert(branch.id(), branch);
                }
            }
        }
        self.logistics.states.remove(&position);
        self.logistics.router_controls.remove(&position);
        self.logistics.power_production.remove(&position);
        self.logistics.pending_power_autolinks.remove(&position);
        if let Some(team) = core_team {
            for core in self.team_core_positions(team) {
                self.update_core_network(core);
            }
        }
    }

    pub fn logistics_proximity_changed(&mut self, position: TilePosition) {
        if let Some(mut state) = self.logistics.states.get(&position).cloned() {
            match &mut state {
                LogisticsState::Unloader(state) => {
                    let LogisticsBlock::Unloader(config) =
                        &self.logistics.definitions[&self.build_at(position).unwrap().block]
                    else {
                        unreachable!()
                    };
                    state.on_proximity_update(config, self, position);
                }
                LogisticsState::Duct(state) => {
                    let bits = crate::world::blocks::autotiler::build_blending(
                        self,
                        position,
                        self.build_at(position).unwrap().rotation,
                    );
                    state.on_proximity_update(self, position, bits);
                }
                LogisticsState::Conveyor(state) => {
                    let bits = crate::world::blocks::autotiler::build_blending(
                        self,
                        position,
                        self.build_at(position).unwrap().rotation,
                    );
                    state.on_proximity_update(self, position, bits);
                }
                LogisticsState::Conduit(state) => {
                    let bits = crate::world::blocks::autotiler::build_blending(
                        self,
                        position,
                        self.build_at(position).unwrap().rotation,
                    );
                    state.on_proximity_update(self, position, bits);
                }
                LogisticsState::ThermalGenerator(state) => {
                    let LogisticsBlock::ThermalGenerator(config) =
                        &self.logistics.definitions[&self.build_at(position).unwrap().block]
                    else {
                        unreachable!()
                    };
                    state.sum = self.power_attribute_sum(position, config.attribute);
                }
                _ => {}
            }
            self.logistics.states.insert(position, state);
        }
        if matches!(
            self.logistics.states.get(&position),
            Some(LogisticsState::Core(_))
        ) {
            self.update_core_network(position);
        }
        if self.build_at(position).unwrap().power.is_some() {
            for next in PowerWorld::power_connections(self, position) {
                let first = self
                    .build_at(position)
                    .unwrap()
                    .power
                    .as_ref()
                    .unwrap()
                    .graph;
                let second = self.build_at(next).unwrap().power.as_ref().unwrap().graph;
                if first == second {
                    continue;
                }
                let mut a = self.logistics.graphs.remove(&first).unwrap();
                let mut b = self.logistics.graphs.remove(&second).unwrap();
                let survivor = a.merge(&mut b, self);
                let graph = if survivor == a.id() { a } else { b };
                self.logistics.graphs.insert(survivor, graph);
            }
            if self.logistics.pending_power_autolinks.remove(&position) {
                self.auto_link_power(position);
            }
        }
    }

    pub fn update_logistics(&mut self, delta: f32) {
        self.update_power_graphs(delta);
        self.update_logistics_buildings(delta);
    }

    pub fn update_power_graphs(&mut self, delta: f32) {
        let graph_ids: Vec<_> = self.logistics.graphs.keys().copied().collect();
        for id in graph_ids {
            let mut graph = self.logistics.graphs.remove(&id).unwrap();
            if graph.updater_active {
                graph.update(self, delta);
            }
            self.logistics.graphs.insert(id, graph);
        }
    }

    pub fn update_logistics_buildings(&mut self, delta: f32) {
        let positions: Vec<_> = self
            .buildings
            .values()
            .filter(|b| self.logistics.states.contains_key(&b.tile))
            .map(|b| b.tile)
            .collect();
        for position in positions {
            self.update_logistics_building(position, delta);
        }
    }

    pub fn update_logistics_building(&mut self, position: TilePosition, delta: f32) {
        if !self
            .logistics
            .definitions
            .contains_key(&self.build_at(position).unwrap().block)
        {
            return;
        }
        let b = self.build_at(position).unwrap();
        let id = b.block;
        if b.sleeping || (!b.enabled && self.block(id).no_update_disabled) {
            return;
        }
        let config = self.logistics.definitions[&id].clone();
        // Canonical Building/inventory remains in World throughout recursive
        // transfer dispatch. Only the subclass's per-tick work state is local.
        let mut state = self.logistics.states[&position].clone();
        let mut explode = false;
        match (&config, &mut state) {
            (LogisticsBlock::DuctBridge(config), LogisticsState::DuctBridge(state)) => {
                state.update(config, self, position, delta)
            }
            (
                LogisticsBlock::DirectionLiquidBridge(config),
                LogisticsState::DirectionLiquidBridge(state),
            ) => config.update(state, self, position),
            (LogisticsBlock::ItemBridge(config), LogisticsState::ItemBridge(state)) => {
                state.update(config, self, position, delta)
            }
            (
                LogisticsBlock::BufferedItemBridge(config),
                LogisticsState::BufferedItemBridge(state),
            ) => state.update(config, self, position, delta),
            (LogisticsBlock::LiquidBridge(config), LogisticsState::LiquidBridge(state)) => {
                config.update(state, self, position, delta)
            }
            (LogisticsBlock::Unloader(config), LogisticsState::Unloader(state)) => {
                state.update(config, self, position, delta)
            }
            (
                LogisticsBlock::DirectionalUnloader(config),
                LogisticsState::DirectionalUnloader(state),
            ) => state.update(config, self, position, delta),
            (LogisticsBlock::Duct(config), LogisticsState::Duct(state)) => {
                state.update(config, self, position, delta)
            }
            (LogisticsBlock::DuctRouter(config), LogisticsState::DuctRouter(state)) => {
                state.update(config, self, position, delta)
            }
            (LogisticsBlock::StackRouter(config), LogisticsState::StackRouter(state)) => {
                state.update(config, self, position)
            }
            (LogisticsBlock::DuctJunction(config), LogisticsState::DuctJunction(state)) => {
                state.update(config, self, position, delta)
            }
            (LogisticsBlock::OverflowDuct(config), LogisticsState::OverflowDuct(state)) => {
                state.update(config, self, position, delta)
            }
            (
                LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config),
                LogisticsState::Conveyor(state),
            ) => {
                let activity = state.update(config, self, position, delta);
                if activity == ConveyorActivity::Sleep {
                    self.build_at_mut(position).unwrap().sleep(delta);
                } else {
                    self.build_at_mut(position).unwrap().no_sleep();
                }
            }
            (LogisticsBlock::Router(config), LogisticsState::Router(state)) => {
                let control = self.logistics.router_controls.get(&position).copied();
                state.update(config, self, position, delta, control);
            }
            (LogisticsBlock::Junction(config), LogisticsState::Junction(state)) => {
                let time = self.time;
                state.update(config, self, position, time)
            }
            (
                LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config),
                LogisticsState::Conduit(state),
            ) => {
                if state.update(config, self, position, delta) {
                    self.build_at_mut(position).unwrap().no_sleep();
                } else {
                    self.build_at_mut(position).unwrap().sleep(delta);
                }
            }
            (LogisticsBlock::LiquidRouter(_), LogisticsState::LiquidRouter) => {
                LiquidRouterBuild::update(self, position)
            }
            (LogisticsBlock::Core(_), LogisticsState::Core(state)) => {
                state.update(delta);
                self.blocks[id as usize].configurable = self.logistics.core_build_config;
            }
            (LogisticsBlock::SolarGenerator(config), LogisticsState::SolarGenerator(state)) => {
                config.update(
                    state,
                    self.build_at(position).unwrap().enabled,
                    &self.logistics.power_environment,
                )
            }
            (LogisticsBlock::ThermalGenerator(config), LogisticsState::ThermalGenerator(state)) => {
                self.update_thermal_generator(position, config, state, delta)
            }
            (LogisticsBlock::ConsumeGenerator(config), LogisticsState::ConsumeGenerator(state)) => {
                explode = self.update_consume_generator(position, config, state, delta)
            }
            (LogisticsBlock::PowerDiode(_), LogisticsState::PowerDiode) => {
                PowerDiode::update(self, position);
            }
            _ => {}
        }
        self.logistics.states.insert(position, state);
        if explode {
            let b = self.build_at_mut(position).unwrap();
            b.dead = true;
            let id = b.id;
            self.remove_building(id);
        }
    }

    pub fn transfer_liquid(
        &mut self,
        source: TilePosition,
        destination: TilePosition,
        liquid: ContentId,
        amount: f32,
    ) -> f32 {
        let next = self.build_at(destination).unwrap();
        let flow = (self.block(next.block).liquid_capacity
            - next.liquids.as_ref().unwrap().get(liquid))
        .min(amount);
        if LiquidWorld::accept_liquid(self, destination, source, liquid) {
            if !ProductionRuntime::handle_incineration(self, destination, true) {
                self.build_at_mut(destination)
                    .unwrap()
                    .handle_liquid(liquid, flow);
            }
            self.build_at_mut(destination).unwrap().no_sleep();
            self.build_at_mut(source)
                .unwrap()
                .liquids
                .as_mut()
                .unwrap()
                .remove(liquid, flow);
            flow
        } else {
            0.0
        }
    }

    pub fn move_liquid(
        &mut self,
        source: TilePosition,
        destination: TilePosition,
        liquid: ContentId,
    ) -> f32 {
        let destination = LiquidWorld::liquid_destination(self, destination, source, liquid);
        let a = self.build_at(source).unwrap();
        let b = self.build_at(destination).unwrap();
        let ab = self.block(a.block);
        let bb = self.block(b.block);
        let amount = a.liquids.as_ref().unwrap().get(liquid);
        if b.team == a.team && bb.has_liquids && amount > 0.0 {
            let other_fraction = b.liquids.as_ref().unwrap().get(liquid) / bb.liquid_capacity;
            let fraction = amount / ab.liquid_capacity * ab.liquid_pressure;
            let flow = ((fraction - other_fraction).clamp(0.0, 1.0) * ab.liquid_capacity)
                .min(amount)
                .min(bb.liquid_capacity - b.liquids.as_ref().unwrap().get(liquid));
            if flow > 0.0
                && other_fraction <= fraction
                && LiquidWorld::accept_liquid(self, destination, source, liquid)
            {
                if !ProductionRuntime::handle_incineration(self, destination, true) {
                    self.build_at_mut(destination)
                        .unwrap()
                        .handle_liquid(liquid, flow);
                }
                self.build_at_mut(destination).unwrap().no_sleep();
                self.build_at_mut(source)
                    .unwrap()
                    .liquids
                    .as_mut()
                    .unwrap()
                    .remove(liquid, flow);
                return flow;
            } else if !bb.consumes_liquid(liquid)
                && b.liquids.as_ref().unwrap().current_amount() / bb.liquid_capacity > 0.1
                && fraction > 0.1
            {
                let other = b.liquids.as_ref().unwrap().current();
                self.logistics.liquid_events.push(LiquidEvent::Contact {
                    source,
                    destination,
                    liquid,
                    other,
                });
            }
        }
        0.0
    }
}

impl World {
    pub fn team_core_positions(&self, team: TeamId) -> Vec<TilePosition> {
        self.buildings
            .values()
            .filter(|building| {
                building.team == team
                    && matches!(
                        self.logistics.states.get(&building.tile),
                        Some(LogisticsState::Core(_))
                    )
            })
            .map(|building| building.tile)
            .collect()
    }

    fn core_owns_storage(&self, core: TilePosition, storage: TilePosition) -> bool {
        let Some(LogisticsState::Storage { linked_core }) = self.logistics.states.get(&storage)
        else {
            return false;
        };
        let LogisticsBlock::Storage(config) =
            &self.logistics.definitions[&self.build_at(storage).unwrap().block]
        else {
            unreachable!()
        };
        config.core_merge && (linked_core.is_none() || *linked_core == Some(core))
    }

    pub fn update_core_network(&mut self, position: TilePosition) {
        let team = self.build_at(position).unwrap().team;
        let cores = self.team_core_positions(team);
        for &other in &cores {
            if other != position {
                let shared = self
                    .build_at(other)
                    .unwrap()
                    .items
                    .as_ref()
                    .unwrap()
                    .share();
                self.build_at_mut(position).unwrap().items = Some(shared);
            }
        }
        let building = self.build_at(position).unwrap();
        let mut capacity = self.block(building.block).item_capacity;
        let owned: Vec<_> = building
            .proximity
            .iter()
            .copied()
            .filter(|&other| self.core_owns_storage(position, other))
            .collect();
        let mut network = building.items.as_ref().unwrap().share();
        for storage in owned {
            let other = self.build_at(storage).unwrap();
            capacity += self.block(other.block).item_capacity;
            if let Some(items) = &other.items {
                if !network.ptr_eq(items) && !self.is_generating() {
                    network.add_module(items);
                }
            }
            self.build_at_mut(storage).unwrap().items = Some(network.share());
            let Some(LogisticsState::Storage { linked_core }) =
                self.logistics.states.get_mut(&storage)
            else {
                unreachable!()
            };
            *linked_core = Some(position);
        }
        for &other in &cores {
            if other == position {
                continue;
            }
            let building = self.build_at(other).unwrap();
            capacity += self.block(building.block).item_capacity;
            for &storage in &building.proximity {
                if self.core_owns_storage(other, storage) {
                    capacity += self
                        .block(self.build_at(storage).unwrap().block)
                        .item_capacity;
                }
            }
        }
        if !self.is_generating() {
            for item in 0..network.length() {
                network.set(
                    item as ContentId,
                    network.get(item as ContentId).min(capacity),
                );
            }
        }
        for core in cores {
            let Some(LogisticsState::Core(state)) = self.logistics.states.get_mut(&core) else {
                unreachable!()
            };
            state.storage_capacity = capacity;
        }
    }

    fn detach_core_storage(&mut self, position: TilePosition) {
        let b = self.build_at(position).unwrap();
        let mut network = b.items.as_ref().unwrap().share();
        let shared = self.team_core_positions(b.team).into_iter().any(|other| {
            other != position
                && self
                    .build_at(other)
                    .unwrap()
                    .items
                    .as_ref()
                    .unwrap()
                    .ptr_eq(&network)
        });
        let owned: Vec<_> = b
            .proximity
            .iter()
            .copied()
            .filter(|&other| {
                self.core_owns_storage(position, other)
                    && self
                        .build_at(other)
                        .unwrap()
                        .items
                        .as_ref()
                        .unwrap()
                        .ptr_eq(&network)
            })
            .collect();
        let total_capacity = if shared {
            let LogisticsState::Core(state) = &self.logistics.states[&position] else {
                unreachable!()
            };
            state.storage_capacity
        } else {
            owned
                .iter()
                .map(|&other| {
                    self.block(self.build_at(other).unwrap().block)
                        .item_capacity
                })
                .sum()
        };
        if total_capacity <= 0 {
            return;
        }
        let snapshot = network.copy();
        for storage in owned {
            let capacity = self
                .block(self.build_at(storage).unwrap().block)
                .item_capacity;
            let mut items = crate::world::modules::ItemModule::new(self.item_count);
            for item in 0..self.item_count {
                let amount = (capacity as f32).min(
                    snapshot.get(item as ContentId) as f32 * capacity as f32
                        / total_capacity as f32,
                ) as i32;
                items.set(item as ContentId, amount);
                if shared {
                    network.remove(item as ContentId, amount);
                }
            }
            self.build_at_mut(storage).unwrap().items = Some(items);
            let Some(LogisticsState::Storage { linked_core }) =
                self.logistics.states.get_mut(&storage)
            else {
                unreachable!()
            };
            *linked_core = None;
        }
    }
}

impl ItemWorld for World {
    fn building(&self, position: TilePosition) -> &Building {
        self.build_at(position).unwrap()
    }
    fn building_mut(&mut self, position: TilePosition) -> &mut Building {
        self.build_at_mut(position).unwrap()
    }
    fn block(&self, id: ContentId) -> &Block {
        World::block(self, id)
    }
    fn kind(&self, position: TilePosition) -> TransportKind {
        match self.logistics.states.get(&position) {
            Some(LogisticsState::Conveyor(_)) => TransportKind::Conveyor,
            Some(LogisticsState::Router(_)) => TransportKind::Router,
            Some(LogisticsState::OverflowGate) => TransportKind::OverflowGate,
            Some(LogisticsState::Junction(_)) => TransportKind::Junction,
            Some(LogisticsState::Duct(_)) => TransportKind::Duct,
            _ => TransportKind::Other,
        }
    }
    fn nearby(&self, position: TilePosition, direction: i32) -> Option<TilePosition> {
        World::nearby(self, position, direction).map(|b| b.tile)
    }
    fn proximity(&self, position: TilePosition) -> Vec<TilePosition> {
        self.build_at(position).unwrap().proximity.clone()
    }
    fn facing_direction(&self, source: TilePosition, destination: TilePosition) -> i32 {
        let a = self.build_at(source).unwrap();
        let b = self.build_at(destination).unwrap();
        edges::get_facing_edge(
            &self.tiles,
            self.block(a.block).size,
            a.tile_x(),
            a.tile_y(),
            b.tile_x(),
            b.tile_y(),
        )
        .map_or(-1, |tile| tile.relative_to(b.tile_x(), b.tile_y()) as i32)
    }
    fn accept_item(
        &self,
        destination: TilePosition,
        source: TilePosition,
        item: ContentId,
    ) -> bool {
        let b = self.build_at(destination).unwrap();
        if let Some(accepted) = self.defense.accept_item(b, item) {
            return accepted;
        }
        if let Some(accepted) = ProductionRuntime::accept_item(self, b) {
            return accepted;
        }
        if let Some(accepted) = crate::world::blocks::payloads::runtime::PayloadRuntime::accept_item(
            self, b.id, source, item,
        ) {
            return accepted;
        }
        if let (Some(config), Some(state)) = (
            ItemBridge::definition(self, destination),
            ItemBridge::state(self, destination),
        ) {
            return state.accept_item(config, self, destination, source);
        }
        match self.logistics.states.get(&destination) {
            Some(LogisticsState::DuctBridge(state)) => {
                let LogisticsBlock::DuctBridge(config) = &self.logistics.definitions[&b.block]
                else {
                    unreachable!()
                };
                state.accept_item(config, self, destination, source)
            }
            Some(LogisticsState::Conveyor(state)) => {
                if matches!(
                    self.logistics.definitions.get(&b.block),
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
                let LogisticsBlock::Duct(config) = &self.logistics.definitions[&b.block] else {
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
                let LogisticsBlock::OverflowGate(config) = &self.logistics.definitions[&b.block]
                else {
                    unreachable!()
                };
                OverflowGateBuild::accept_item(config, self, destination, source, item)
            }
            Some(LogisticsState::Sorter(state)) => {
                let LogisticsBlock::Sorter(config) = &self.logistics.definitions[&b.block] else {
                    unreachable!()
                };
                state.accept_item(config, self, destination, source, item)
            }
            Some(LogisticsState::Storage {
                linked_core: Some(core),
            }) => ItemWorld::accept_item(self, *core, source, item),
            Some(LogisticsState::Storage { linked_core: None }) => {
                b.items.as_ref().unwrap().get(item) < self.block(b.block).item_capacity
            }
            Some(LogisticsState::Core(state)) => state.accept_item(
                b.items.as_ref().unwrap().get(item),
                self.logistics.core_incinerates,
            ),
            _ => b.items.is_some() && b.accept_item(self.block(b.block), item),
        }
    }
    fn handle_item(&mut self, destination: TilePosition, source: TilePosition, item: ContentId) {
        let destination_id = self.build_at(destination).unwrap().id;
        if self.defense.handle_item(
            &self.buildings[&destination_id],
            item,
            item == crate::content::Items::PYRATITE,
        ) {
            return;
        }
        if ProductionRuntime::handle_incineration(self, destination, false) {
            return;
        }
        let id = self.build_at(destination).unwrap().block;
        match self.logistics.states.get(&destination).cloned() {
            Some(LogisticsState::Duct(mut state)) => {
                state.handle_item(self, destination, source, item);
                self.logistics
                    .states
                    .insert(destination, LogisticsState::Duct(state));
            }
            Some(LogisticsState::DuctRouter(mut state)) => {
                state.handle_item(self, destination, item);
                self.logistics
                    .states
                    .insert(destination, LogisticsState::DuctRouter(state));
            }
            Some(LogisticsState::StackRouter(mut state)) => {
                state.router.handle_item(self, destination, item);
                self.logistics
                    .states
                    .insert(destination, LogisticsState::StackRouter(state));
            }
            Some(LogisticsState::DuctJunction(mut state)) => {
                state.handle_item(self, destination, source, item);
                self.logistics
                    .states
                    .insert(destination, LogisticsState::DuctJunction(state));
            }
            Some(LogisticsState::OverflowDuct(mut state)) => {
                state.handle_item(self, destination, item);
                self.logistics
                    .states
                    .insert(destination, LogisticsState::OverflowDuct(state));
            }
            Some(mut state @ LogisticsState::Conveyor(_)) => {
                if let LogisticsState::Conveyor(value) = &mut state {
                    value.handle_item(self, destination, source, item);
                }
                self.logistics.states.insert(destination, state);
            }
            Some(mut state @ LogisticsState::Router(_)) => {
                if let LogisticsState::Router(value) = &mut state {
                    value.handle_item(self, destination, source, item);
                }
                self.logistics.states.insert(destination, state);
            }
            Some(mut state @ LogisticsState::Junction(_)) => {
                if let LogisticsState::Junction(value) = &mut state {
                    value.handle_item(self, destination, source, item, self.time);
                }
                self.logistics.states.insert(destination, state);
            }
            Some(LogisticsState::OverflowGate) => {
                let LogisticsBlock::OverflowGate(config) = self.logistics.definitions[&id].clone()
                else {
                    unreachable!()
                };
                OverflowGateBuild::handle_item(&config, self, destination, source, item);
            }
            Some(LogisticsState::Sorter(state)) => {
                let LogisticsBlock::Sorter(config) = self.logistics.definitions[&id].clone() else {
                    unreachable!()
                };
                state.handle_item(&config, self, destination, source, item);
            }
            Some(LogisticsState::Storage {
                linked_core: Some(core),
            }) => ItemWorld::handle_item(self, core, source, item),
            Some(LogisticsState::Core(state)) => {
                let LogisticsBlock::Core(config) = &self.logistics.definitions[&id] else {
                    unreachable!()
                };
                let incinerate =
                    config.incinerate_non_buildable && !self.items[item as usize].buildable;
                if !incinerate
                    && self
                        .build_at(destination)
                        .unwrap()
                        .items
                        .as_ref()
                        .unwrap()
                        .get(item)
                        < state.storage_capacity
                {
                    self.build_at_mut(destination).unwrap().handle_item(item);
                }
            }
            _ => self.build_at_mut(destination).unwrap().handle_item(item),
        }
        self.build_at_mut(destination).unwrap().no_sleep();
    }
}

impl ConveyorWorld for World {
    fn conveyor_min_item(&self, position: TilePosition) -> f32 {
        let LogisticsState::Conveyor(state) = &self.logistics.states[&position] else {
            unreachable!()
        };
        state.min_item
    }
    fn set_last_conveyor_x(&mut self, position: TilePosition, x: f32) {
        let LogisticsState::Conveyor(state) = self.logistics.states.get_mut(&position).unwrap()
        else {
            unreachable!()
        };
        state.xs[state.last_inserted] = x;
    }
}

impl LiquidWorld for World {
    fn building(&self, position: TilePosition) -> &Building {
        self.build_at(position).unwrap()
    }
    fn building_mut(&mut self, position: TilePosition) -> &mut Building {
        self.build_at_mut(position).unwrap()
    }
    fn block(&self, id: ContentId) -> &Block {
        World::block(self, id)
    }
    fn nearby(&self, position: TilePosition, direction: i32) -> Option<TilePosition> {
        World::nearby(self, position, direction).map(|b| b.tile)
    }
    fn relative_direction(&self, source: TilePosition, destination: TilePosition) -> i32 {
        let a = self.build_at(source).unwrap();
        let b = self.build_at(destination).unwrap();
        self.tile_at(a.tile).unwrap().absolute_relative_to(
            b.tile_x(),
            b.tile_y(),
            self.block(a.block).size,
        ) as i32
    }
    fn is_liquid_junction(&self, position: TilePosition) -> bool {
        matches!(
            self.logistics.states.get(&position),
            Some(LogisticsState::LiquidJunction)
        )
    }
    fn accept_liquid(
        &self,
        destination: TilePosition,
        source: TilePosition,
        liquid: ContentId,
    ) -> bool {
        let b = self.build_at(destination).unwrap();
        if let Some(accepted) = self.defense.accept_liquid(b, liquid) {
            return accepted;
        }
        if let Some(accepted) = ProductionRuntime::accept_liquid(self, b, liquid) {
            return accepted;
        }
        if let Some(accepted) =
            crate::world::blocks::payloads::runtime::PayloadRuntime::accept_liquid(
                self, b.id, source, liquid,
            )
        {
            return accepted;
        }
        if let (Some(config), Some(state)) = (
            ItemBridge::definition(self, destination),
            ItemBridge::state(self, destination),
        ) {
            return self.block(b.block).has_liquids
                && state.accept_liquid(config, self, destination, source, liquid);
        }
        match self.logistics.states.get(&destination) {
            Some(LogisticsState::DirectionLiquidBridge(state)) => {
                let LogisticsBlock::DirectionLiquidBridge(config) =
                    &self.logistics.definitions[&b.block]
                else {
                    unreachable!()
                };
                config.accept_liquid(state, self, destination, source, liquid)
            }
            Some(LogisticsState::Conduit(state)) => {
                if matches!(
                    self.logistics.definitions.get(&b.block),
                    Some(LogisticsBlock::ArmoredConduit(_))
                ) {
                    crate::world::blocks::liquid::armored_conduit::accept_liquid(
                        state,
                        self,
                        destination,
                        source,
                        liquid,
                    )
                } else {
                    state.accept_liquid(self, destination, source, liquid)
                }
            }
            Some(LogisticsState::LiquidRouter) => {
                LiquidRouterBuild::accept_liquid(self, destination, liquid)
            }
            _ => b.accept_liquid(self.block(b.block), liquid),
        }
    }
    fn liquid_destination(
        &self,
        destination: TilePosition,
        source: TilePosition,
        liquid: ContentId,
    ) -> TilePosition {
        if matches!(
            self.logistics.states.get(&destination),
            Some(LogisticsState::LiquidJunction)
        ) {
            LiquidJunctionBuild::liquid_destination(self, destination, source, liquid)
        } else {
            destination
        }
    }
    fn move_liquid_forward(&mut self, position: TilePosition, leaks: bool, liquid: ContentId) {
        let b = self.build_at(position).unwrap();
        let direction = b.rotation;
        let (dx, dy) = match direction.rem_euclid(4) {
            0 => (1, 0),
            1 => (0, 1),
            2 => (-1, 0),
            _ => (0, -1),
        };
        let Some(next) = self.tile(b.tile_x() + dx, b.tile_y() + dy) else {
            return;
        };
        if let Some(id) = next.build {
            let destination = self.buildings[&id].tile;
            self.move_liquid(position, destination, liquid);
        } else if leaks && !self.block(next.block).solid && !self.block(next.block).has_liquids {
            let destination = next.pos();
            let amount = b.liquids.as_ref().unwrap().get(liquid) / 1.5;
            self.logistics
                .liquid_events
                .push(LiquidEvent::PuddleDeposit {
                    source: position,
                    destination,
                    liquid,
                    amount,
                });
            self.build_at_mut(position)
                .unwrap()
                .liquids
                .as_mut()
                .unwrap()
                .remove(liquid, amount);
        }
    }
    fn dump_liquid(&mut self, position: TilePosition, liquid: ContentId) {
        let b = self.build_at(position).unwrap();
        if b.liquids.as_ref().unwrap().get(liquid) <= 0.0001 {
            return;
        }
        let dump = b.cdump as usize;
        let proximity = b.proximity.clone();
        for i in 0..proximity.len() {
            let b = self.build_at_mut(position).unwrap();
            b.cdump = (b.cdump + 1) % proximity.len() as i32;
            let target = LiquidWorld::liquid_destination(
                self,
                proximity[(i + dump) % proximity.len()],
                position,
                liquid,
            );
            let other = self.build_at(target).unwrap();
            let other_block = self.block(other.block);
            if other_block.has_liquids && other.liquids.is_some() {
                let other_fraction =
                    other.liquids.as_ref().unwrap().get(liquid) / other_block.liquid_capacity;
                let b = self.build_at(position).unwrap();
                let capacity = self.block(b.block).liquid_capacity;
                let fraction = b.liquids.as_ref().unwrap().get(liquid) / capacity;
                if other_fraction < fraction {
                    self.transfer_liquid(
                        position,
                        target,
                        liquid,
                        (fraction - other_fraction) * capacity / 2.0,
                    );
                }
            }
        }
    }
    fn flow_timer(&mut self, position: TilePosition, interval: f32) -> bool {
        let time = self.time;
        let index = self.block(self.build_at(position).unwrap().block).timers as usize - 1;
        self.build_at_mut(position)
            .unwrap()
            .timer(index, interval, time)
    }
}

impl PowerWorld for World {
    fn building(&self, position: TilePosition) -> &Building {
        self.build_at(position).unwrap()
    }
    fn building_mut(&mut self, position: TilePosition) -> &mut Building {
        self.build_at_mut(position).unwrap()
    }
    fn block(&self, id: ContentId) -> &Block {
        World::block(self, id)
    }
    fn power_production(&self, position: TilePosition) -> f32 {
        if let Some(production) =
            crate::world::blocks::payloads::runtime::PayloadRuntime::power_production(
                self, position,
            )
        {
            return production;
        }
        let b = self.build_at(position).unwrap();
        match (
            self.logistics.definitions.get(&b.block),
            self.logistics.states.get(&position),
        ) {
            (
                Some(LogisticsBlock::SolarGenerator(config)),
                Some(LogisticsState::SolarGenerator(state)),
            ) => state.power_production(&config.generator, b.enabled),
            (
                Some(LogisticsBlock::ThermalGenerator(config)),
                Some(LogisticsState::ThermalGenerator(state)),
            ) => state
                .generator
                .power_production(&config.generator, b.enabled),
            (
                Some(LogisticsBlock::ConsumeGenerator(config)),
                Some(LogisticsState::ConsumeGenerator(state)),
            ) => state
                .generator
                .power_production(&config.generator, b.enabled),
            _ => self.logistics.power_production[&position],
        }
    }
    fn requested_power(&self, position: TilePosition) -> f32 {
        if let Some(requested) =
            crate::world::blocks::payloads::runtime::PayloadRuntime::requested_power(self, position)
        {
            return requested;
        }
        let b = self.build_at(position).unwrap();
        self.block(b.block)
            .cons_power
            .as_ref()
            .unwrap()
            .requested_power(b, self.logistics.should_consume(b))
    }
    fn cheating(&self, position: TilePosition) -> bool {
        self.logistics
            .cheating_teams
            .contains(&self.build_at(position).unwrap().team)
    }
    fn power_connections(&self, position: TilePosition) -> Vec<TilePosition> {
        let b = self.build_at(position).unwrap();
        let block = self.block(b.block);
        let Some(power) = b.power.as_ref() else {
            return Vec::new();
        };
        let mut result = Vec::new();
        for &position in &b.proximity {
            let other = self.build_at(position).unwrap();
            let other_block = self.block(other.block);
            if other.power.is_some()
                && other.team == b.team
                && !(block.consumes_power
                    && other_block.consumes_power
                    && !block.outputs_power
                    && !other_block.outputs_power
                    && !block.conductive_power
                    && !other_block.conductive_power)
                && !block.insulated
                && !other_block.insulated
                && !power.links.contains(&position)
            {
                result.push(position);
            }
        }
        for &link in &power.links {
            if let Some(other) = self.build_at(link) {
                if other.power.is_some() && other.team == b.team {
                    result.push(other.tile);
                }
            }
        }
        result
    }
}
