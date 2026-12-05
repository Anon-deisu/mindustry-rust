// Source: core/src/mindustry/entities/comp/BuildingComp.java (retained object references)
// Source: core/src/mindustry/world/Tile.java (original tile/build ownership)
//! Trial deletion over canonical retired owners. Identity handles are counted,
//! never copied while calculating roots; source-visible references root the same bodies.
use crate::world::blocks::{
    payloads::{
        BuildPayload, Payload,
        runtime::{PayloadSlot, PayloadState},
    },
    units::{CargoState, CargoStateRef},
};
use crate::{
    core::World,
    ctype::ContentRef,
    entities::{Unit, UnitRef, UnitWorld},
    io::type_io::Object,
    world::{Block, Building, BuildingRef, Definition, Tile},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Node {
    Block(u64),
    Building(u64),
    Unit(u64),
    Tile(u64),
    PowerGraph(i32),
    Shared(u8, usize),
}
#[derive(Default)]
struct Entry {
    references: usize,
    owner: usize,
    incoming: usize,
    rooted: bool,
    edges: Vec<Node>,
}
#[derive(Default)]
pub(crate) struct Graph {
    nodes: BTreeMap<Node, Entry>,
    scanned_power: BTreeSet<i32>,
}
impl Graph {
    fn object(&mut self, node: Node, references: usize) {
        let entry = self.nodes.entry(node).or_default();
        entry.references = references;
        entry.owner = 1;
    }
    pub(crate) fn edge(&mut self, from: Node, to: Node) {
        self.nodes.entry(from).or_default().edges.push(to);
        self.nodes.entry(to).or_default().incoming += 1;
    }
    fn root(&mut self, node: Node) {
        self.nodes.entry(node).or_default().rooted = true;
    }
    fn ownership(&mut self, owner: Node, child: Node) {
        // Java owns child payloads in the forward direction only. A surviving
        // child is moved into a canonical retired slot when its owner is swept.
        self.nodes.entry(owner).or_default().edges.push(child);
        self.nodes.entry(child).or_default();
    }
    pub(crate) fn shared(&mut self, from: Node, key: Node, references: usize) -> bool {
        let first = self
            .nodes
            .get(&key)
            .is_none_or(|entry| entry.references == 0);
        self.edge(from, key);
        self.nodes.get_mut(&key).unwrap().references = references;
        first
    }
    pub(crate) fn unit(&mut self, from: Node, target: &UnitRef) {
        self.edge(from, Node::Unit(target.object_id()));
    }
    pub(crate) fn building(&mut self, from: Node, target: &BuildingRef) {
        self.edge(from, Node::Building(target.object_id()));
    }
    pub(crate) fn block(&mut self, from: Node, target: &ContentRef) {
        self.edge(from, Node::Block(target.object_id()));
    }
    fn reachable(&self) -> BTreeSet<Node> {
        let mut pending: Vec<Node> = self
            .nodes
            .iter()
            .filter_map(|(&key, e)| (e.rooted || e.references > e.owner + e.incoming).then_some(key))
            .collect();
        let mut marked = BTreeSet::new();
        while let Some(key) = pending.pop() {
            if marked.insert(key) {
                pending.extend(self.nodes[&key].edges.iter().copied());
            }
        }
        marked
    }
}

// These allocation tags share the namespace used by retained_logic and cargo.
const CONFIGURATION: u8 = 7;
const DEFINITION: u8 = 8;
const BUILD_PLAN: u8 = 9;

pub(crate) fn scan_type_io_object(g: &mut Graph, owner: Node, object: &Object) {
    match object {
        Object::Block(reference) | Object::BlockTechNode(reference) => g.block(owner, reference),
        Object::Objects(objects) => {
            for object in objects {
                scan_type_io_object(g, owner, object);
            }
        }
        Object::Null
        | Object::Integer(_)
        | Object::Long(_)
        | Object::Float(_)
        | Object::String(_)
        | Object::StringUtf16(_)
        | Object::Content(..)
        | Object::IntSeq(_)
        | Object::Point2(_)
        | Object::Point2Array(_)
        | Object::TechNode(..)
        | Object::Boolean(_)
        | Object::Double(_)
        | Object::Building(_)
        | Object::LAccess(_)
        | Object::Bytes(_)
        | Object::Booleans(_)
        | Object::Unit(_)
        | Object::Vec2Array(_)
        | Object::Vec2(_)
        | Object::Team(_)
        | Object::Ints(_)
        | Object::UnitCommand(_) => {}
    }
}

fn scan_config(g: &mut Graph, owner: Node, config: &Rc<Object>) {
    let node = Node::Shared(CONFIGURATION, Rc::as_ptr(config) as usize);
    if g.shared(owner, node, Rc::strong_count(config)) {
        scan_type_io_object(g, node, config);
    }
}

fn scan_block(g: &mut Graph, block: &Block) {
    let node = Node::Block(block.object_id());
    g.object(node, block.reference_count());
    block.stats.visit_block_refs(&mut |reference| g.block(node, reference));
    for content in &block.database_tabs {
        if let crate::ctype::ContentValue::Block(reference) = content {
            g.block(node, reference);
        }
    }
    if let Some(config) = &block.last_config {
        scan_config(g, node, config);
    }
    if let Some(crate::world::blocks::legacy::LegacyDefinition::UnitFactory {
        replacement: Some(replacement),
    }) = &block.legacy
    {
        g.block(node, replacement);
    }
}

fn scan_definition<T>(
    g: &mut Graph,
    definition: &Definition<T>,
    visit: impl FnOnce(&T, &mut Graph, Node),
) {
    let owner = Node::Block(definition.object_id());
    let node = Node::Shared(DEFINITION, definition.allocation_id());
    // The map owns one Rc handle. The allocation owns exactly one ContentRef,
    // regardless of the number of outside handles to this original definition.
    if g.shared(owner, node, definition.reference_count()) {
        g.block(node, definition.content_ref());
        visit(&definition.borrow(), g, node);
    }
}

fn scan_tile(g: &mut Graph, tile: &Tile) {
    let node = Node::Tile(tile.object_id());
    g.object(node, tile.reference_count());
    for block in [&tile.block, &tile.floor, &tile.overlay] {
        g.block(node, block);
    }
    if let Some(build) = &tile.build {
        g.building(node, build);
    }
}
fn scan_building(g: &mut Graph, build: &Building) {
    let node = Node::Building(build.object_id);
    g.object(node, build.reference.reference_count());
    g.block(node, &build.block);
    if let Some(tile) = build.tile_ref_opt() {
        g.edge(node, Node::Tile(tile.object_id()));
    }
    for other in &build.proximity {
        g.building(node, other);
    }
    if let Some(power) = &build.power {
        g.ownership(node, Node::PowerGraph(power.graph));
    }
}
fn scan_unit(g: &mut Graph, unit: &Unit) {
    let node = Node::Unit(unit.object_id);
    g.object(node, unit.reference.reference_count());
    if let Some(power) = &unit.payload_power {
        g.ownership(node, Node::PowerGraph(power.id()));
        scan_power_graph(g, power);
    }
    for floor in unit.last_drown_floor.iter()
        .chain(unit.crawl.iter().flat_map(|crawl| crawl.last_deep_floor.iter()))
        .chain(unit.legs.iter().flat_map(|legs| legs.last_deep_floor.iter()))
    {
        g.block(node, floor);
    }
    for build in [&unit.target_dummy_building, &unit.tether_building]
        .into_iter()
        .flatten()
    {
        g.building(node, build);
    }
    for payload in &unit.payloads {
        scan_payload(g, node, payload);
    }
    for plan in &unit.plans {
        let shared = Node::Shared(BUILD_PLAN, plan.allocation_id());
        if g.shared(node, shared, plan.reference_count()) {
            let plan = plan.borrow();
            if let Some(block) = &plan.block {
                g.block(shared, block);
            }
            if let Some(config) = &plan.config {
                scan_config(g, shared, config);
            }
        }
    }
}
fn scan_payload(g: &mut Graph, owner: Node, payload: &Payload) {
    match payload {
        Payload::Build(payload) => {
            g.ownership(owner, Node::Building(payload.build.object_id));
            scan_build_payload(g, payload);
        }
        Payload::Unit(payload) => {
            let node = Node::Unit(payload.unit.object_id);
            g.ownership(owner, node);
            scan_unit(g, &payload.unit);
            if let Some(controller) = &payload.controller_state {
                scan_controller(g, node, controller);
            }
        }
    }
}
fn scan_cargo(g: &mut Graph, owner: Node, cargo: &CargoStateRef) {
    let key = Node::Shared(0, Rc::as_ptr(cargo) as usize);
    if g.shared(owner, key, Rc::strong_count(cargo)) {
        match &*cargo.borrow() {
            CargoState::Loader(loader) => {
                if let Some(unit) = &loader.unit {
                    g.unit(key, unit);
                }
            }
            CargoState::UnloadPoint(_) => {}
        }
    }
}
fn scan_build_payload(g: &mut Graph, payload: &BuildPayload) {
    let node = Node::Building(payload.build.object_id);
    scan_building(g, &payload.build);
    if let Some(state) = &payload.cargo {
        scan_cargo(g, node, state);
    }
    if let Some(state) = &payload.construction {
        for block in [&state.current, &state.previous] {
            g.block(node, block);
        }
        if let Some(config) = &state.last_config {
            scan_config(g, node, config);
        }
        if let Some(builder) = &state.last_builder {
            g.unit(node, builder);
        }
        for build in &state.prev_build {
            g.building(node, build);
        }
    }
    if let Some(state) = &payload.production {
        if let crate::world::blocks::production::runtime::ProductionState::BeamDrill(state) =
            &state.state
        {
            for target in state.facing.facing.iter().flatten() {
                g.edge(node, Node::Tile(target.tile.object_id()));
            }
        }
    }
    if let Some(state) = &payload.payloads {
        scan_payload_state(g, node, state);
    }
    if let Some(state) = &payload.defense {
        scan_defense(g, node, state);
    }
    if let Some(state) = &payload.logistics {
        scan_logistics(g, node, state);
    }
    if let Some(state) = &payload.logic {
        super::retained_logic::scan_logic(g, node, state);
    }
}
fn scan_payload_state(g: &mut Graph, node: Node, state: &PayloadState) {
    use crate::world::blocks::{
        payloads::{extra_runtime::PayloadExtraState, payload_mass_driver::PayloadDriverReference},
        units::runtime::UnitState,
    };
    for slot in PayloadSlot::ALL {
        if let Some(payload) = state.payload_in_slot(slot) {
            scan_payload(g, node, payload);
        }
    }
    match state {
        PayloadState::Conveyor(s) => {
            if let Some(build) = &s.next {
                g.building(node, build);
            }
        }
        PayloadState::Router(s) => {
            if let Some(crate::world::blocks::payloads::PayloadContent::Block(reference)) =
                &s.sorted
            {
                g.block(node, reference);
            }
            if let Some(build) = &s.conveyor.next {
                g.building(node, build);
            }
        }
        PayloadState::Producer(s) => {
            if let Some(reference) = &s.recipe {
                g.block(node, reference);
            }
        }
        PayloadState::Extra(PayloadExtraState::Source(s)) => {
            if let Some(reference) = &s.config_block {
                g.block(node, reference);
            }
        }
        PayloadState::Units(UnitState::Assembler(s)) => {
            s.blocks.visit_block_refs(&mut |reference| g.block(node, reference));
            for unit in &s.units {
                g.unit(node, unit);
            }
            for build in &s.modules {
                g.building(node, build);
            }
        }
        PayloadState::Units(UnitState::AssemblerModule(s)) => {
            if let Some(build) = &s.link {
                g.building(node, build);
            }
        }
        PayloadState::Extra(PayloadExtraState::MassDriver(s)) => {
            if let Some(build) = &s.last_other {
                g.building(node, build);
            }
            for build in &s.waiting_shooters {
                g.building(node, build);
            }
            match &s.rec_payload {
                Some(PayloadDriverReference::Build(build)) => g.building(node, build),
                Some(PayloadDriverReference::Unit(unit)) => g.unit(node, unit),
                None => {}
            }
        }
        PayloadState::Block(_)
        | PayloadState::Void(_)
        | PayloadState::Loader(_)
        | PayloadState::Unloader(_)
        | PayloadState::Units(UnitState::Factory(_) | UnitState::Reconstructor(_))
        | PayloadState::Extra(PayloadExtraState::Deconstructor(_)) =>
            {}
    }
}
fn scan_defense(
    g: &mut Graph,
    node: Node,
    state: &crate::world::blocks::defense::runtime::DefensePayloadState,
) {
    use crate::world::blocks::defense::runtime::DefenseState;
    match &state.defense {
        Some(DefenseState::RepairTurret(s)) => {
            if let Some(target) = &s.target { g.unit(node, target); }
        }
        Some(DefenseState::RepairTower(s)) => {
            for target in &s.targets { g.unit(node, target); }
        }
        Some(DefenseState::Door(s)) => {
            let chain = Node::Shared(6, Rc::as_ptr(&s.chained) as usize);
            if g.shared(node, chain, Rc::strong_count(&s.chained)) {
                for build in s.chained.borrow().iter() {
                    g.building(chain, build);
                }
            }
        }
        Some(DefenseState::Regen(s)) => {
            for build in &s.targets {
                g.building(node, build);
            }
        }
        Some(DefenseState::TargetDummy(s)) => {
            if let Some(unit) = &s.unit {
                g.unit(node, unit);
            }
        }
        Some(
            DefenseState::AutoDoor(_)
            | DefenseState::ShockMine(_)
            | DefenseState::Radar(_)
            | DefenseState::BaseShield(_)
            | DefenseState::Shockwave(_)
            | DefenseState::Wall { .. }
            | DefenseState::ShieldWall { .. }
            | DefenseState::Mend { .. }
            | DefenseState::Overdrive { .. }
            | DefenseState::Force { .. },
        )
        | None => {}
    }
    if let Some(tractor) = &state.tractor {
        if let Some(unit) = &tractor.target {
            g.unit(node, unit);
        }
    }
    if let Some(turret) = &state.turret {
        if let crate::world::blocks::defense::turrets::turret::TurretSpecialState::PayloadAmmo(state) =
            &turret.special
        {
            state.payloads.visit_block_refs(&mut |reference| g.block(node, reference));
        }
    }
}
fn scan_logistics(
    g: &mut Graph,
    node: Node,
    state: &crate::world::blocks::distribution::runtime::LogisticsState,
) {
    use crate::world::blocks::distribution::runtime::LogisticsState;
    match state {
        LogisticsState::Storage {
            linked_core: Some(build),
        } => g.building(node, build),
        LogisticsState::MassDriver(s) => {
            for build in &s.waiting_shooters {
                g.building(node, build);
            }
        }
        LogisticsState::Unloader(s) => {
            for entry in &s.possible_blocks {
                g.building(node, &entry.building);
            }
        }
        LogisticsState::Duct(s) => {
            for reference in [&s.next, &s.previous].into_iter().flatten() { g.building(node, reference); }
        }
        LogisticsState::Conveyor(s) => {
            for reference in [&s.next, &s.next_conveyor].into_iter().flatten() { g.building(node, reference); }
        }
        LogisticsState::BeamNode(s) => {
            for reference in s.links.iter().flatten() {
                g.building(node, reference);
            }
            for reference in s.dests.iter().flatten() {
                g.edge(node, Node::Tile(reference.object_id()));
            }
        }
        LogisticsState::ItemSource(_)
        | LogisticsState::ItemVoid(_)
        | LogisticsState::LiquidSource(_)
        | LogisticsState::LiquidVoid
        | LogisticsState::StackConveyor(_)
        | LogisticsState::LaunchPad(_)
        | LogisticsState::LandingPad(_)
        | LogisticsState::Accelerator(_)
        | LogisticsState::DuctBridge(_)
        | LogisticsState::DirectionLiquidBridge(_)
        | LogisticsState::ItemBridge(_)
        | LogisticsState::BufferedItemBridge(_)
        | LogisticsState::LiquidBridge(_)
        | LogisticsState::Router(_)
        | LogisticsState::Junction(_)
        | LogisticsState::OverflowGate
        | LogisticsState::Sorter(_)
        | LogisticsState::Conduit(_)
        | LogisticsState::LiquidRouter
        | LogisticsState::LiquidBlock
        | LogisticsState::LiquidJunction
        | LogisticsState::Storage { linked_core: None }
        | LogisticsState::Core(_)
        | LogisticsState::PowerNode
        | LogisticsState::LongPowerNode(_)
        | LogisticsState::PowerVoid
        | LogisticsState::PowerDiode
        | LogisticsState::Battery
        | LogisticsState::SolarGenerator(_)
        | LogisticsState::ThermalGenerator(_)
        | LogisticsState::ConsumeGenerator(_)
        | LogisticsState::HeaterGenerator(_)
        | LogisticsState::NuclearReactor(_)
        | LogisticsState::ImpactReactor(_)
        | LogisticsState::VariableReactor(_)
        | LogisticsState::DuctJunction(_)
        | LogisticsState::DuctRouter(_)
        | LogisticsState::StackRouter(_)
        | LogisticsState::OverflowDuct(_)
        | LogisticsState::DirectionalUnloader(_) => {}
    }
}
fn scan_controller(g: &mut Graph, node: Node, controller: &crate::ai::types::ControllerState) {
    use crate::ai::types::{
        ControllerState,
        command_ai::CommandPosition,
        command_target::CommandTarget,
        logic_ai::ExecutionCache,
    };
    match controller {
        ControllerState::Command(ai) => {
            for target in ai.attack_target.iter().chain(ai.command_queue.iter().filter_map(|entry| {
                match entry {
                    CommandPosition::Target(target) => Some(target),
                    CommandPosition::Position(_) => None,
                }
            })) {
                match target {
                    CommandTarget::Unit(unit) => g.unit(node, unit),
                    CommandTarget::Building(building) => g.building(node, building),
                }
            }
        }
        ControllerState::Cargo(ai) => {
            if let Some(build) = &ai.unload_target {
                g.building(node, build);
            }
        }
        ControllerState::Logic(ai) => {
            for cache in ai.execution_cache.values() {
                if let ExecutionCache::Radar(Some(unit)) = cache {
                    g.unit(node, unit);
                }
            }
        }
        ControllerState::Base(_)
        | ControllerState::Ground(_)
        | ControllerState::Flying(_)
        | ControllerState::Missile(_)
        | ControllerState::Hug(_)
        | ControllerState::Suicide(_)
        | ControllerState::Boost(_)
        | ControllerState::NoAI(_)
        | ControllerState::Repair(_)
        | ControllerState::Defender(_)
        | ControllerState::FlyingFollow(_)
        | ControllerState::Miner(_)
        | ControllerState::Assembler(_) => {}
    }
}

// PowerModule.graph is an original object reference represented by its canonical
// graph ID. Its semantic ownership edge must not be counted as an Rc handle.
fn scan_power_graph(g: &mut Graph, power: &crate::world::blocks::power::PowerGraph) {
    let node = Node::PowerGraph(power.id());
    if power.updater_active {
        g.root(node);
    }
    if !g.scanned_power.insert(power.id()) {
        return;
    }
    g.nodes.entry(node).or_default();
    // Each sequence owns a distinct handle, even when the same Building occurs
    // in all and producers/consumers/batteries.
    for list in [&power.all, &power.producers, &power.consumers, &power.batteries] {
        for building in list {
            g.building(node, building);
        }
    }
}
fn root_active_building_power(g: &mut Graph, building: &Building) {
    if let Some(power) = &building.power {
        g.root(Node::PowerGraph(power.graph));
    }
}
fn root_active_unit_power(g: &mut Graph, unit: &Unit) {
    if let Some(power) = &unit.payload_power {
        scan_power_graph(g, power);
        g.root(Node::PowerGraph(power.id()));
    }
    for payload in &unit.payloads {
        root_active_payload_power(g, payload);
    }
}
fn root_active_payload_power(g: &mut Graph, payload: &Payload) {
    match payload {
        Payload::Build(payload) => {
            root_active_building_power(g, &payload.build);
            if let Some(state) = &payload.payloads {
                root_active_payload_state_power(g, state);
            }
        }
        Payload::Unit(payload) => root_active_unit_power(g, &payload.unit),
    }
}
fn root_active_payload_state_power(g: &mut Graph, state: &PayloadState) {
    for slot in PayloadSlot::ALL {
        if let Some(payload) = state.payload_in_slot(slot) {
            root_active_payload_power(g, payload);
        }
    }
}
fn preserve_unit_power(world: &mut World, live: &BTreeSet<Node>, unit: &mut Unit) {
    if let Some(power) = unit.payload_power.take() {
        if live.contains(&Node::PowerGraph(power.id())) {
            // A rooted Building can retain its original graph after the Unit
            // owner dies. Move the same graph body, never clear its member lists.
            world.logistics.retired_graphs.insert(power.id(), power);
        }
    }
}

/// Called after every detached simulation owner has returned to its canonical slot.
pub(crate) fn collect(world: &mut World, units: &mut UnitWorld) {
    let mut graph = Graph::default();
    for block in world.blocks.objects() {
        scan_block(&mut graph, block);
    }
    for block in world.blocks.active() {
        graph.root(Node::Block(block.object_id()));
    }
    for definition in world.logistics.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            use crate::world::blocks::distribution::runtime::LogisticsBlock;
            let last_build = match definition {
                LogisticsBlock::ItemBridge(bridge) => bridge.last_build.as_ref(),
                LogisticsBlock::BufferedItemBridge(bridge) => bridge.bridge.last_build.as_ref(),
                LogisticsBlock::LiquidBridge(bridge) => bridge.bridge.last_build.as_ref(),
                _ => None,
            };
            if let Some(building) = last_build {
                graph.building(owner, building);
            }
        });
    }
    for definition in world.production.blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.defense.blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.defense.turrets.blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.defense.turrets.point_blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.defense.turrets.tractor_blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.payloads.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.cargo.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.processors.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.environment.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for power in world.logistics.graphs.values().chain(world.logistics.retired_graphs.values()) {
        scan_power_graph(&mut graph, power);
    }
    for building in world.buildings.values() {
        root_active_building_power(&mut graph, building);
    }
    for state in world.payloads.states.values() {
        root_active_payload_state_power(&mut graph, state);
    }
    for unit in units.units.values() {
        root_active_unit_power(&mut graph, unit);
    }
    for unit in units.block_units.values() {
        root_active_unit_power(&mut graph, &unit.unit);
    }

    for tile in world.tiles.retired.values() {
        scan_tile(&mut graph, tile);
    }
    for payload in world.retired_buildings.values() {
        scan_build_payload(&mut graph, payload);
    }
    for unit in units.retired_units.values() {
        scan_unit(&mut graph, unit);
    }
    for (&object, controller) in &units.retired_controllers {
        scan_controller(&mut graph, Node::Unit(object), controller);
    }
    for batch in units.ai.queued_commands.values() {
        for unit in batch.borrow().iter() {
            graph.root(Node::Unit(unit.object_id()));
        }
    }
    crate::world::blocks::power::placement_callbacks::visit_retained_graphs(|id| {
        graph.root(Node::PowerGraph(id));
    });
    let live = graph.reachable();
    world.logistics.graphs.retain(|id, _| live.contains(&Node::PowerGraph(*id)));
    world.logistics.retired_graphs.retain(|id, _| live.contains(&Node::PowerGraph(*id)));
    world
        .tiles
        .retired
        .retain(|object, _| live.contains(&Node::Tile(*object)));
    let dead_buildings: Vec<_> = world
        .retired_buildings
        .keys()
        .copied()
        .filter(|id| !live.contains(&Node::Building(*id)))
        .collect();
    let dead_units: Vec<_> = units
        .retired_units
        .keys()
        .copied()
        .filter(|id| !live.contains(&Node::Unit(*id)))
        .collect();
    for object in dead_buildings {
        let payload = world.retired_buildings.remove(&object).unwrap();
        preserve_children(world, units, &live, Payload::Build(payload));
    }
    for object in dead_units {
        let mut unit = units.retired_units.remove(&object).unwrap();
        preserve_unit_power(world, &live, &mut unit);
        for payload in unit.payloads.drain(..) {
            preserve_children(world, units, &live, payload);
        }
    }
    units
        .retired_controllers
        .retain(|object, _| units.retired_units.contains_key(object));
    world
        .cargo
        .state_refs
        .borrow_mut()
        .retain(|_, state| state.strong_count() != 0);
    let live_blocks = live
        .iter()
        .filter_map(|node| match node {
            Node::Block(object) => Some(*object),
            _ => None,
        })
        .collect();
    // The base and every subtype allocation retire as one original content
    // object. Reused loader ordinals never select a body for this operation.
    for object in world.blocks.sweep_retired(&live_blocks) {
        world.logistics.definitions.remove(&object);
        world.production.blocks.remove(&object);
        world.defense.blocks.remove(&object);
        world.defense.turrets.blocks.remove(&object);
        world.defense.turrets.point_blocks.remove(&object);
        world.defense.turrets.tractor_blocks.remove(&object);
        world.payloads.definitions.remove(&object);
        world.cargo.definitions.remove(&object);
        world.processors.definitions.remove(&object);
        world.environment.definitions.remove(&object);
    }
}

fn preserve_children(
    world: &mut World,
    units: &mut UnitWorld,
    live: &BTreeSet<Node>,
    payload: Payload,
) {
    match payload {
        Payload::Build(mut payload) => {
            if live.contains(&Node::Building(payload.build.object_id)) {
                world
                    .retired_buildings
                    .insert(payload.build.object_id, payload);
            } else if let Some(state) = payload.payloads.as_mut() {
                for slot in PayloadSlot::ALL {
                    if let Some(child) = state.take_slot(slot) {
                        preserve_children(world, units, live, child);
                    }
                }
            }
        }
        Payload::Unit(mut payload) => {
            if live.contains(&Node::Unit(payload.unit.object_id)) {
                units.retain_removed_with_controller(*payload.unit, payload.controller_state);
            } else {
                preserve_unit_power(world, live, &mut payload.unit);
                for child in payload.unit.payloads.drain(..) {
                    preserve_children(world, units, live, child);
                }
            }
        }
    }
}
