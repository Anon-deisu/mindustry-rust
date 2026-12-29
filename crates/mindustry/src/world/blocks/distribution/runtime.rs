// Source: core/src/mindustry/entities/comp/BuildingComp.java
use crate::world::ItemContext;
// Runtime ownership and dispatch for the translated distribution subclasses.

#[path = "transport_update_refs.rs"]
mod transport_update_refs;

use super::mass_driver::{MassDriver, MassDriverBuild};
use super::{BufferedItemBridge, BufferedItemBridgeBuild, ItemBridge, ItemBridgeBuild};
use super::{
    Conveyor, ConveyorBuild, Duct, DuctBuild, DuctJunction, DuctJunctionBuild, DuctRouter,
    DuctRouterBuild, ItemWorldView, Junction, JunctionBuild, OverflowDuct, OverflowDuctBuild,
    OverflowGate, OverflowGateBuild, Router, RouterBuild, Sorter, SorterBuild, TransportKind,
};
use super::{
    DirectionBridge, DirectionBridgeBuild, DirectionLiquidBridge, DuctBridge, DuctBridgeBuild,
};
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
        PowerEvent, PowerGenerator, PowerGraph, PowerNode, PowerWorld, SolarGenerator,
        ThermalGenerator, ThermalGeneratorBuild, VariableReactor, VariableReactorBuild,
    },
    production::runtime::ProductionRuntime,
    storage::{CoreBlock, CoreBuild, StorageBlock},
};
use crate::{
    ContentId, TeamId, TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess},
    world::{Block, Building, Definition, edges, meta::BlockGroup},
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Write};

#[derive(Debug)]
pub enum LogisticsBlock {
    ItemSource(crate::world::blocks::sandbox::ItemSource),
    ItemVoid(crate::world::blocks::sandbox::ItemVoid),
    LiquidSource(crate::world::blocks::sandbox::LiquidSource),
    LiquidVoid(crate::world::blocks::sandbox::LiquidVoid),
    BeamNode(crate::world::blocks::power::BeamNode),
    StackConveyor(StackConveyor),
    MassDriver(MassDriver),
    LaunchPad(LaunchPad),
    LandingPad(LandingPad),
    Accelerator(Accelerator),
    DirectionBridge(DirectionBridge),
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
    LiquidBlock,
    LiquidRouter(LiquidRouter),
    LiquidJunction,
    Storage(StorageBlock),
    Core(CoreBlock),
    PowerNode(PowerNode),
    LongPowerNode(crate::world::blocks::power::LongPowerNode),
    PowerSource(crate::world::blocks::sandbox::PowerSource),
    PowerVoid(crate::world::blocks::sandbox::PowerVoid),
    PowerDiode(PowerDiode),
    Battery(Battery),
    PowerGenerator(PowerGenerator),
    SolarGenerator(SolarGenerator),
    ThermalGenerator(ThermalGenerator),
    ConsumeGenerator(ConsumeGenerator),
    HeaterGenerator(crate::world::blocks::power::HeaterGenerator),
    NuclearReactor(NuclearReactor),
    ImpactReactor(ImpactReactor),
    VariableReactor(VariableReactor),
    Duct(Duct),
    DuctJunction(DuctJunction),
    DuctRouter(DuctRouter),
    StackRouter(StackRouter),
    OverflowDuct(OverflowDuct),
    Unloader(Unloader),
    DirectionalUnloader(DirectionalUnloader),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LogisticsBlockKind {
    ItemSource,
    ItemVoid,
    LiquidSource,
    LiquidVoid,
    BeamNode,
    StackConveyor,
    MassDriver,
    LaunchPad,
    LandingPad,
    Accelerator,
    DirectionBridge,
    DuctBridge,
    DirectionLiquidBridge,
    ItemBridge,
    BufferedItemBridge,
    LiquidBridge,
    Conveyor,
    ArmoredConveyor,
    Router,
    Junction,
    OverflowGate,
    Sorter,
    Conduit,
    ArmoredConduit,
    LiquidBlock,
    LiquidRouter,
    LiquidJunction,
    Storage,
    Core,
    PowerNode,
    LongPowerNode,
    PowerSource,
    PowerVoid,
    PowerDiode,
    Battery,
    PowerGenerator,
    SolarGenerator,
    ThermalGenerator,
    ConsumeGenerator,
    HeaterGenerator,
    NuclearReactor,
    ImpactReactor,
    VariableReactor,
    Duct,
    DuctJunction,
    DuctRouter,
    StackRouter,
    OverflowDuct,
    Unloader,
    DirectionalUnloader,
}

#[derive(Debug, Clone)]
pub enum LogisticsState {
    ItemSource(crate::world::blocks::sandbox::ItemSourceBuild),
    ItemVoid(crate::world::blocks::sandbox::ItemVoidBuild),
    LiquidSource(crate::world::blocks::sandbox::LiquidSourceBuild),
    LiquidVoid,
    BeamNode(crate::world::blocks::power::BeamNodeBuild),
    StackConveyor(StackConveyorBuild),
    MassDriver(MassDriverBuild),
    LaunchPad(LaunchPadBuild),
    LandingPad(LandingPadBuild),
    Accelerator(AcceleratorBuild),
    DirectionBridge(DirectionBridgeBuild),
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
    LiquidBlock,
    LiquidRouter,
    LiquidJunction,
    Storage {
        linked_core: Option<crate::world::BuildingRef>,
    },
    Core(CoreBuild),
    PowerNode,
    LongPowerNode(crate::world::blocks::power::LongPowerNodeBuild),
    PowerVoid,
    PowerDiode,
    Battery,
    PowerGenerator(GeneratorBuild),
    SolarGenerator(GeneratorBuild),
    ThermalGenerator(ThermalGeneratorBuild),
    ConsumeGenerator(ConsumeGeneratorBuild),
    HeaterGenerator(crate::world::blocks::power::HeaterGeneratorBuild),
    NuclearReactor(NuclearReactorBuild),
    ImpactReactor(ImpactReactorBuild),
    VariableReactor(VariableReactorBuild),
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
    pub definitions: BTreeMap<u64, Definition<LogisticsBlock>>,
    /// Built-in transport/campaign bases whose init waits for all content declarations
    /// and mod field assignments, just like ContentLoader's global init pass.
    pub(crate) pending_content_initialization: Vec<crate::ctype::ContentRef>,
    pub mass_driver_bullets: BTreeMap<u64, ContentId>,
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
    pub clear_items_after_read: BTreeSet<u64>,
    pub editor: bool,
    pub power_environment: PowerEnvironment,
    pub power_events: Vec<PowerEvent>,
    pub pending_power_autolinks: BTreeSet<TilePosition>,
    pub allow_core_unloaders: bool,
    /// Control.lastDamagedCore is the original receiver, even if its tile is recaptured.
    pub last_damaged_core: Option<crate::world::BuildingRef>,
    /// CoreBlock.itemTaken requires the campaign SectorInfo service; its
    /// synchronous consumer is part of the campaign runtime context wiring.
    pub item_taken_events: Vec<(TilePosition, ContentId)>,
}

impl LogisticsRuntime {
    /// RotBlock dispatch for distribution buildings whose continuous rotation
    /// is kept in subclass state instead of Building.rotation.
    pub fn build_rotation(&self, building: &Building) -> Option<f32> {
        match self.states.get_ref(&building.reference) {
            Some(LogisticsState::MassDriver(state)) => Some(
                crate::world::blocks::rot_block::RotBlock::build_rotation(state, building),
            ),
            _ => None,
        }
    }

    pub fn definition(
        &self,
        reference: &crate::ctype::ContentRef,
    ) -> Option<std::cell::Ref<'_, LogisticsBlock>> {
        self.definitions
            .get(&reference.object_id())
            .map(Definition::borrow)
    }
    pub fn definition_handle(
        &self,
        reference: &crate::ctype::ContentRef,
    ) -> Option<Definition<LogisticsBlock>> {
        self.definitions.get(&reference.object_id()).cloned()
    }
    pub fn create_payload_state(
        &self,
        block: &Block,
        item_count: usize,
        random: &mut crate::arc::math::Rand,
    ) -> Option<LogisticsState> {
        let definition = self.definitions.get(&block.reference().object_id())?;
        Some(definition.borrow().state(item_count, random))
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
    pub fn read_state_for<R: Read>(
        &mut self,
        reference: &crate::world::BuildingRef,
        block: &crate::ctype::ContentRef,
        input: &mut R,
        revision: i8,
    ) -> io::Result<bool> {
        if !self.definitions.contains_key(&block.object_id()) {
            return Ok(false);
        }
        let state = self.states.get_ref_mut(reference).unwrap();
        state.read_saved(input, revision as u8)?;
        if matches!(state, LogisticsState::OverflowGate) {
            self.clear_items_after_read.insert(reference.object_id());
        }
        Ok(true)
    }

    pub fn write_state_for<W: Write>(
        &self,
        reference: &crate::world::BuildingRef,
        output: &mut W,
    ) -> io::Result<Option<u8>> {
        let Some(state) = self.states.get_ref(reference) else {
            return Ok(None);
        };
        let revision = state.write_saved(output)?;
        Ok(Some(revision))
    }
}

impl LogisticsBlock {
    pub(crate) fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        match self {
            Self::Conveyor(config) | Self::ArmoredConveyor(config) => {
                for reference in [&config.junction_replacement, &config.bridge_replacement]
                    .into_iter()
                    .flatten()
                {
                    visitor(reference);
                }
            }
            Self::Duct(config) => {
                for reference in [&config.junction_replacement, &config.bridge_replacement]
                    .into_iter()
                    .flatten()
                {
                    visitor(reference);
                }
            }
            Self::Conduit(config) | Self::ArmoredConduit(config) => {
                for reference in [
                    &config.junction_replacement,
                    &config.bridge_replacement,
                    &config.rot_bridge_replacement,
                ]
                .into_iter()
                .flatten()
                {
                    visitor(reference);
                }
            }
            Self::Accelerator(config) => visitor(&config.launch_block),
            Self::Battery(config) => {
                if let Some(drawer) = &config.drawer {
                    drawer.visit_block_refs(visitor);
                }
            }
            _ => {
                if let Some(generator) = self.power_generator() {
                    generator.drawer.visit_block_refs(visitor);
                }
            }
        }
    }
    pub(crate) fn kind(&self) -> LogisticsBlockKind {
        match self {
            Self::ItemSource(..) => LogisticsBlockKind::ItemSource,
            Self::ItemVoid(..) => LogisticsBlockKind::ItemVoid,
            Self::LiquidSource(..) => LogisticsBlockKind::LiquidSource,
            Self::LiquidVoid(..) => LogisticsBlockKind::LiquidVoid,
            Self::BeamNode(..) => LogisticsBlockKind::BeamNode,
            Self::StackConveyor(..) => LogisticsBlockKind::StackConveyor,
            Self::MassDriver(..) => LogisticsBlockKind::MassDriver,
            Self::LaunchPad(..) => LogisticsBlockKind::LaunchPad,
            Self::LandingPad(..) => LogisticsBlockKind::LandingPad,
            Self::Accelerator(..) => LogisticsBlockKind::Accelerator,
            Self::DirectionBridge(..) => LogisticsBlockKind::DirectionBridge,
            Self::DuctBridge(..) => LogisticsBlockKind::DuctBridge,
            Self::DirectionLiquidBridge(..) => LogisticsBlockKind::DirectionLiquidBridge,
            Self::ItemBridge(..) => LogisticsBlockKind::ItemBridge,
            Self::BufferedItemBridge(..) => LogisticsBlockKind::BufferedItemBridge,
            Self::LiquidBridge(..) => LogisticsBlockKind::LiquidBridge,
            Self::Conveyor(..) => LogisticsBlockKind::Conveyor,
            Self::ArmoredConveyor(..) => LogisticsBlockKind::ArmoredConveyor,
            Self::Router(..) => LogisticsBlockKind::Router,
            Self::Junction(..) => LogisticsBlockKind::Junction,
            Self::OverflowGate(..) => LogisticsBlockKind::OverflowGate,
            Self::Sorter(..) => LogisticsBlockKind::Sorter,
            Self::Conduit(..) => LogisticsBlockKind::Conduit,
            Self::ArmoredConduit(..) => LogisticsBlockKind::ArmoredConduit,
            Self::LiquidBlock => LogisticsBlockKind::LiquidBlock,
            Self::LiquidRouter(..) => LogisticsBlockKind::LiquidRouter,
            Self::LiquidJunction => LogisticsBlockKind::LiquidJunction,
            Self::Storage(..) => LogisticsBlockKind::Storage,
            Self::Core(..) => LogisticsBlockKind::Core,
            Self::PowerNode(..) => LogisticsBlockKind::PowerNode,
            Self::LongPowerNode(..) => LogisticsBlockKind::LongPowerNode,
            Self::PowerSource(..) => LogisticsBlockKind::PowerSource,
            Self::PowerVoid(..) => LogisticsBlockKind::PowerVoid,
            Self::PowerDiode(..) => LogisticsBlockKind::PowerDiode,
            Self::Battery(..) => LogisticsBlockKind::Battery,
            Self::PowerGenerator(..) => LogisticsBlockKind::PowerGenerator,
            Self::SolarGenerator(..) => LogisticsBlockKind::SolarGenerator,
            Self::ThermalGenerator(..) => LogisticsBlockKind::ThermalGenerator,
            Self::ConsumeGenerator(..) => LogisticsBlockKind::ConsumeGenerator,
            Self::HeaterGenerator(..) => LogisticsBlockKind::HeaterGenerator,
            Self::NuclearReactor(..) => LogisticsBlockKind::NuclearReactor,
            Self::ImpactReactor(..) => LogisticsBlockKind::ImpactReactor,
            Self::VariableReactor(..) => LogisticsBlockKind::VariableReactor,
            Self::Duct(..) => LogisticsBlockKind::Duct,
            Self::DuctJunction(..) => LogisticsBlockKind::DuctJunction,
            Self::DuctRouter(..) => LogisticsBlockKind::DuctRouter,
            Self::StackRouter(..) => LogisticsBlockKind::StackRouter,
            Self::OverflowDuct(..) => LogisticsBlockKind::OverflowDuct,
            Self::Unloader(..) => LogisticsBlockKind::Unloader,
            Self::DirectionalUnloader(..) => LogisticsBlockKind::DirectionalUnloader,
        }
    }

    /// Java node subclasses inherit PowerNode except for their explicit overrides.
    pub fn power_node(&self) -> Option<&PowerNode> {
        match self {
            Self::PowerNode(node) => Some(node),
            Self::LongPowerNode(long) => Some(&long.node),
            Self::PowerSource(source) => Some(&source.node),
            _ => None,
        }
    }

    pub fn power_generator(&self) -> Option<&PowerGenerator> {
        match self {
            Self::PowerGenerator(config) => Some(config),
            Self::SolarGenerator(config) => Some(&config.generator),
            Self::ThermalGenerator(config) => Some(&config.generator),
            Self::ConsumeGenerator(config) => Some(&config.generator),
            Self::HeaterGenerator(config) => Some(&config.consumer.generator),
            Self::NuclearReactor(config) => Some(&config.generator),
            Self::ImpactReactor(config) => Some(&config.generator),
            Self::VariableReactor(config) => Some(&config.generator),
            _ => None,
        }
    }

    pub(crate) fn power_generator_mut(&mut self) -> Option<&mut PowerGenerator> {
        match self {
            Self::PowerGenerator(config) => Some(config),
            Self::SolarGenerator(config) => Some(&mut config.generator),
            Self::ThermalGenerator(config) => Some(&mut config.generator),
            Self::ConsumeGenerator(config) => Some(&mut config.generator),
            Self::HeaterGenerator(config) => Some(&mut config.consumer.generator),
            Self::NuclearReactor(config) => Some(&mut config.generator),
            Self::ImpactReactor(config) => Some(&mut config.generator),
            Self::VariableReactor(config) => Some(&mut config.generator),
            _ => None,
        }
    }

    pub fn direction_bridge(&self) -> Option<&DirectionBridge> {
        match self {
            Self::DirectionBridge(bridge) => Some(bridge),
            Self::DuctBridge(config) => Some(&config.bridge),
            Self::DirectionLiquidBridge(config) => Some(&config.bridge),
            _ => None,
        }
    }

    /// Constructor defaults, applied before content-specific overrides.
    pub fn apply(&self, block: &mut Block) {
        match self {
            Self::ItemSource(config) => config.apply(block),
            Self::ItemVoid(config) => config.apply(block),
            Self::BeamNode(config) => config.apply(block),
            Self::StackConveyor(config) => config.apply(block),
            Self::MassDriver(config) => config.apply(block),
            Self::LaunchPad(config) => config.apply(block),
            Self::LandingPad(config) => config.apply(block),
            Self::Accelerator(config) => config.apply(block),
            Self::DirectionBridge(config) => config.apply(block),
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
                block.ambient_sound = "loopConveyor".into();
                block.ambient_sound_volume = 0.0022;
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
            Self::LiquidBlock
            | Self::Conduit(_)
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
                    Self::LiquidBlock => {}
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
                        block.building_cache_layer =
                            crate::graphics::building_cache_layer::BuildingCacheLayer::Under;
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
            Self::LiquidSource(config) => config.apply(block),
            Self::LiquidVoid(config) => config.apply(block),
            Self::Storage(config) => {
                config.apply(block);
            }
            Self::Core(config) => config.apply(block),
            Self::PowerNode(config) => config.apply(block),
            Self::LongPowerNode(config) => config.apply(block),
            Self::PowerSource(config) => config.apply(block),
            Self::PowerVoid(config) => config.apply(block),
            Self::PowerDiode(config) => config.apply(block),
            Self::Battery(config) => config.apply(block),
            Self::PowerGenerator(config) => config.apply(block),
            Self::SolarGenerator(config) => config.apply(block),
            Self::ThermalGenerator(config) => config.apply(block),
            Self::ConsumeGenerator(config) => config.apply(block),
            Self::HeaterGenerator(config) => config.apply(block),
            Self::NuclearReactor(config) => config.apply(block),
            Self::ImpactReactor(config) => config.apply(block),
            Self::VariableReactor(config) => config.apply(block),
            Self::Duct(config) => config.apply(block),
            Self::DuctJunction(config) => config.apply(block),
            Self::DuctRouter(config) => config.apply(block),
            Self::StackRouter(config) => config.apply(block),
            Self::OverflowDuct(config) => config.apply(block),
        }
    }

    pub fn state(&self, item_count: usize, random: &mut crate::arc::math::Rand) -> LogisticsState {
        match self {
            Self::ItemSource(_) => {
                LogisticsState::ItemSource(crate::world::blocks::sandbox::ItemSourceBuild::default())
            }
            Self::ItemVoid(_) => LogisticsState::ItemVoid(
                crate::world::blocks::sandbox::ItemVoidBuild::new(item_count),
            ),
            Self::StackConveyor(_) => LogisticsState::StackConveyor(StackConveyorBuild::default()),
            Self::MassDriver(_) => LogisticsState::MassDriver(MassDriverBuild::default()),
            Self::LaunchPad(_) => LogisticsState::LaunchPad(LaunchPadBuild::default()),
            Self::LandingPad(_) => LogisticsState::LandingPad(LandingPadBuild::new(random)),
            Self::Accelerator(_) => LogisticsState::Accelerator(AcceleratorBuild::default()),
            Self::DirectionBridge(_) => {
                LogisticsState::DirectionBridge(DirectionBridgeBuild::default())
            }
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
            Self::LiquidBlock => LogisticsState::LiquidBlock,
            Self::LiquidRouter(_) => LogisticsState::LiquidRouter,
            Self::LiquidSource(_) => LogisticsState::LiquidSource(Default::default()),
            Self::LiquidVoid(_) => LogisticsState::LiquidVoid,
            Self::LiquidJunction => LogisticsState::LiquidJunction,
            Self::Storage(_) => LogisticsState::Storage { linked_core: None },
            Self::Core(_) => LogisticsState::Core(CoreBuild::new(0)),
            Self::PowerNode(_) | Self::PowerSource(_) => LogisticsState::PowerNode,
            Self::LongPowerNode(_) => LogisticsState::LongPowerNode(Default::default()),
            Self::PowerVoid(_) => LogisticsState::PowerVoid,
            Self::BeamNode(_) => {
                LogisticsState::BeamNode(crate::world::blocks::power::BeamNodeBuild::default())
            }
            Self::PowerDiode(_) => LogisticsState::PowerDiode,
            Self::Battery(_) => LogisticsState::Battery,
            Self::PowerGenerator(_) => LogisticsState::PowerGenerator(GeneratorBuild::default()),
            Self::SolarGenerator(_) => LogisticsState::SolarGenerator(GeneratorBuild::default()),
            Self::ThermalGenerator(_) => {
                LogisticsState::ThermalGenerator(ThermalGeneratorBuild::default())
            }
            Self::ConsumeGenerator(_) => {
                LogisticsState::ConsumeGenerator(ConsumeGeneratorBuild::default())
            }
            Self::HeaterGenerator(_) => LogisticsState::HeaterGenerator(
                crate::world::blocks::power::HeaterGeneratorBuild::default(),
            ),
            Self::NuclearReactor(_) => {
                LogisticsState::NuclearReactor(NuclearReactorBuild::default())
            }
            Self::ImpactReactor(_) => LogisticsState::ImpactReactor(ImpactReactorBuild::default()),
            Self::VariableReactor(_) => {
                LogisticsState::VariableReactor(VariableReactorBuild::default())
            }
        }
    }
    pub fn init(&mut self, block: &mut Block) {
        match self {
            Self::BeamNode(config) => config.init(block),
            Self::LandingPad(config) => config.init(block),
            Self::DirectionBridge(config) => config.init(block),
            Self::DuctBridge(config) => config.bridge.init(block),
            Self::DirectionLiquidBridge(config) => config.bridge.init(block),
            Self::ItemBridge(config) => config.init(block),
            Self::BufferedItemBridge(config) => config.bridge.init(block),
            Self::LiquidBridge(config) => config.bridge.init(block),
            Self::PowerNode(config) => config.init(block),
            Self::LongPowerNode(config) => config.node.init(block),
            Self::PowerSource(config) => config.node.init(block),
            Self::Battery(config) => config.init(),
            Self::ThermalGenerator(config) => config.init(block),
            Self::ConsumeGenerator(config) => config.init(block),
            Self::HeaterGenerator(config) => config.init(block),
            Self::NuclearReactor(config) => config.init(block),
            Self::ImpactReactor(config) => config.init(block),
            Self::VariableReactor(config) => {
                config.lights_region = format!("{}-lights", block.name)
            }
            Self::DuctJunction(config) => config.init(block),
            _ => {}
        }
    }
}

impl World {
    pub fn finish_logistics_read_for(&mut self, reference: &crate::world::BuildingRef) {
        if matches!(
            self.logistics.states.get_ref(reference),
            Some(LogisticsState::Duct(_) | LogisticsState::StackConveyor(_))
        ) {
            let current = world_power_building(self, reference)
                .items
                .as_ref()
                .unwrap()
                .first();
            match self.logistics.states.get_ref_mut(reference).unwrap() {
                LogisticsState::Duct(state) => state.current = current,
                LogisticsState::StackConveyor(state) => state.last_item = current,
                _ => unreachable!(),
            }
        }
        if self
            .logistics
            .clear_items_after_read
            .remove(&reference.object_id())
        {
            world_power_building_mut(self, reference)
                .items
                .as_mut()
                .unwrap()
                .clear();
        }
    }
    pub fn register_logistics_block(
        &mut self,
        reference: &crate::ctype::ContentRef,
        mut definition: LogisticsBlock,
    ) {
        definition.apply(self.blocks.resolve_mut(reference));
        if let LogisticsBlock::Accelerator(config) = &mut definition {
            let requirements = self
                .blocks
                .resolve(&config.launch_block)
                .requirements
                .clone();
            config.init(
                self.blocks.resolve_mut(reference),
                &requirements,
                self.item_count,
            );
        }
        definition.init(self.blocks.resolve_mut(reference));
        self.logistics.definitions.insert(
            reference.object_id(),
            Definition::new(reference.clone(), definition),
        );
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
        let object_id = b.block.object_id();
        if let Some(definition) = self.logistics.definitions.get(&object_id) {
            let state = definition.borrow().state(self.item_count, &mut self.rng);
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
            let block = self.blocks.resolve(&building.block);
            graph.add_building(building, block);
            graph.check_add();
            self.logistics.graphs.insert(graph.id(), graph);
            self.logistics.power_production.insert(position, 0.0);
            if !self.is_generating() {
                self.logistics.pending_power_autolinks.insert(position);
            }
        }
    }

    /// Membership cleanup after Core's source onRemoved already ran with GameState.
    pub fn logistics_removed_after_core(
        &mut self,
        reference: &crate::world::BuildingRef,
    ) -> Option<LogisticsState> {
        let building = self
            .buildings
            .values()
            .find(|building| building.object_ref() == *reference)
            .unwrap();
        let position = building.tile;
        if let Some(power) = building.power.as_ref() {
            let id = power.graph;
            let mut graph = self.logistics.graphs.remove(&id).unwrap();
            for branch in graph.remove(self, reference, 1.0) {
                self.logistics.graphs.insert(branch.id(), branch);
            }
            self.logistics.retired_graphs.insert(id, graph);
        }
        self.finish_logistics_removed(position, reference)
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
            let reference = building.object_ref();
            let branches = graph.remove(
                &mut DetachedPowerWorld {
                    world: self,
                    building,
                },
                &reference,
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

    pub fn logistics_proximity_changed(
        &mut self,
        position: TilePosition,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let reference = self.current_build_ref(position).unwrap();
        self.building_proximity_added_ref(&reference, access, frame);
        self.building_proximity_updated_ref(&reference, access, frame);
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
        let definition = self.logistics.definitions[&building.block.object_id()].clone();
        let definition_body = definition.borrow();
        let LogisticsBlock::Unloader(config) = &*definition_body else {
            unreachable!("UnloaderBuild belongs to Unloader");
        };
        let candidates =
            UnloaderBuild::proximity_candidates(config, self, access, frame, receiver, None, None);
        drop(definition_body);
        let LogisticsState::Unloader(state) =
            state_refs::state_mut(self, access, receiver, None, None).unwrap()
        else {
            unreachable!("UnloaderBuild owns its original subtype state");
        };
        state.possible_blocks.extend(candidates);
    }
    pub fn building_proximity_updated_ref_dispatch(
        &mut self,
        reference: &crate::world::BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        use crate::world::blocks::defense::block_unit_world::{
            resolve_building, resolve_building_mut,
        };
        resolve_building_mut(self, access, reference, None, None).no_sleep();
        crate::world::blocks::logic::runtime::LogicRuntime::proximity_update_ref(
            self, access, reference, None, None,
        );
        ProductionRuntime::proximity_updated_ref(self, reference, access, frame);
        crate::world::blocks::payloads::PayloadRuntime::proximity_updated_ref(
            self, reference, access, frame,
        );
        let object_id = resolve_building(self, access, reference, None, None)
            .block
            .object_id();
        if matches!(
            self.logistics
                .definitions
                .get(&object_id)
                .map(Definition::borrow)
                .as_deref(),
            Some(LogisticsBlock::PowerSource(_))
        ) {
            crate::world::blocks::defense::block_unit_world::check_allow_update(
                self, access, frame, reference, None, None,
            );
        }

        if matches!(
            self.logistics
                .definitions
                .get(&object_id)
                .map(Definition::borrow)
                .as_deref(),
            Some(LogisticsBlock::StackConveyor(_))
        ) {
            StackConveyor::on_proximity_update_ref(self, reference, access, frame);
            return;
        }
        if matches!(
            self.logistics
                .definitions
                .get(&object_id)
                .map(Definition::borrow)
                .as_deref(),
            Some(LogisticsBlock::Unloader(_))
        ) {
            self.unloader_proximity_updated_with_context(reference, access, frame);
            return;
        }
        super::generic_proximity::on_proximity_update(self, reference, access, frame);
    }
    pub fn building_proximity_added_ref(
        &mut self,
        reference: &crate::world::BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        self.power_proximity_added_ref(reference, access, frame);
        crate::world::blocks::logic::runtime::LogicRuntime::proximity_added_ref(
            self, access, reference, None, None,
        );
        let building = crate::world::blocks::defense::block_unit_world::resolve_building(
            self, access, reference, None, None,
        );
        let attribute = self
            .logistics
            .definition(&building.block)
            .as_deref()
            .and_then(|definition| match definition {
                LogisticsBlock::ThermalGenerator(config) => Some(config.attribute),
                _ => None,
            });
        if let Some(attribute) = attribute {
            let block = self.resolve_block(&building.block);
            let offset = -(block.size - 1) / 2;
            let mut sum = 0.0;
            for dx in 0..block.size {
                for dy in 0..block.size {
                    let tile = self.tiles.getn(
                        building.tile_x() + offset + dx,
                        building.tile_y() + offset + dy,
                    );
                    let deep = self.floor(&tile.floor).is_some_and(|floor| floor.is_deep());
                    if !(!block.floating && !block.placeable_liquid && deep) {
                        sum += self.resolve_block(&tile.floor).attributes.get(attribute);
                    }
                }
            }
            let LogisticsState::ThermalGenerator(state) =
                super::state_refs::state_mut(self, access, reference, None, None).unwrap()
            else {
                unreachable!()
            };
            state.sum = sum;
        }
    }

    pub fn update_logistics(
        &mut self,
        delta: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.update_power_graphs_ref(delta, access);
        self.update_logistics_buildings(delta, combat, access, frame)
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
            .contains_key(&self.build_at(position).unwrap().block.object_id())
        {
            return Ok(());
        }
        let b = self.build_at(position).unwrap();
        let id = b.block.clone();
        if b.sleeping || (!b.enabled && self.resolve_block(&id).no_update_disabled) {
            return Ok(());
        }
        let receiver = b.object_ref();
        let definition = self.logistics.definitions[&id.object_id()].clone();
        let kind = definition.borrow().kind();
        match kind {
            LogisticsBlockKind::ItemSource => {
                return crate::world::blocks::sandbox::item_runtime::update(
                    self, combat, access, frame, &receiver, delta,
                );
            }
            // The base classes inherit BuildingComp.updateTile; only their
            // subclasses transfer contents or change productionEfficiency.
            LogisticsBlockKind::DirectionBridge
            | LogisticsBlockKind::PowerGenerator
            | LogisticsBlockKind::ItemVoid
            | LogisticsBlockKind::LiquidBlock
            | LogisticsBlockKind::LiquidVoid
            | LogisticsBlockKind::PowerSource
            | LogisticsBlockKind::PowerVoid => return Ok(()),
            LogisticsBlockKind::LiquidSource => {
                let LogisticsState::LiquidSource(state) =
                    self.logistics.states.get_ref(&receiver).unwrap()
                else {
                    unreachable!()
                };
                let source = state.source;
                return crate::world::blocks::sandbox::LiquidSource::update(
                    self, combat, access, frame, &receiver, source, None, None,
                );
            }
            LogisticsBlockKind::LongPowerNode => {
                let linked = !b.power.as_ref().unwrap().links.is_empty();
                let LogisticsState::LongPowerNode(state) =
                    self.logistics.states.get_ref_mut(&receiver).unwrap()
                else {
                    unreachable!()
                };
                state.update_links(linked, delta);
                return Ok(());
            }
            LogisticsBlockKind::BeamNode => {
                crate::world::blocks::power::beam_node::update(self, access, &receiver);
                return Ok(());
            }
            LogisticsBlockKind::Duct => {
                return transport_update_refs::duct(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::Router => {
                return transport_update_refs::router(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::Conveyor | LogisticsBlockKind::ArmoredConveyor => {
                return transport_update_refs::conveyor(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::DuctJunction => {
                return transport_update_refs::duct_junction(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::StackConveyor => {
                return transport_update_refs::stack_conveyor(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::DuctBridge => {
                return transport_update_refs::duct_bridge(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::Unloader => {
                return transport_update_refs::unloader(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::DirectionalUnloader => {
                return transport_update_refs::directional_unloader(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::Junction => {
                return transport_update_refs::junction(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                );
            }
            LogisticsBlockKind::StackRouter => {
                return transport_update_refs::stack_router(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                );
            }
            LogisticsBlockKind::ItemBridge
            | LogisticsBlockKind::LiquidBridge
            | LogisticsBlockKind::BufferedItemBridge => {
                return transport_update_refs::item_bridge(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::DuctRouter | LogisticsBlockKind::OverflowDuct => {
                return transport_update_refs::routing_duct(
                    self,
                    combat,
                    access,
                    frame,
                    &receiver,
                    &definition,
                    delta,
                );
            }
            LogisticsBlockKind::DirectionLiquidBridge => {
                let (range, timer) = match &*definition.borrow() {
                    LogisticsBlock::DirectionLiquidBridge(config) => {
                        (config.bridge.range, config.timer_flow)
                    }
                    _ => unreachable!(),
                };
                return crate::world::blocks::liquid::update_refs::direction_bridge(
                    self, combat, access, frame, &receiver, range, timer as usize, delta,
                );
            }
            LogisticsBlockKind::Conduit | LogisticsBlockKind::ArmoredConduit => {
                let (leaks, timer) = match &*definition.borrow() {
                    LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
                        (config.leaks, config.timer_flow)
                    }
                    _ => unreachable!(),
                };
                return crate::world::blocks::liquid::update_refs::conduit(
                    self, combat, access, frame, &receiver, leaks, timer as usize, delta,
                );
            }
            LogisticsBlockKind::LiquidRouter => {
                return LiquidRouterBuild::update_ref(self, combat, access, frame, &receiver);
            }
            LogisticsBlockKind::ThermalGenerator => {
                return self.update_thermal_generator_ref(combat, access, frame, &receiver, delta);
            }
            LogisticsBlockKind::LandingPad => {
                return crate::world::blocks::campaign::landing_runtime::update(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlockKind::ConsumeGenerator | LogisticsBlockKind::HeaterGenerator => {
                return crate::world::blocks::power::consume_runtime::update(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlockKind::MassDriver => {
                return super::mass_driver_runtime::update(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlockKind::NuclearReactor => {
                return crate::world::blocks::power::reactor_runtime::update_nuclear(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlockKind::VariableReactor => {
                return crate::world::blocks::power::variable_runtime::update(
                    self, combat, access, frame, &receiver, delta,
                );
            }
            LogisticsBlockKind::ImpactReactor => {
                return crate::world::blocks::power::reactor_runtime::update_impact(
                    self, combat, access, frame, position, delta,
                );
            }
            LogisticsBlockKind::LaunchPad => self.update_launch_pad(position, delta, frame),
            LogisticsBlockKind::Accelerator => {
                let config = definition.borrow();
                let LogisticsBlock::Accelerator(config) = &*config else {
                    unreachable!()
                };
                let LogisticsState::Accelerator(state) =
                    self.logistics.states.get_ref_mut(&receiver).unwrap()
                else {
                    unreachable!()
                };
                state.update(config, &self.buildings[&receiver.id()], delta);
            }
            LogisticsBlockKind::Core => {
                let LogisticsState::Core(state) =
                    self.logistics.states.get_ref_mut(&receiver).unwrap()
                else {
                    unreachable!()
                };
                state.update(delta);
                self.blocks.resolve_mut(&id).configurable = frame.state.rules.core_build_and_config;
            }
            LogisticsBlockKind::SolarGenerator => {
                let enabled = b.enabled;
                let config = definition.borrow();
                let LogisticsBlock::SolarGenerator(config) = &*config else {
                    unreachable!()
                };
                let LogisticsState::SolarGenerator(state) =
                    self.logistics.states.get_ref_mut(&receiver).unwrap()
                else {
                    unreachable!()
                };
                config.update(state, enabled, &self.logistics.power_environment);
            }
            LogisticsBlockKind::PowerDiode => PowerDiode::update(self, position),
            _ => {}
        }
        Ok(())
    }

    pub fn transfer_liquid(
        &mut self,
        source: TilePosition,
        destination: TilePosition,
        liquid: ContentId,
        amount: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> f32 {
        let next = self.build_at(destination).unwrap();
        let flow = (self.resolve_block(&next.block).liquid_capacity
            - next.liquids.as_ref().unwrap().get(liquid))
        .min(amount);
        if LiquidWorldView::accept_liquid(self, destination, source, liquid) {
            if !ProductionRuntime::handle_incineration(self, destination, true, frame) {
                let id = self.build_at(destination).unwrap().id;
                let building = self.buildings.get_mut(&id).unwrap();
                if matches!(
                    self.logistics.definition(&building.block).as_deref(),
                    Some(LogisticsBlock::LiquidVoid(_))
                ) {
                    crate::world::blocks::sandbox::LiquidVoid::handle_liquid(
                        building, liquid, flow,
                    );
                } else if !self.defense.turrets.handle_liquid(building, liquid, flow) {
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
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> f32 {
        let destination = LiquidWorldView::liquid_destination(self, destination, source, liquid);
        let a = self.build_at(source).unwrap();
        let b = self.build_at(destination).unwrap();
        let ab = self.resolve_block(&a.block);
        let bb = self.resolve_block(&b.block);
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
                if !ProductionRuntime::handle_incineration(self, destination, true, frame) {
                    let id = self.build_at(destination).unwrap().id;
                    let building = self.buildings.get_mut(&id).unwrap();
                    if matches!(
                        self.logistics.definition(&building.block).as_deref(),
                        Some(LogisticsBlock::LiquidVoid(_))
                    ) {
                        crate::world::blocks::sandbox::LiquidVoid::handle_liquid(
                            building, liquid, flow,
                        );
                    } else if !self.defense.turrets.handle_liquid(building, liquid, flow) {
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
}

impl super::TransportWorldView for World {
    fn building(&self, position: TilePosition) -> &Building {
        self.build_at(position).unwrap()
    }
    fn same_at(&self, object: TilePosition, tile: TilePosition) -> bool {
        self.build_at(object).unwrap().tile == tile
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block {
        self.resolve_block(reference)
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
    fn facing_direction(&self, source: TilePosition, destination: TilePosition) -> i32 {
        let a = self.resolve_tile(self.build_at(source).unwrap().tile_ref());
        let b = self.resolve_tile(self.build_at(destination).unwrap().tile_ref());
        edges::get_facing_edge_tile(self, a, b).relative_to(b.x as i32, b.y as i32) as i32
    }
}

impl LiquidWorldView for World {
    fn building(&self, position: TilePosition) -> &Building {
        self.build_at(position).unwrap()
    }
    fn logistics(&self) -> &LogisticsRuntime {
        &self.logistics
    }
    fn nearby(&self, position: TilePosition, direction: i32) -> Option<TilePosition> {
        let [x, y] =
            super::generic_proximity::adjacent_position(self.build_at(position)?, direction)?;
        self.build(x, y).map(|building| building.tile)
    }
    fn relative_direction(&self, source: TilePosition, destination: TilePosition) -> i32 {
        let a = self.build_at(source).unwrap();
        let b = self.build_at(destination).unwrap();
        self.tile_at(a.tile).unwrap().absolute_relative_to(
            b.tile_x(),
            b.tile_y(),
            self.resolve_block(&a.block).size,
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
            return self.resolve_block(&b.block).has_liquids
                && state.accept_liquid(&config, self, destination, source, liquid);
        }
        match self.logistics.states.get(&destination) {
            Some(LogisticsState::DirectionLiquidBridge(state)) => {
                let definition = self.logistics.definitions[&b.block.object_id()].clone();
                let definition_body = definition.borrow();
                let LogisticsBlock::DirectionLiquidBridge(config) = &*definition_body else {
                    unreachable!()
                };
                config.accept_liquid(state, self, destination, source, liquid)
            }
            Some(LogisticsState::Conduit(state)) => {
                if matches!(
                    self.logistics.definition(&b.block).as_deref(),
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
            Some(LogisticsState::LiquidVoid) => self.build_at(destination).unwrap().enabled,
            Some(LogisticsState::LiquidRouter) => {
                LiquidRouterBuild::accept_liquid(self, destination, liquid)
            }
            _ => b.accept_liquid(self.resolve_block(&b.block), liquid),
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
    fn move_liquid_forward(
        &mut self,
        position: TilePosition,
        leaks: bool,
        liquid: ContentId,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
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
            self.move_liquid(position, destination, liquid, frame);
        } else if leaks
            && !self.resolve_block(&next.block).solid
            && !self.resolve_block(&next.block).has_liquids
        {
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
    fn flow_timer(&mut self, position: TilePosition, interval: f32) -> bool {
        let time = self.time;
        let block = &self.build_at(position).unwrap().block;
        let index = match &*self.logistics.definitions[&block.object_id()].borrow() {
            LogisticsBlock::Conduit(config) | LogisticsBlock::ArmoredConduit(config) => {
                config.timer_flow
            }
            LogisticsBlock::DirectionLiquidBridge(config) => config.timer_flow,
            _ => unreachable!(),
        };
        self.build_at_mut(position)
            .unwrap()
            .timer(index as usize, interval, time)
    }
}

/// Canonical body lookup for power operations whose owners are in World.
/// Unit-carried graph updates use the actual UnitCombatAccess adapter instead.
pub(crate) fn world_power_payload<'a>(
    world: &'a World,
    reference: &crate::world::BuildingRef,
) -> Option<&'a crate::world::blocks::payloads::BuildPayload> {
    use crate::world::building_ref::{find_in_build_payload, find_in_state};
    world
        .retired_buildings
        .values()
        .find_map(|payload| find_in_build_payload(payload, reference))
        .or_else(|| {
            world
                .payloads
                .states
                .values()
                .find_map(|state| find_in_state(state, reference))
        })
}

pub(crate) fn world_power_building<'a>(
    world: &'a World,
    reference: &crate::world::BuildingRef,
) -> &'a Building {
    if let Some(building) = world
        .buildings
        .get(&reference.id())
        .filter(|build| build.reference == *reference)
    {
        return building;
    }
    &world_power_payload(world, reference).unwrap().build
}

pub(crate) fn world_power_building_mut<'a>(
    world: &'a mut World,
    reference: &crate::world::BuildingRef,
) -> &'a mut Building {
    use crate::world::building_ref::{find_in_build_payload_mut, find_in_state_mut};
    if world
        .buildings
        .get(&reference.id())
        .is_some_and(|build| build.reference == *reference)
    {
        return world.buildings.get_mut(&reference.id()).unwrap();
    }
    if let Some(payload) = world
        .retired_buildings
        .values_mut()
        .find_map(|payload| find_in_build_payload_mut(payload, reference))
    {
        return &mut payload.build;
    }
    &mut world
        .payloads
        .states
        .values_mut()
        .find_map(|state| find_in_state_mut(state, reference))
        .unwrap()
        .build
}

pub(crate) fn world_power_logistics<'a>(
    world: &'a World,
    reference: &crate::world::BuildingRef,
) -> Option<&'a LogisticsState> {
    world.logistics.states.get_ref(reference).or_else(|| {
        world_power_payload(world, reference).and_then(|payload| payload.logistics.as_deref())
    })
}

fn world_power_payload_state<'a>(
    world: &'a World,
    building: &Building,
) -> &'a crate::world::blocks::payloads::runtime::PayloadState {
    if let Some(payload) = world_power_payload(world, &building.reference) {
        payload.payloads.as_deref().unwrap()
    } else {
        // The actual live/detached body still owns its registered subclass state.
        &world.payloads.states[&building.id]
    }
}

impl PowerWorld for World {
    fn building(&self, reference: &crate::world::BuildingRef) -> &Building {
        world_power_building(self, reference)
    }
    fn building_mut(&mut self, reference: &crate::world::BuildingRef) -> &mut Building {
        world_power_building_mut(self, reference)
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block {
        self.resolve_block(reference)
    }
    fn power_production(&self, reference: &crate::world::BuildingRef) -> f32 {
        power_production_of(self, world_power_building(self, reference))
    }
    fn requested_power(&self, reference: &crate::world::BuildingRef) -> f32 {
        requested_power_of(self, world_power_building(self, reference))
    }
    fn cheating(&self, reference: &crate::world::BuildingRef) -> bool {
        self.logistics
            .cheating_teams
            .contains(&world_power_building(self, reference).team)
    }
    fn power_connections(
        &self,
        reference: &crate::world::BuildingRef,
    ) -> Vec<crate::world::BuildingRef> {
        power_connections_of(self, world_power_building(self, reference), None)
    }
}

pub(crate) fn power_production_of(world: &World, building: &Building) -> f32 {
    if world
        .payloads
        .definitions
        .contains_key(&building.block.object_id())
    {
        if let Some(production) = world
            .payloads
            .payload_power_production(building, world_power_payload_state(world, building))
        {
            return production;
        }
    }
    if let Some(definition) = world.logistics.definition(&building.block) {
        if let Some(production) = world_power_logistics(world, &building.reference)
            .unwrap()
            .generated_power(&definition, building)
        {
            return production;
        }
    }
    // BuildingComp.getPowerProduction's inherited implementation.
    0.0
}

pub(crate) fn requested_power_of(world: &World, building: &Building) -> f32 {
    if let Some(demand) = ProductionRuntime::requested_power(world, building, || {
        world_power_payload(world, &building.reference)
    }) {
        return demand;
    }
    if matches!(
        world
            .defense
            .blocks
            .get(&building.block.object_id())
            .map(Definition::borrow)
            .as_deref(),
        Some(crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(_))
    ) {
        let state = world_power_payload(world, &building.reference)
            .and_then(|p| p.defense.as_ref())
            .and_then(|p| p.defense.as_ref())
            .or_else(|| world.defense.states.get(&building.id))
            .unwrap();
        let crate::world::blocks::defense::runtime::DefenseState::RepairTurret(state) = state
        else {
            unreachable!()
        };
        let power = world
            .resolve_block(&building.block)
            .cons_power
            .as_ref()
            .unwrap()
            .power();
        return power.requested_power(building, power.repair_demand(building, state));
    }
    if matches!(
        world
            .defense
            .blocks
            .get(&building.block.object_id())
            .map(Definition::borrow)
            .as_deref(),
        Some(crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(_))
    ) {
        let state = world_power_payload(world, &building.reference)
            .and_then(|p| p.defense.as_ref())
            .and_then(|p| p.defense.as_ref())
            .or_else(|| world.defense.states.get(&building.id))
            .unwrap();
        let crate::world::blocks::defense::runtime::DefenseState::RepairTower(state) = state else {
            unreachable!()
        };
        return world
            .resolve_block(&building.block)
            .cons_power
            .as_ref()
            .unwrap()
            .power()
            .requested_power(building, state.should_consume());
    }

    if world
        .cargo
        .definitions
        .contains_key(&building.block.object_id())
    {
        let body = world.cargo.state_ref(&building.reference);
        return world
            .resolve_block(&building.block)
            .cons_power
            .as_ref()
            .unwrap()
            .power()
            .requested_power(building, body.borrow().should_consume(building));
    }
    if world
        .payloads
        .definitions
        .contains_key(&building.block.object_id())
    {
        if let Some(requested) = world.payloads.payload_requested_power(
            building,
            world_power_payload_state(world, building),
            &world.blocks,
        ) {
            return requested;
        }
    }
    let should_consume = match (
        world.logistics.definition(&building.block).as_deref(),
        world_power_logistics(world, &building.reference),
    ) {
        (Some(LogisticsBlock::LaunchPad(config)), Some(LogisticsState::LaunchPad(state))) => {
            state.should_consume(config)
        }
        (_, Some(state)) => state.should_consume(building),
        _ => building.should_consume(),
    };
    world
        .resolve_block(&building.block)
        .cons_power
        .as_ref()
        .unwrap()
        .power()
        .requested_power(building, should_consume)
}

pub(crate) fn power_connections_of(
    world: &World,
    building: &Building,
    detached: Option<&Building>,
) -> Vec<crate::world::BuildingRef> {
    let resolve = |reference: &crate::world::BuildingRef| match detached {
        Some(original) if original.reference == *reference => original,
        _ => world_power_building(world, reference),
    };
    let block = world.resolve_block(&building.block);
    let Some(power) = building.power.as_ref() else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for reference in &building.proximity {
        let other = resolve(reference);
        let other_block = world.resolve_block(&other.block);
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
            && !power.links.contains(&other.pos())
        {
            result.push(reference.clone());
        }
    }
    // PowerModule.links is the original integer position sequence, unlike proximity.
    for &link in &power.links {
        if let Some(reference) = world.current_build_ref(link) {
            let other = resolve(&reference);
            if other.power.is_some() && other.team == building.team {
                result.push(reference);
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
    fn building(&self, reference: &crate::world::BuildingRef) -> &Building {
        if *reference == self.building.reference {
            self.building
        } else {
            world_power_building(self.world, reference)
        }
    }
    fn building_mut(&mut self, reference: &crate::world::BuildingRef) -> &mut Building {
        if *reference == self.building.reference {
            self.building
        } else {
            world_power_building_mut(self.world, reference)
        }
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block {
        self.world.resolve_block(reference)
    }
    fn power_production(&self, reference: &crate::world::BuildingRef) -> f32 {
        power_production_of(self.world, self.building(reference))
    }
    fn requested_power(&self, reference: &crate::world::BuildingRef) -> f32 {
        requested_power_of(self.world, self.building(reference))
    }
    fn cheating(&self, reference: &crate::world::BuildingRef) -> bool {
        self.world
            .logistics
            .cheating_teams
            .contains(&self.building(reference).team)
    }
    fn power_connections(
        &self,
        reference: &crate::world::BuildingRef,
    ) -> Vec<crate::world::BuildingRef> {
        power_connections_of(self.world, self.building(reference), Some(self.building))
    }
}
