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
            .filter_map(|(&key, e)| {
                (e.rooted || e.references > e.owner + e.incoming).then_some(key)
            })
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
const REQUIREMENT_ARRAY: u8 = 10;
const REQUIREMENT_STACK: u8 = 11;
const PRODUCER_REQUIREMENTS_CACHE: u8 = 12;
const PAYLOAD_SEQUENCE: u8 = 13;
const CONSUMER: u8 = 14;
const BLOCK_PLAN: u8 = 15;
const UNIT_GROUP: u8 = 16;

fn scan_consumer(g: &mut Graph, owner: Node, consumer: &crate::world::consumers::ConsumerRef) {
    use crate::world::consumers::Consumer;
    let node = Node::Shared(CONSUMER, consumer.allocation_id());
    // Each field/array slot owns one real handle, but the consumer allocation
    // owns its requirement arrays exactly once, including when shared by UI.
    if g.shared(owner, node, consumer.reference_count()) {
        match &*consumer.borrow() {
            Consumer::Items(value) => scan_requirement_array(g, node, &value.items, |_, _, _| {}),
            Consumer::Liquids(value) => {
                scan_requirement_array(g, node, &value.liquids, |_, _, _| {})
            }
            Consumer::Payloads(value) => {
                scan_requirement_array(g, node, &value.payloads, scan_payload_requirement)
            }
            Consumer::PayloadFilter(value) => {
                for content in &value.fitting {
                    if let crate::world::blocks::payloads::PayloadContent::Block(block) = content {
                        g.block(node, block);
                    }
                }
            }
            _ => {}
        }
    }
}

fn scan_requirement_array<T>(
    g: &mut Graph,
    owner: Node,
    array: &crate::world::consumers::RequirementArray<T>,
    visit: impl Fn(&T, &mut Graph, Node),
) {
    let array_node = Node::Shared(REQUIREMENT_ARRAY, array.allocation_id());
    if g.shared(owner, array_node, array.reference_count()) {
        for stack in array.borrow().iter() {
            let stack_node = Node::Shared(REQUIREMENT_STACK, stack.allocation_id());
            if g.shared(array_node, stack_node, stack.reference_count()) {
                visit(&stack.borrow(), g, stack_node);
            }
        }
    }
}

fn scan_payload_requirement(stack: &crate::type_::PayloadStack, g: &mut Graph, owner: Node) {
    if let crate::world::blocks::payloads::PayloadContent::Block(block) = &stack.item {
        g.block(owner, block);
    }
}

fn scan_stat_value(g: &mut Graph, owner: Node, value: &crate::world::meta::StatValue) {
    use crate::world::meta::{SpeedBoosterLiquids, StatValue};
    match value {
        StatValue::ItemFilter { consumer, .. }
        | StatValue::ItemEfficiency { consumer, .. }
        | StatValue::LiquidFilter { consumer, .. }
        | StatValue::LiquidEfficiency { consumer, .. } => scan_consumer(g, owner, consumer),
        StatValue::RequiredPayload { stack } => {
            let node = Node::Shared(REQUIREMENT_STACK, stack.allocation_id());
            if g.shared(owner, node, stack.reference_count()) {
                scan_payload_requirement(&stack.borrow(), g, node);
            }
        }
        StatValue::RequiredItems { stacks, .. } | StatValue::ItemBoosters { stacks, .. } => {
            scan_requirement_array(g, owner, stacks, |_, _, _| {});
        }
        StatValue::RequiredLiquids { stacks, .. } => {
            scan_requirement_array(g, owner, stacks, |_, _, _| {});
        }
        StatValue::Boosters { liquids, .. } | StatValue::SpeedBoosters { liquids, .. } => {
            match liquids {
                SpeedBoosterLiquids::Consumer(consumer) => scan_consumer(g, owner, consumer),
                SpeedBoosterLiquids::Block(block) => g.block(owner, block),
                SpeedBoosterLiquids::Static(_) => {}
            }
        }
        StatValue::UnitPlans { plans } => {
            for (_, _, items) in plans {
                scan_requirement_array(g, owner, items, |_, _, _| {});
            }
        }
        StatValue::AssemblerPlans { plans } => {
            for (_, _, payloads, items, liquids) in plans {
                scan_requirement_array(g, owner, payloads, scan_payload_requirement);
                scan_requirement_array(g, owner, items, |_, _, _| {});
                scan_requirement_array(g, owner, liquids, |_, _, _| {});
            }
        }
        StatValue::Sequence(values) => {
            for value in values {
                scan_stat_value(g, owner, value);
            }
        }
        _ => value.visit_block_refs(&mut |block| g.block(owner, block)),
    }
}

fn scan_unit_definition(
    g: &mut Graph,
    owner: Node,
    definition: &crate::world::blocks::units::UnitDefinition,
) {
    use crate::world::blocks::units::UnitDefinition;
    match definition {
        UnitDefinition::Factory(factory) => {
            for plan in &factory.plans {
                scan_requirement_array(g, owner, &plan.requirements, |_, _, _| {});
            }
        }
        UnitDefinition::Assembler(assembler) => {
            for plan in &assembler.plans {
                scan_requirement_array(g, owner, &plan.requirements, scan_payload_requirement);
                scan_requirement_array(g, owner, &plan.item_req, |_, _, _| {});
                scan_requirement_array(g, owner, &plan.liquid_req, |_, _, _| {});
            }
        }
        UnitDefinition::Block(_)
        | UnitDefinition::Reconstructor(_)
        | UnitDefinition::AssemblerModule(_) => {
            definition.visit_block_refs(&mut |block| g.block(owner, block));
        }
    }
}

fn scan_producer_requirement_cache(
    g: &mut Graph,
    owner: Node,
    producer: &crate::world::blocks::payloads::BlockProducer,
) {
    let node = Node::Shared(
        PRODUCER_REQUIREMENTS_CACHE,
        producer.requirements_cache_allocation_id(),
    );
    if g.shared(owner, node, producer.requirements_cache_reference_count()) {
        for (block, items) in producer.requirements_cache().iter() {
            g.block(node, block);
            scan_requirement_array(g, node, items, |_, _, _| {});
        }
    }
}

fn scan_payload_definition(
    g: &mut Graph,
    owner: Node,
    definition: &crate::world::blocks::payloads::PayloadDefinition,
) {
    use crate::world::blocks::payloads::PayloadDefinition;
    match definition {
        PayloadDefinition::Constructor(constructor) => {
            scan_producer_requirement_cache(g, owner, &constructor.producer);
            for block in &constructor.filter {
                g.block(owner, block);
            }
        }
        PayloadDefinition::SingleBlockProducer(producer) => {
            scan_producer_requirement_cache(g, owner, &producer.producer);
            g.block(owner, &producer.result);
        }
        PayloadDefinition::Units(units) => scan_unit_definition(g, owner, units),
        _ => definition.visit_block_refs(&mut |block| g.block(owner, block)),
    }
}

fn scan_payload_sequence(g: &mut Graph, owner: Node, sequence: &crate::type_::PayloadSeq) {
    let node = Node::Shared(PAYLOAD_SEQUENCE, sequence.allocation_id());
    if g.shared(owner, node, sequence.reference_count()) {
        sequence.visit_block_refs(&mut |block| g.block(node, block));
    }
}

pub(crate) fn scan_type_io_object(g: &mut Graph, owner: Node, object: &Object) {
    scan_type_io_object_with(g, owner, object, &|g, owner, reference| {
        g.building(owner, reference);
    });
}

/// readObjectBoxed arrays keep their nested BuildingBox positions, not Building handles.
pub(crate) fn scan_boxed_type_io_object(
    g: &mut Graph,
    owner: Node,
    object: &Object<ContentRef, crate::TilePosition>,
) {
    scan_type_io_object_with(g, owner, object, &|_, _, _| {});
}

fn scan_type_io_object_with<E>(
    g: &mut Graph,
    owner: Node,
    object: &Object<ContentRef, E>,
    building: &impl Fn(&mut Graph, Node, &E),
) {
    match object {
        Object::Block(reference) | Object::BlockTechNode(reference) => g.block(owner, reference),
        Object::Building(reference) => building(g, owner, reference),
        Object::Objects(objects) => {
            for object in objects {
                scan_type_io_object_with(g, owner, object, building);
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
    for consumers in [
        &block.consume_builder,
        &block.consumers,
        &block.optional_consumers,
        &block.non_optional_consumers,
        &block.update_consumers,
    ] {
        for consumer in consumers {
            scan_consumer(g, node, consumer);
        }
    }
    if let Some(consumer) = &block.cons_power {
        scan_consumer(g, node, consumer);
    }
    for category in block.stats.to_map().values() {
        for values in category.values() {
            for value in values {
                scan_stat_value(g, node, value);
            }
        }
    }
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
    if let Some(disabler) = &build.last_disabler {
        g.building(node, disabler);
    }
    if let Some(power) = &build.power {
        g.ownership(node, Node::PowerGraph(power.graph));
    }
}
fn scan_unit(g: &mut Graph, unit: &Unit) {
    let node = Node::Unit(unit.object_id);
    g.object(node, unit.reference.reference_count());
    if let Some(id) = unit.payload_power {
        g.ownership(node, Node::PowerGraph(id));
    }
    for floor in unit
        .last_drown_floor
        .iter()
        .chain(
            unit.crawl
                .iter()
                .flat_map(|crawl| crawl.last_deep_floor.iter()),
        )
        .chain(
            unit.legs
                .iter()
                .flat_map(|legs| legs.last_deep_floor.iter()),
        )
    {
        g.block(node, floor);
    }
    for build in [&unit.target_dummy_building, &unit.tether_building]
        .into_iter()
        .flatten()
    {
        g.building(node, build);
    }
    for segment in [&unit.parent_segment, &unit.child_segment, &unit.head_segment]
        .into_iter()
        .flatten()
    {
        g.unit(node, segment);
    }
    use crate::entities::units::unit_controller::UnitControllerKind;
    match &unit.controller {
        UnitControllerKind::Logic(Some(controller)) => g.building(node, controller),
        UnitControllerKind::Missile { shooter: Some(shooter) } => g.unit(node, shooter),
        _ => {}
    }
    for mount in &unit.mounts {
        if let Some(target) = &mount.target {
            scan_weapon_target(g, node, target);
        }
    }
    for payload in &unit.payloads {
        scan_payload(g, node, payload);
    }
    for plan in &unit.plans {
        if plan.is_null() {
            continue;
        }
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
            scan_payload_sequence(g, node, &s.blocks);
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
        | PayloadState::Units(
            UnitState::Block(_) | UnitState::Factory(_) | UnitState::Reconstructor(_),
        )
        | PayloadState::Extra(PayloadExtraState::Deconstructor(_)) => {}
    }
}
fn scan_block_plan(g: &mut Graph, node: Node, plan: &crate::game::teams::BlockPlanRef) {
    let shared = Node::Shared(BLOCK_PLAN, plan.allocation_id());
    if g.shared(node, shared, plan.reference_count()) {
        let plan = plan.borrow();
        g.block(shared, &plan.block);
        if let Some(config) = &plan.config {
            scan_config(g, shared, config);
        }
    }
}
fn scan_defense(
    g: &mut Graph,
    node: Node,
    state: &crate::world::blocks::defense::runtime::DefensePayloadState,
) {
    use crate::world::blocks::defense::runtime::DefenseState;
    match &state.defense {
        Some(DefenseState::BuildTurret(s)) => {
            g.unit(node, &s.unit);
            if let Some(unit) = &s.following {
                g.unit(node, unit);
            }
            if let Some(plan) = &s.last_plan {
                scan_block_plan(g, node, plan);
            }
        }
        Some(DefenseState::RepairTurret(s)) => {
            if let Some(target) = &s.target {
                g.unit(node, target);
            }
        }
        Some(DefenseState::RepairTower(s)) => {
            for target in &s.targets {
                g.unit(node, target);
            }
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
        if let Some(crate::world::blocks::defense::turrets::turret::TurretTargetId::Entity(
            target,
        )) = &turret.target
        {
            scan_weapon_target(g, node, target);
        }
        if let crate::world::blocks::defense::turrets::turret::TurretSpecialState::PayloadAmmo(
            state,
        ) = &turret.special
        {
            scan_payload_sequence(g, node, &state.payloads);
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
        LogisticsState::Router(s) => {
            if let Some(input) = &s.last_input {
                g.edge(node, Node::Tile(input.object_id()));
            }
        }
        LogisticsState::Duct(s) => {
            for reference in [&s.next, &s.previous].into_iter().flatten() {
                g.building(node, reference);
            }
        }
        LogisticsState::Conveyor(s) => {
            for reference in [&s.next, &s.next_conveyor].into_iter().flatten() {
                g.building(node, reference);
            }
        }
        LogisticsState::DirectionBridge(s)
        | LogisticsState::DuctBridge(crate::world::blocks::distribution::DuctBridgeBuild {
            bridge: s,
            ..
        })
        | LogisticsState::DirectionLiquidBridge(s) => {
            for reference in s.occupied.iter().flatten().chain(s.last_link.iter()) {
                g.building(node, reference);
            }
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
        | LogisticsState::ItemBridge(_)
        | LogisticsState::BufferedItemBridge(_)
        | LogisticsState::LiquidBridge(_)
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
        | LogisticsState::PowerGenerator(_)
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
fn scan_weapon_target(
    g: &mut Graph,
    owner: Node,
    target: &crate::entities::units::weapon_mount::WeaponTargetRef,
) {
    use crate::entities::units::weapon_mount::WeaponTargetRef;
    match target {
        WeaponTargetRef::Unit(unit) => g.unit(owner, unit),
        WeaponTargetRef::Building(building) => g.building(owner, building),
        // Bullet allocations remain owned by CombatWorld's pool/retained
        // collector. The stored EntityHandle itself retains the exact body;
        // it is not a Unit/Building edge in this graph.
        WeaponTargetRef::Bullet(_) | WeaponTargetRef::Position { .. } => {}
    }
}

fn scan_ai_targets(
    g: &mut Graph,
    owner: Node,
    ai: &crate::entities::units::ai_controller::AIController,
) {
    for target in ai.target.iter().chain(ai.bomber_target.iter()) {
        scan_weapon_target(g, owner, target);
    }
}

fn scan_builder_fields(g: &mut Graph, node: Node, ai: &crate::ai::types::BuilderAI) {
    use crate::ai::types::builder_ai::BuilderFallback;
    for unit in ai.following.iter().chain(ai.assist_following.iter()) {
        g.unit(node, unit);
    }
    if let Some(target) = &ai.enemy {
        scan_weapon_target(g, node, target);
    }
    if let Some(plan) = &ai.last_plan {
        scan_block_plan(g, node, plan);
    }
    if let Some(fallback) = &ai.fallback {
        scan_ai_targets(g, node, fallback.base());
        if let BuilderFallback::Prebuild(prebuild) = fallback {
            prebuild.visit_block_refs(&mut |block| g.block(node, block));
            if let Some(plan) = prebuild.last_plan_ref() {
                scan_block_plan(g, node, plan);
            }
        }
    }
}

fn scan_controller(g: &mut Graph, node: Node, controller: &crate::ai::types::ControllerState) {
    use crate::ai::types::{
        ControllerState, command_ai::CommandPosition, command_target::CommandTarget,
        logic_ai::ExecutionCache,
    };
    // Every stored field is a distinct reference, including two fields pointing
    // to the same object. Count each one so trial deletion subtracts the actual
    // internal references rather than keeping an unreachable target cycle alive.
    match controller {
        ControllerState::Base(ai) => scan_ai_targets(g, node, ai),
        ControllerState::Ground(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Flying(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Missile(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Hug(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Suicide(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Boost(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Defender(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Miner(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Assembler(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Builder(ai) => {
            scan_ai_targets(g, node, &ai.base);
            scan_builder_fields(g, node, ai);
        }
        ControllerState::Command(ai) => {
            scan_ai_targets(g, node, &ai.base);
            if let Some(group) = &ai.group {
                let shared = Node::Shared(UNIT_GROUP, Rc::as_ptr(group) as usize);
                if g.shared(node, shared, Rc::strong_count(group)) {
                    for member in &group.borrow().units {
                        g.unit(shared, member);
                    }
                }
            }
            if let Some(building) = &ai.target_build {
                g.building(node, building);
            }
            if let Some(nested) = &ai.command_controller {
                nested.visit_target_refs(&mut |target| scan_weapon_target(g, node, target));
                nested.visit_building_refs(&mut |building| g.building(node, building));
                if let Some(ai) = nested.builder() {
                    scan_builder_fields(g, node, ai);
                }
            }
            for target in ai
                .attack_target
                .iter()
                .chain(ai.command_queue.iter().filter_map(|entry| match entry {
                    CommandPosition::Target(target) => Some(target),
                    CommandPosition::Position(_) => None,
                }))
            {
                match target {
                    CommandTarget::Unit(unit) => g.unit(node, unit),
                    CommandTarget::Building(building) => g.building(node, building),
                }
            }
        }
        ControllerState::Cargo(ai) => {
            scan_ai_targets(g, node, &ai.base);
            if let Some(build) = &ai.unload_target {
                g.building(node, build);
            }
        }
        ControllerState::Logic(ai) => {
            scan_ai_targets(g, node, &ai.base);
            if let Some(target) = &ai.main_target {
                scan_weapon_target(g, node, target);
            }
            if let Some(processor) = &ai.controller {
                g.building(node, processor);
            }
            let shared = Node::Shared(BUILD_PLAN, ai.plan.allocation_id());
            if g.shared(node, shared, ai.plan.reference_count()) {
                let plan = ai.plan.borrow();
                if let Some(block) = &plan.block {
                    g.block(shared, block);
                }
                if let Some(config) = &plan.config {
                    scan_config(g, shared, config);
                }
            }
            for cache in ai.execution_cache.values() {
                match cache {
                    ExecutionCache::Locate(cache) => {
                        if let Some(building) = &cache.building {
                            g.building(node, building);
                        }
                    }
                    ExecutionCache::Radar(Some(unit)) => g.unit(node, unit),
                    ExecutionCache::Radar(None) => {}
                }
            }
        }
        ControllerState::Repair(ai) => {
            scan_ai_targets(g, node, &ai.base);
            if let Some(target) = &ai.avoid {
                scan_weapon_target(g, node, target);
            }
            if let Some(building) = &ai.damaged_target {
                g.building(node, building);
            }
        }
        ControllerState::FlyingFollow(ai) => {
            scan_ai_targets(g, node, &ai.flying.base);
            if let Some(target) = &ai.following {
                scan_weapon_target(g, node, target);
            }
            if let Some(fallback) = &ai.fallback {
                scan_ai_targets(g, node, &fallback.base);
            }
        }
        ControllerState::NoAI(_) => {}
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
    for list in [
        &power.all,
        &power.producers,
        &power.consumers,
        &power.batteries,
    ] {
        for building in list {
            g.building(node, building);
        }
    }
}
fn root_active_building_power(g: &mut Graph, building: &Building) {
    // A live or actively carried Building owns its internal BlockUnit even when
    // its subtype stores only the unit's ID (Turret and Router).
    g.root(Node::Building(building.object_id));
    if let Some(power) = &building.power {
        g.root(Node::PowerGraph(power.graph));
    }
}
fn root_active_unit_power(g: &mut Graph, unit: &Unit) {
    if let Some(id) = unit.payload_power {
        g.root(Node::PowerGraph(id));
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
            let generator = match definition {
                LogisticsBlock::ConsumeGenerator(generator) => Some(generator),
                LogisticsBlock::HeaterGenerator(generator) => Some(&generator.consumer),
                _ => None,
            };
            if let Some(generator) = generator {
                for consumer in [&generator.filter_item, &generator.filter_liquid]
                    .into_iter()
                    .flatten()
                {
                    scan_consumer(graph, owner, consumer);
                }
            }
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
            use crate::world::blocks::production::ProductionBlock;
            match definition {
                ProductionBlock::Separator(separator) => {
                    if let Some(consumer) = &separator.consumed_items {
                        scan_consumer(graph, owner, consumer);
                    }
                }
                ProductionBlock::WallCrafter(crafter) => {
                    if let Some(consumer) = &crafter.item_consumer {
                        scan_consumer(graph, owner, consumer);
                    }
                }
                _ => {}
            }
        });
    }
    for definition in world.defense.blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            if let crate::world::blocks::defense::runtime::DefenseBlock::Force(projector) =
                definition
            {
                for consumer in [&projector.item_consumer, &projector.coolant_consumer]
                    .into_iter()
                    .flatten()
                {
                    scan_consumer(graph, owner, consumer);
                }
            }
            if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(turret) =
                definition
            {
                if let Some(coolant) = &turret.base.coolant {
                    scan_consumer(graph, owner, coolant.consumer());
                }
            }
        });
    }
    for definition in world.defense.turrets.blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            if let Some(coolant) = &definition.coolant {
                scan_consumer(graph, owner, coolant.consumer());
            }
        });
    }
    for definition in world.defense.turrets.base_blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            if let Some(coolant) = &definition.coolant {
                scan_consumer(graph, owner, coolant.consumer());
            }
        });
    }
    for definition in world.defense.turrets.reload_blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            if let Some(coolant) = &definition.coolant {
                scan_consumer(graph, owner, coolant.consumer());
            }
        });
    }
    for definition in world.defense.turrets.point_blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            if let Some(coolant) = &definition.coolant {
                scan_consumer(graph, owner, coolant.consumer());
            }
        });
    }
    for definition in world.defense.turrets.tractor_blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            if let Some(coolant) = &definition.coolant {
                scan_consumer(graph, owner, coolant.consumer());
            }
        });
    }
    for definition in world.payloads.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            scan_payload_definition(graph, owner, definition);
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
    for power in world
        .logistics
        .graphs
        .values()
        .chain(world.logistics.retired_graphs.values())
    {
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
    for proxy in units.block_units.values() {
        let node = Node::Unit(proxy.unit.object_id);
        scan_unit(&mut graph, &proxy.unit);
        if let Some(building) = &proxy.tile {
            graph.building(node, building);
            graph.ownership(Node::Building(building.object_id()), node);
        }
        if let Some(controller) = units
            .ai
            .controllers
            .get(&proxy.unit.id)
            .filter(|controller| controller.bound_unit_object() == Some(proxy.unit.object_id))
        {
            scan_controller(&mut graph, node, controller);
        }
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
        for unit in &batch.borrow().units {
            graph.root(Node::Unit(unit.object_id()));
        }
    }
    crate::world::blocks::power::placement_callbacks::visit_retained_graphs(|id| {
        graph.root(Node::PowerGraph(id));
    });
    let live = graph.reachable();
    world
        .logistics
        .graphs
        .retain(|id, _| live.contains(&Node::PowerGraph(*id)));
    world
        .logistics
        .retired_graphs
        .retain(|id, _| live.contains(&Node::PowerGraph(*id)));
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
    let dead_block_units: Vec<_> = units
        .block_units
        .iter()
        .filter_map(|(&id, proxy)| {
            (!live.contains(&Node::Unit(proxy.unit.object_id))).then_some(id)
        })
        .collect();
    for object in dead_buildings {
        let payload = world.retired_buildings.remove(&object).unwrap();
        preserve_children(world, units, &live, Payload::Build(payload));
    }
    for object in dead_units {
        let mut unit = units.retired_units.remove(&object).unwrap();
        for payload in unit.payloads.drain(..) {
            preserve_children(world, units, &live, payload);
        }
    }
    for id in dead_block_units {
        let mut proxy = units.block_units.remove(&id).unwrap();
        if units
            .ai
            .controllers
            .get(&proxy.unit.id)
            .is_some_and(|controller| controller.bound_unit_object() == Some(proxy.unit.object_id))
        {
            units.ai.controllers.remove(&proxy.unit.id);
        }
        for payload in proxy.unit.payloads.drain(..) {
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
        world.defense.turrets.base_blocks.remove(&object);
        world.defense.turrets.reload_blocks.remove(&object);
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
                for child in payload.unit.payloads.drain(..) {
                    preserve_children(world, units, live, child);
                }
            }
        }
    }
}
