// Source: core/src/mindustry/entities/comp/BuildingComp.java
use crate::world::ItemContext;
// Runtime ownership and dispatch for the translated distribution subclasses.

#[path = "transport_update_refs.rs"]
mod transport_update_refs;

use super::mass_driver::{MassDriver, MassDriverBuild};
use super::{BufferedItemBridge, BufferedItemBridgeBuild, ItemBridge, ItemBridgeBuild};
use super::{
    Conveyor, ConveyorBuild, Duct, DuctBuild, DuctJunction,
    DuctJunctionBuild, DuctRouter, DuctRouterBuild, ItemWorldView, Junction,
    JunctionBuild, OverflowDuct, OverflowDuctBuild, OverflowGate, OverflowGateBuild, Router,
    RouterBuild, Sorter, SorterBuild, TransportKind,
};
use super::{DirectionBridgeBuild, DirectionLiquidBridge, DuctBridge, DuctBridgeBuild};
use super::{DirectionalUnloader, DirectionalUnloaderBuild};
use super::{StackConveyor, StackConveyorBuild};
use super::{StackRouter, StackRouterBuild};
use crate::world::blocks::campaign::{
    Accelerator, AcceleratorBuild, LandingPad, LandingPadBuild, LandingPadQueue, LaunchPad,
    LaunchPadBuild, LaunchPayload,
};
use crate::world::blocks::liquid::LiquidBridge;
use crate::world::blocks::storage::{Unloader, UnloaderBuild};
use crate::world::blocks::{
    liquid::{
        Conduit, ConduitBuild, LiquidJunctionBuild, LiquidRouter, LiquidRouterBuild, LiquidWorld,
        LiquidWorldView,
    },
    power::{
        Battery, ConsumeGenerator, ConsumeGeneratorBuild, GeneratorBuild, ImpactReactor,
        ImpactReactorBuild, NuclearReactor, NuclearReactorBuild, PowerDiode, PowerEnvironment,
        PowerEvent, PowerGraph, PowerNode, PowerWorld, SolarGenerator, ThermalGenerator,
        ThermalGeneratorBuild,
    },
    production::runtime::ProductionRuntime,
    storage::{CoreBlock, CoreBuild, StorageBlock},
};
use crate::{
    ContentId, TeamId, TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
    world::{Block, Building, edges, meta::BlockGroup},
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};

#[derive(Debug, Clone)]
pub enum LogisticsBlock {
    StackConveyor(StackConveyor),
    MassDriver(MassDriver),
    LaunchPad(LaunchPad),
    LandingPad(LandingPad),
    Accelerator(Accelerator),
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
    NuclearReactor(NuclearReactor),
    ImpactReactor(ImpactReactor),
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
    StackConveyor(StackConveyorBuild),
    MassDriver(MassDriverBuild),
    LaunchPad(LaunchPadBuild),
    LandingPad(LandingPadBuild),
    Accelerator(AcceleratorBuild),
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
    Storage {
        linked_core: Option<crate::world::BuildingRef>,
    },
    Core(CoreBuild),
    PowerNode,
    PowerDiode,
    Battery,
    SolarGenerator(GeneratorBuild),
    ThermalGenerator(ThermalGeneratorBuild),
    ConsumeGenerator(ConsumeGeneratorBuild),
    NuclearReactor(NuclearReactorBuild),
    ImpactReactor(ImpactReactorBuild),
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
    pub mass_driver_bullets: BTreeMap<ContentId, ContentId>,
    pub states: super::state_store::LogisticsStateStore,
    pub launch_payloads: Vec<LaunchPayload>,
    pub retired_launch_payloads: Vec<LaunchPayload>,
    pub landing_queue: LandingPadQueue,
    pub launch_events: Vec<super::launch_runtime::LaunchEvent>,
    pub graphs: BTreeMap<i32, PowerGraph>,
    /// Removed updater membership does not destroy the PowerGraph object still
    /// referenced by an old/captured Building's power module.
    pub retired_graphs: BTreeMap<i32, PowerGraph>,
    pub power_production: BTreeMap<TilePosition, f32>,
    pub cheating_teams: BTreeSet<TeamId>,
    pub liquid_events: Vec<LiquidEvent>,
    /// Legacy overflow gates discarded their former buffered inventory on read.
    pub clear_items_after_read: BTreeSet<TilePosition>,
    pub editor: bool,
    pub power_environment: PowerEnvironment,
    pub power_events: Vec<PowerEvent>,
    pub pending_power_autolinks: BTreeSet<TilePosition>,
    pub allow_core_unloaders: bool,
    /// CoreBlock.itemTaken requires the campaign SectorInfo service; its
    /// synchronous consumer is part of the campaign runtime context wiring.
    pub item_taken_events: Vec<(TilePosition, ContentId)>,
}

impl LogisticsRuntime {
    pub fn create_payload_state(
        &self,
        block: &Block,
        item_count: usize,
        random: &mut crate::arc::math::Rand,
    ) -> Option<LogisticsState> {
        let definition = self.definitions.get(&block.id)?;
        Some(definition.state(item_count, random))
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
            Self::StackConveyor(config) => config.apply(block),
            Self::MassDriver(config) => config.apply(block),
            Self::LaunchPad(config) => config.apply(block),
            Self::LandingPad(config) => config.apply(block),
            Self::Accelerator(config) => config.apply(block),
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
            Self::NuclearReactor(config) => config.apply(block),
            Self::ImpactReactor(config) => config.apply(block),
            Self::Duct(config) => config.apply(block),
            Self::DuctJunction(config) => config.apply(block),
            Self::DuctRouter(config) => config.apply(block),
            Self::StackRouter(config) => config.apply(block),
            Self::OverflowDuct(config) => config.apply(block),
        }
    }

    pub fn state(&self, item_count: usize, random: &mut crate::arc::math::Rand) -> LogisticsState {
        match self {
            Self::StackConveyor(_) => LogisticsState::StackConveyor(StackConveyorBuild::default()),
            Self::MassDriver(_) => LogisticsState::MassDriver(MassDriverBuild::default()),
            Self::LaunchPad(_) => LogisticsState::LaunchPad(LaunchPadBuild::default()),
            Self::LandingPad(_) => LogisticsState::LandingPad(LandingPadBuild::new(random)),
            Self::Accelerator(_) => LogisticsState::Accelerator(AcceleratorBuild::default()),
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
            Self::NuclearReactor(_) => {
                LogisticsState::NuclearReactor(NuclearReactorBuild::default())
            }
            Self::ImpactReactor(_) => LogisticsState::ImpactReactor(ImpactReactorBuild::default()),
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        match self {
            Self::LandingPad(config) => config.init(block),
            Self::DuctBridge(config) => config.bridge.init(block),
            Self::DirectionLiquidBridge(config) => config.bridge.init(block),
            Self::ItemBridge(config) => config.init(block),
            Self::BufferedItemBridge(config) => config.bridge.init(block),
            Self::LiquidBridge(config) => config.bridge.init(block),
            Self::PowerNode(config) => config.init(block),
            Self::Battery(config) => config.init(),
            Self::ThermalGenerator(config) => config.init(block),
            Self::ConsumeGenerator(config) => config.init(block),
            Self::NuclearReactor(config) => config.init(block),
            Self::ImpactReactor(config) => config.init(block),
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
        if let LogisticsBlock::Accelerator(config) = &mut definition {
            let launch_block = self.blocks[config.launch_block as usize].clone();
            config.init(
                &mut self.blocks[id as usize],
                &launch_block,
                self.item_count,
            );
        }
        definition.init(&mut self.blocks[id as usize]);
        self.logistics.definitions.insert(id, definition);
    }

    pub fn logistics_created(&mut self, position: TilePosition) {
        self.initialize_new_logistics_state(position);
        self.initialize_logistics_power(position);
    }
    /// Subclass constructor only. Carried-state restore bypasses this method.
    pub fn initialize_new_logistics_state(&mut self, position: TilePosition) {
        self.initialize_new_logistics_state_for(self.build_at(position).unwrap().id);
    }
    pub fn initialize_new_logistics_state_for(&mut self, building_id: crate::EntityId) {
        let b = &self.buildings[&building_id];
        let position = b.tile;
        let id = b.block;
        if let Some(definition) = self.logistics.definitions.get(&id) {
            let state = definition.state(self.item_count, &mut self.rng);
            self.logistics
                .states
                .insert_for(&b.reference, position, state);
        }
    }
    /// Attach the canonical building to its world power graph, without
    /// reconstructing subclass state or changing shared storage inventory.
    pub fn initialize_logistics_power(&mut self, position: TilePosition) {
        self.initialize_logistics_power_for(self.build_at(position).unwrap().id);
    }
    pub fn initialize_logistics_power_for(&mut self, building_id: crate::EntityId) {
        if self.buildings[&building_id].power.is_some() {
            let mut graph = PowerGraph::new();
            let building = self.buildings.get_mut(&building_id).unwrap();
            let position = building.tile;
            let block_id = building.block;
            graph.add_building(building, &self.blocks[block_id as usize]);
            graph.check_add();
            self.logistics.graphs.insert(graph.id(), graph);
            self.logistics.power_production.insert(position, 0.0);
            if !self.is_generating() {
                self.logistics.pending_power_autolinks.insert(position);
            }
        }
    }

    pub fn logistics_removed(&mut self, position: TilePosition) -> Option<LogisticsState> {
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
        let removed = self.logistics_removed_after_core(position);
        if let Some(team) = core_team {
            for core in self.team_core_positions(team) {
                self.update_core_network(core);
            }
        }
        removed
    }

    /// Membership cleanup after Core's source onRemoved already ran with GameState.
    pub fn logistics_removed_after_core(
        &mut self,
        position: TilePosition,
    ) -> Option<LogisticsState> {
        if let Some(power) = self.build_at(position).unwrap().power.as_ref() {
            let id = power.graph;
            let mut graph = self.logistics.graphs.remove(&id).unwrap();
            for branch in graph.remove(self, position, 1.0) {
                self.logistics.graphs.insert(branch.id(), branch);
            }
            self.logistics.retired_graphs.insert(id, graph);
        }
        let reference = self.build_at(position).unwrap().object_ref();
        self.finish_logistics_removed(position, &reference)
    }

    /// onRemoved while the updater owns the original Building on its stack.
    pub fn logistics_removed_detached(
        &mut self,
        building: &mut Building,
    ) -> Option<LogisticsState> {
        let position = building.tile;
        let core_team = if matches!(
            self.logistics.states.get(&position),
            Some(LogisticsState::Core(_))
        ) {
            self.detach_core_storage_inventory(
                &building.reference,
                position,
                building.team,
                building.items.as_ref().unwrap().share(),
                &building.proximity,
            );
            Some(building.team)
        } else {
            None
        };
        let removed = self.logistics_removed_detached_after_core(building);
        if let Some(team) = core_team {
            for core in self.team_core_positions(team) {
                self.update_core_network(core);
            }
        }
        removed
    }

    /// The graph view borrows the original detached body; no tile entry is made.
    pub fn logistics_removed_detached_after_core(
        &mut self,
        building: &mut Building,
    ) -> Option<LogisticsState> {
        let position = building.tile;
        if let Some(power) = building.power.as_ref() {
            let id = power.graph;
            let mut graph = self.logistics.graphs.remove(&id).unwrap();
            let branches = graph.remove(
                &mut DetachedPowerWorld {
                    world: self,
                    building,
                },
                position,
                1.0,
            );
            for branch in branches {
                self.logistics.graphs.insert(branch.id(), branch);
            }
            self.logistics.retired_graphs.insert(id, graph);
        }
        self.finish_logistics_removed(position, &building.reference)
    }

    fn finish_logistics_removed(
        &mut self,
        position: TilePosition,
        reference: &crate::world::BuildingRef,
    ) -> Option<LogisticsState> {
        let removed_state = self.logistics.states.remove_ref(reference);
        self.logistics.power_production.remove(&position);
        self.logistics.pending_power_autolinks.remove(&position);
        removed_state
    }

    pub fn logistics_proximity_changed(&mut self, position: TilePosition, access: &mut UnitCombatAccess<'_>, frame: &mut UnitFrameContext<'_, '_>) {
        self.building_proximity_added(position);
        self.building_proximity_updated_with_context(position, access, frame);
    }
    /// Source UnloaderBuild.onProximityUpdate using the retained receiver and
    /// the application's current Rules. No callback runs while subtype state
    /// is borrowed, and rebuilding the candidate list never clones that state.
    pub fn unloader_proximity_updated_with_context(
        &mut self,
        receiver: &crate::world::BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        frame: &UnitFrameContext<'_, '_>,
    ) {
        use super::state_refs;
        use crate::world::blocks::defense::block_unit_world::resolve_building;
        state_refs::with_build_state(self, access, receiver, None, None, |building, state| {
            building.no_sleep();
            let LogisticsState::Unloader(state) = state.unwrap() else {
                unreachable!("UnloaderBuild owns its original subtype state");
            };
            state.possible_blocks.clear();
        });
        let building = resolve_building(self, access, receiver, None, None);
        let LogisticsBlock::Unloader(config) = &self.logistics.definitions[&building.block] else {
            unreachable!("UnloaderBuild belongs to Unloader");
        };
        let candidates = UnloaderBuild::proximity_candidates(
            config, self, access, frame, receiver, None, None,
        );
        let LogisticsState::Unloader(state) = state_refs::state_mut(self, access, receiver, None, None).unwrap() else {
            unreachable!("UnloaderBuild owns its original subtype state");
        };
        state.possible_blocks.extend(candidates);
    }
    pub fn building_proximity_updated(&mut self, position: TilePosition, access: &mut UnitCombatAccess<'_>, frame: &mut UnitFrameContext<'_, '_>) {
        self.build_at_mut(position).unwrap().no_sleep();
        let building_id = self.build_at(position).unwrap().id;
        crate::world::blocks::logic::runtime::LogicRuntime::proximity_update(self, building_id);
        ProductionRuntime::proximity_updated(self, building_id);
        crate::world::blocks::payloads::PayloadRuntime::proximity_updated(self, building_id);
        if matches!(
            self.logistics
                .definitions
                .get(&self.buildings[&building_id].block),
            Some(LogisticsBlock::StackConveyor(_))
        ) {
            StackConveyor::on_proximity_update(self, position, access, frame);
            return;
        }
        if matches!(self.logistics.definitions.get(&self.buildings[&building_id].block), Some(LogisticsBlock::Unloader(_))) {
            let receiver = self.buildings[&building_id].object_ref();
            self.unloader_proximity_updated_with_context(&receiver, access, frame);
            return;
        }
        if let Some(mut state) = self.logistics.states.get(&position).cloned() {
            match &mut state {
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
    }
    pub fn building_proximity_added(&mut self, position: TilePosition) {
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
                self.merge_power_graphs(position, next);
            }
            if self.logistics.pending_power_autolinks.remove(&position) {
                self.auto_link_power(position);
            }
        }
        let id = self.build_at(position).unwrap().id;
        crate::world::blocks::logic::runtime::LogicRuntime::proximity_added(self, id);
    }

    pub fn update_logistics(
        &mut self,
        delta: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.update_power_graphs(delta);
        self.update_logistics_buildings(delta, combat, access, frame)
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

    pub fn update_logistics_buildings(
        &mut self,
        delta: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let positions: Vec<_> = self
            .buildings
            .values()
            .filter(|b| self.logistics.states.contains_key(&b.tile))
            .map(|b| b.tile)
            .collect();
        for position in positions {
            self.update_logistics_building(position, delta, combat, access, frame)?;
        }
        Ok(())
    }

    pub fn update_logistics_building(
        &mut self,
        position: TilePosition,
        delta: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        if !self
            .logistics
            .definitions
            .contains_key(&self.build_at(position).unwrap().block)
        {
            return Ok(());
        }
        let b = self.build_at(position).unwrap();
        let id = b.block;
        if b.sleeping || (!b.enabled && self.block(id).no_update_disabled) {
            return Ok(());
        }
        let receiver = b.object_ref();
        match self.logistics.definitions[&id] {
            LogisticsBlock::Duct(ref config) => {
                let config = config.clone();
                return transport_update_refs::duct(
                    self, combat, access, frame, &receiver, &config, delta,
                );
            }
            LogisticsBlock::Router(config) => {
                return transport_update_refs::router(
                    self, combat, access, frame, &receiver, &config, delta,
                );
            }
            LogisticsBlock::Junction(config) => {
                return transport_update_refs::junction(
                    self, combat, access, frame, &receiver, &config,
                );
            }
            LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => {
                return transport_update_refs::conveyor(
                    self, combat, access, frame, &receiver, &config, delta,
                );
            }
            LogisticsBlock::DuctJunction(ref config) => {
                let config = config.clone();
                return transport_update_refs::duct_junction(
                    self, combat, access, frame, &receiver, &config, delta,
                );
            }
            LogisticsBlock::DuctRouter(ref config) => {
                let speed = config.speed;
                return transport_update_refs::routing_duct(
                    self, combat, access, frame, &receiver, speed, None, delta,
                );
            }
            LogisticsBlock::OverflowDuct(ref config) => {
                let (speed, invert) = (config.speed, config.invert);
                return transport_update_refs::routing_duct(
                    self, combat, access, frame, &receiver, speed, Some(invert), delta,
                );
            }
            LogisticsBlock::StackRouter(ref config) => {
                let config = config.clone();
                return transport_update_refs::stack_router(
                    self, combat, access, frame, &receiver, &config,
                );
            }
            LogisticsBlock::StackConveyor(ref config) => {
                let config = config.clone();
                return transport_update_refs::stack_conveyor(
                    self, combat, access, frame, &receiver, &config, delta,
                );
            }
            LogisticsBlock::DuctBridge(ref config) => {
                let config = config.clone();
                return transport_update_refs::duct_bridge(
                    self, combat, access, frame, &receiver, &config, delta,
                );
            }
            LogisticsBlock::ItemBridge(ref config) => {
                let config = config.clone();
                return transport_update_refs::item_bridge(
                    self, combat, access, frame, &receiver, &config, None, delta,
                );
            }
            LogisticsBlock::BufferedItemBridge(ref config) => {
                let config = config.clone();
                return transport_update_refs::item_bridge(
                    self, combat, access, frame, &receiver, &config.bridge, Some(&config), delta,
                );
            }
            LogisticsBlock::Unloader(ref config) => {
                let config = config.clone();
                return transport_update_refs::unloader(
                    self, combat, access, frame, &receiver, &config, delta,
                );
            }
            LogisticsBlock::DirectionalUnloader(ref config) => {
                let config = config.clone();
                return transport_update_refs::directional_unloader(
                    self, combat, access, frame, &receiver, &config, delta,
                );
            }
            LogisticsBlock::LandingPad(_) => {
                return crate::world::blocks::campaign::landing_runtime::update(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlock::ConsumeGenerator(_) => {
                return crate::world::blocks::power::consume_runtime::update(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlock::MassDriver(_) => {
                return super::mass_driver_runtime::update(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlock::NuclearReactor(_) => {
                return crate::world::blocks::power::reactor_runtime::update_nuclear(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlock::ImpactReactor(_) => {
                return crate::world::blocks::power::reactor_runtime::update_impact(
                    self, combat, access, frame, position, delta,
                );
            }
            _ => {}
        }
        let config = self.logistics.definitions[&id].clone();
        // Canonical Building/inventory remains in World throughout recursive
        // transfer dispatch. Only the subclass's per-tick work state is local.
        let mut state = self.logistics.states[&position].clone();
        let item_context = ItemContext {
            rules: &frame.state.rules,
        };
        match (&config, &mut state) {
            (LogisticsBlock::LaunchPad(config), LogisticsState::LaunchPad(state)) => {
                self.update_launch_pad(position, config, state, delta);
            }
            (LogisticsBlock::Accelerator(config), LogisticsState::Accelerator(state)) => {
                state.update(config, self.build_at(position).unwrap(), delta);
            }
            (
                LogisticsBlock::DirectionLiquidBridge(config),
                LogisticsState::DirectionLiquidBridge(state),
            ) => config.update(state, self, position),
            (LogisticsBlock::LiquidBridge(config), LogisticsState::LiquidBridge(state)) => {
                config.update(state, self, position, delta)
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
                self.blocks[id as usize].configurable = item_context.rules.core_build_and_config;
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
            (LogisticsBlock::PowerDiode(_), LogisticsState::PowerDiode) => {
                PowerDiode::update(self, position);
            }
            _ => {}
        }
        self.logistics.states.insert(position, state);
        Ok(())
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
        if LiquidWorldView::accept_liquid(self, destination, source, liquid) {
            if !ProductionRuntime::handle_incineration(self, destination, true) {
                let id = self.build_at(destination).unwrap().id;
                let building = self.buildings.get_mut(&id).unwrap();
                if !self.defense.turrets.handle_liquid(building, liquid, flow) {
                    building.handle_liquid(liquid, flow);
                }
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
        let destination = LiquidWorldView::liquid_destination(self, destination, source, liquid);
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
                && LiquidWorldView::accept_liquid(self, destination, source, liquid)
            {
                if !ProductionRuntime::handle_incineration(self, destination, true) {
                    let id = self.build_at(destination).unwrap().id;
                    let building = self.buildings.get_mut(&id).unwrap();
                    if !self.defense.turrets.handle_liquid(building, liquid, flow) {
                        building.handle_liquid(liquid, flow);
                    }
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

    pub(crate) fn core_owns_storage(
        &self,
        core: &crate::world::BuildingRef,
        storage: TilePosition,
    ) -> bool {
        let Some(LogisticsState::Storage { linked_core }) = self.logistics.states.get(&storage)
        else {
            return false;
        };
        let LogisticsBlock::Storage(config) =
            &self.logistics.definitions[&self.build_at(storage).unwrap().block]
        else {
            unreachable!()
        };
        config.core_merge && (linked_core.is_none() || linked_core.as_ref() == Some(core))
    }

    pub fn update_core_network(&mut self, position: TilePosition) {
        let team = self.build_at(position).unwrap().team;
        let cores = self.team_core_positions(team);
        self.update_core_network_with_cores(position, &cores);
    }
    pub fn update_core_network_with_cores(
        &mut self,
        position: TilePosition,
        cores: &[TilePosition],
    ) {
        for &other in cores {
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
        let core_reference = building.object_ref();
        let mut capacity = self.block(building.block).item_capacity;
        let owned: Vec<_> = building
            .proximity
            .iter()
            .copied()
            .filter(|&other| {
                self.core_owns_storage(&self.build_at(position).unwrap().reference, other)
            })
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
            *linked_core = Some(core_reference.clone());
        }
        for &other in cores {
            if other == position {
                continue;
            }
            let building = self.build_at(other).unwrap();
            capacity += self.block(building.block).item_capacity;
            for &storage in &building.proximity {
                if self.core_owns_storage(&self.build_at(other).unwrap().reference, storage) {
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
        for &core in cores {
            let Some(LogisticsState::Core(state)) = self.logistics.states.get_mut(&core) else {
                unreachable!()
            };
            state.storage_capacity = capacity;
        }
    }

    fn detach_core_storage(&mut self, position: TilePosition) {
        let b = self.build_at(position).unwrap();
        let team = b.team;
        let reference = b.object_ref();
        let network = b.items.as_ref().unwrap().share();
        let proximity = b.proximity.clone();
        self.detach_core_storage_inventory(&reference, position, team, network, &proximity);
    }

    fn detach_core_storage_inventory(
        &mut self,
        core: &crate::world::BuildingRef,
        position: TilePosition,
        team: TeamId,
        mut network: crate::world::modules::ItemModule,
        proximity: &[TilePosition],
    ) {
        let shared = self.team_core_positions(team).into_iter().any(|other| {
            other != position
                && self
                    .build_at(other)
                    .unwrap()
                    .items
                    .as_ref()
                    .unwrap()
                    .ptr_eq(&network)
        });
        let owned: Vec<_> = proximity
            .iter()
            .copied()
            .filter(|&other| {
                self.core_owns_storage(core, other)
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

impl super::TransportWorldView for World {
    fn building(&self, position: TilePosition) -> &Building {
        self.build_at(position).unwrap()
    }
    fn same_at(&self, object: TilePosition, tile: TilePosition) -> bool {
        self.build_at(object).unwrap().tile == tile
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
}



impl LiquidWorldView for World {
    fn building(&self, position: TilePosition) -> &Building {
        self.build_at(position).unwrap()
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
    fn is_conduit(&self, position: TilePosition) -> bool {
        matches!(
            self.logistics.states.get(&position),
            Some(LogisticsState::Conduit(_))
        )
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
}

impl LiquidWorld for World {
    fn building_mut(&mut self, position: TilePosition) -> &mut Building {
        self.build_at_mut(position).unwrap()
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
        if let Some(id) = next.build_id() {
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
            let target = LiquidWorldView::liquid_destination(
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
        power_production_of(self, self.build_at(position).unwrap())
    }
    fn requested_power(&self, position: TilePosition) -> f32 {
        requested_power_of(self, self.build_at(position).unwrap())
    }
    fn cheating(&self, position: TilePosition) -> bool {
        self.logistics
            .cheating_teams
            .contains(&self.build_at(position).unwrap().team)
    }
    fn power_connections(&self, position: TilePosition) -> Vec<TilePosition> {
        power_connections_of(self, self.build_at(position).unwrap(), None)
    }
}

fn power_production_of(world: &World, building: &Building) -> f32 {
    if world.payloads.definitions.contains_key(&building.block) {
        if let Some(production) = world
            .payloads
            .payload_power_production(building, &world.payloads.states[&building.id])
        {
            return production;
        }
    }
    match (
        world.logistics.definitions.get(&building.block),
        world.logistics.states.get(&building.tile),
    ) {
        (
            Some(LogisticsBlock::SolarGenerator(config)),
            Some(LogisticsState::SolarGenerator(state)),
        ) => state.power_production(&config.generator, building.enabled),
        (
            Some(LogisticsBlock::ThermalGenerator(config)),
            Some(LogisticsState::ThermalGenerator(state)),
        ) => state
            .generator
            .power_production(&config.generator, building.enabled),
        (
            Some(LogisticsBlock::ConsumeGenerator(config)),
            Some(LogisticsState::ConsumeGenerator(state)),
        ) => state
            .generator
            .power_production(&config.generator, building.enabled),
        (
            Some(LogisticsBlock::NuclearReactor(config)),
            Some(LogisticsState::NuclearReactor(state)),
        ) => state
            .generator
            .power_production(&config.generator, building.enabled),
        (
            Some(LogisticsBlock::ImpactReactor(config)),
            Some(LogisticsState::ImpactReactor(state)),
        ) => state
            .generator
            .power_production(&config.generator, building.enabled),
        _ => world.logistics.power_production[&building.tile],
    }
}

fn requested_power_of(world: &World, building: &Building) -> f32 {
    if world.cargo.definitions.contains_key(&building.block) {
        let body = world.cargo.state_ref(&building.object_ref());
        return world.block(building.block).cons_power.as_ref().unwrap()
            .requested_power(building, body.borrow().should_consume(building));
    }
    if world.payloads.definitions.contains_key(&building.block) {
        if let Some(requested) = world.payloads.payload_requested_power(
            building,
            &world.payloads.states[&building.id],
            &world.blocks,
        ) {
            return requested;
        }
    }
    world
        .block(building.block)
        .cons_power
        .as_ref()
        .unwrap()
        .requested_power(building, world.logistics.should_consume(building))
}

fn power_connections_of(
    world: &World,
    building: &Building,
    detached: Option<&Building>,
) -> Vec<TilePosition> {
    let at = |position| match detached {
        Some(building) if building.tile == position => Some(building),
        _ => world.build_at(position),
    };
    let block = world.block(building.block);
    let Some(power) = building.power.as_ref() else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for &position in &building.proximity {
        let other = at(position).unwrap();
        let other_block = world.block(other.block);
        if other.power.is_some()
            && other.team == building.team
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
        if let Some(other) = at(link) {
            if other.power.is_some() && other.team == building.team {
                result.push(other.tile);
            }
        }
    }
    result
}

struct DetachedPowerWorld<'a> {
    world: &'a mut World,
    building: &'a mut Building,
}

impl PowerWorld for DetachedPowerWorld<'_> {
    fn building(&self, position: TilePosition) -> &Building {
        if position == self.building.tile {
            self.building
        } else {
            self.world.build_at(position).unwrap()
        }
    }
    fn building_mut(&mut self, position: TilePosition) -> &mut Building {
        if position == self.building.tile {
            self.building
        } else {
            self.world.build_at_mut(position).unwrap()
        }
    }
    fn block(&self, id: ContentId) -> &Block {
        self.world.block(id)
    }
    fn power_production(&self, position: TilePosition) -> f32 {
        power_production_of(self.world, self.building(position))
    }
    fn requested_power(&self, position: TilePosition) -> f32 {
        requested_power_of(self.world, self.building(position))
    }
    fn cheating(&self, position: TilePosition) -> bool {
        self.world
            .logistics
            .cheating_teams
            .contains(&self.building(position).team)
    }
    fn power_connections(&self, position: TilePosition) -> Vec<TilePosition> {
        power_connections_of(self.world, self.building(position), Some(self.building))
    }
}
