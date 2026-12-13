// Source: core/src/mindustry/entities/comp/BuildingComp.java (retained object references)
// Source: core/src/mindustry/world/Tile.java (original tile/build ownership)
//! Trial deletion over canonical retired owners. Identity handles are counted,
//! never copied while calculating roots; source-visible references root the same bodies.
use crate::world::blocks::{
    payloads::{
        BuildingOwnedState, Payload, PayloadRef, PayloadSeq,
        runtime::{PayloadSlot, PayloadState},
    },
    units::{CargoState, CargoStateRef},
};
use crate::{
    content::{TechNodeRef, TechTree},
    core::World,
    ctype::{ContentRef, ContentValue, UnlockableContent},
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
    Item(u64),
    Liquid(u64),
    Status(u64),
    Block(u64),
    UnitType(u64),
    TeamEntry(u64),
    TechNode(usize),
    Building(u64),
    Unit(u64),
    Player(usize),
    Tile(u64),
    PowerGraph(i32),
    Payload(usize),
    PayloadSeq(usize),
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
        // Semantic ownership does not add a Rust strong-reference handle.
        // Payload wrapper fields use counted reference edges instead.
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
    pub(crate) fn resource(&mut self, from: Node, target: &ContentRef) {
        match target.key().content_type {
            crate::ctype::ContentType::Item => self.item(from, target),
            crate::ctype::ContentType::Liquid => self.liquid(from, target),
            crate::ctype::ContentType::Status => self.status(from, target),
            _ => unreachable!(),
        }
    }
    pub(crate) fn item(&mut self, from: Node, target: &ContentRef) { self.edge(from, Node::Item(target.object_id())); }
    pub(crate) fn liquid(&mut self, from: Node, target: &ContentRef) { self.edge(from, Node::Liquid(target.object_id())); }
    pub(crate) fn status(&mut self, from: Node, target: &ContentRef) { self.edge(from, Node::Status(target.object_id())); }
    pub(crate) fn unit_type(&mut self, from: Node, target: &ContentRef) {
        self.edge(from, Node::UnitType(target.object_id()));
    }
    pub(crate) fn team_entry(&mut self, from: Node, target: &ContentRef) {
        self.edge(from, Node::TeamEntry(target.object_id()));
    }
    pub(crate) fn tech_node(&mut self, from: Node, target: &TechNodeRef) {
        self.edge(from, Node::TechNode(target.allocation_id()));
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

fn scan_content_value(g: &mut Graph, owner: Node, content: &ContentValue) {
    match content {
        ContentValue::Block(reference) => g.block(owner, reference),
        ContentValue::Unit(reference) => g.unit_type(owner, reference),
        ContentValue::Item(reference) => g.item(owner, reference),
        ContentValue::Liquid(reference) => g.liquid(owner, reference),
        ContentValue::Status(reference) => g.status(owner, reference),
        ContentValue::TeamEntry(reference) => g.team_entry(owner, reference),
        ContentValue::Weather(_) | ContentValue::Other(_) => {}
    }
}

fn scan_unlockable_tech_nodes(g: &mut Graph, owner: Node, content: &UnlockableContent) {
    // tech_node and every historical tech_nodes slot each own one real handle.
    // The same node appearing in both fields contributes two incoming handles.
    for reference in content.tech_node.iter().chain(&content.tech_nodes) {
        g.tech_node(owner, reference);
    }
}


const STATUS_ENTRY: u8 = 204;
const ITEM_MULTIPLIER_MAP: u8 = 205;
const ITEM_STACK_ARRAY: u8 = 201;
const ITEM_STACK: u8 = 202;
const ITEM_RESEARCH_MULTIPLIERS: u8 = 203;
fn scan_item_stack(g: &mut Graph, owner: Node, stack: &crate::type_::ItemStackRef) {
    let node = Node::Shared(ITEM_STACK, stack.allocation_id());
    if g.shared(owner, node, stack.reference_count()) {
        for item in &stack.borrow().item { g.item(node, item); }
    }
}
fn scan_item_stack_array(g: &mut Graph, owner: Node, array: &crate::type_::ItemStackArrayRef) {
    if array.is_null() { return; }
    let node = Node::Shared(ITEM_STACK_ARRAY, array.allocation_id());
    if g.shared(owner, node, array.reference_count()) {
        for stack in array.borrow().iter().flatten() {
            scan_item_stack(g, node, stack);
        }
    }
}
fn scan_item_multiplier_map(g: &mut Graph, owner: Node, map: &crate::type_::item::ItemMultiplierMap) {
    let node = Node::Shared(ITEM_MULTIPLIER_MAP, Rc::as_ptr(map) as usize);
    if g.shared(owner, node, Rc::strong_count(map)) {
        for item in map.borrow().keys() { g.item(node, item); }
    }
}
fn scan_resource_content(g: &mut Graph, node: Node, content: &UnlockableContent) {
    scan_unlockable_tech_nodes(g, node, content);
    for values in content.stats.to_map().values().flat_map(|category| category.values()) {
        for value in values { scan_stat_value(g, node, value); }
    }
    for value in &content.database_tabs { scan_content_value(g, node, value); }
}

fn scan_tech_tree(g: &mut Graph, tree: &TechTree) {
    for reference in tree.allocated() {
        let owner = Node::TechNode(reference.allocation_id());
        // The canonical arena slot is one implicit owner, not an external root.
        g.object(owner, reference.reference_count());
        let node = reference.borrow();
        scan_content_value(g, owner, &node.content);
        scan_item_stack_array(g, owner, &node.requirements);
        scan_item_stack_array(g, owner, &node.finished_requirements);
        let map = &node.research_cost_multipliers;
        let shared = Node::Shared(ITEM_RESEARCH_MULTIPLIERS, Rc::as_ptr(map) as usize);
        if g.shared(owner, shared, Rc::strong_count(map)) {
            for item in map.borrow().keys() { g.item(shared, item); }
        }
        for objective in &node.objectives {
            match objective {
                crate::game::Objective::Research { content }
                | crate::game::Objective::Produce { content } => {
                    scan_content_value(g, owner, content);
                }
                crate::game::Objective::SectorComplete { .. }
                | crate::game::Objective::OnSector { .. }
                | crate::game::Objective::OnPlanet { .. } => {}
            }
        }
        for id in node.parent.iter().chain(&node.root_node).chain(&node.children) {
            // Arena-navigation IDs own source reachability but no Rust Rc slot.
            g.ownership(owner, Node::TechNode(tree.original_ref(*id).allocation_id()));
        }
    }
    // Source remove() does not remove roots membership. Root both actual lists.
    for id in tree.all.iter().chain(&tree.roots) {
        g.root(Node::TechNode(tree.original_ref(*id).allocation_id()));
    }
    if let Some(id) = tree.context() {
        g.root(Node::TechNode(tree.original_ref(id).allocation_id()));
    }
}

// These allocation tags share the namespace used by retained_logic and cargo.
const CONFIGURATION: u8 = 7;
const TYPE_IO_OBJECT_ARRAY: u8 = 145;
const DEFINITION: u8 = 8;
const BUILD_PLAN: u8 = 9;
const REQUIREMENT_ARRAY: u8 = 10;
const REQUIREMENT_STACK: u8 = 11;
const PRODUCER_REQUIREMENTS_CACHE: u8 = 12;
const PAYLOAD_SEQUENCE: u8 = 13;
const CONSUMER: u8 = 14;
const BLOCK_PLAN: u8 = 15;
const CONSUMER_CALLBACK: u8 = 130;
const WEAPON_MOUNT: u8 = 118;
const WEAPON_MOUNT_ARRAY: u8 = 120;
const ABILITY: u8 = 127;

fn scan_consumer_content(g: &mut Graph, owner: Node, reference: &ContentRef) {
    match reference.key().content_type {
        crate::ctype::ContentType::Block => g.block(owner, reference),
        crate::ctype::ContentType::Unit => g.unit_type(owner, reference),
        crate::ctype::ContentType::Team => g.team_entry(owner, reference),
        crate::ctype::ContentType::Item => g.item(owner, reference),
        crate::ctype::ContentType::Liquid => g.liquid(owner, reference),
        crate::ctype::ContentType::Status => g.status(owner, reference),
        _ => {},
    }
}

fn scan_consumer(
    g: &mut Graph,
    owner: Node,
    consumer: &crate::world::consumers::ConsumerRef,
) {
    use crate::world::consumers::Consumer;
    let node = Node::Shared(CONSUMER, consumer.allocation_id());
    // Each field/array slot owns one real handle, but the consumer allocation
    // owns its requirement arrays exactly once, including when shared by UI.
    if g.shared(owner, node, consumer.reference_count()) {
        let consumer = consumer.borrow();
        consumer.visit_resource_refs(&mut |reference| g.resource(node, reference));
        consumer.visit_item_arrays(&mut |array| scan_item_stack_array(g, node, array));
        consumer.visit_item_maps(&mut |map| scan_item_multiplier_map(g, node, map));
        match &*consumer {
            Consumer::Liquids(value) => scan_requirement_array(g, node, &value.liquids, |stack, g, node| g.liquid(node, &stack.liquid)),
            Consumer::Payloads(value) => scan_requirement_array(g, node, &value.payloads, scan_payload_requirement),
            Consumer::ItemDynamic(value) => {
                let callback = Node::Shared(CONSUMER_CALLBACK, Rc::as_ptr(&value.items) as *const () as usize);
                if g.shared(node, callback, Rc::strong_count(&value.items)) {
                    value.items.visit_content_refs(&mut |reference| scan_consumer_content(g, callback, reference));
                    value.items.visit_consumer_refs(&mut |consumer| scan_consumer(g, callback, consumer));
                }
            }
            Consumer::LiquidsDynamic(value) => {
                let callback = Node::Shared(CONSUMER_CALLBACK, Rc::as_ptr(&value.liquids) as *const () as usize);
                if g.shared(node, callback, Rc::strong_count(&value.liquids)) {
                    value.liquids.visit_content_refs(&mut |reference| scan_consumer_content(g, callback, reference));
                    value.liquids.visit_consumer_refs(&mut |consumer| scan_consumer(g, callback, consumer));
                }
            }
            Consumer::PayloadDynamic(value) => {
                let callback = Node::Shared(CONSUMER_CALLBACK, Rc::as_ptr(&value.payloads) as *const () as usize);
                if g.shared(node, callback, Rc::strong_count(&value.payloads)) {
                    value.payloads.visit_content_refs(&mut |reference| scan_consumer_content(g, callback, reference));
                    value.payloads.visit_consumer_refs(&mut |consumer| scan_consumer(g, callback, consumer));
                }
            }
            Consumer::PayloadFilter(value) => {
                let callback = Node::Shared(CONSUMER_CALLBACK, Rc::as_ptr(&value.filter) as *const () as usize);
                if g.shared(node, callback, Rc::strong_count(&value.filter)) {
                    value.filter.visit_content_refs(&mut |reference| scan_consumer_content(g, callback, reference));
                    value.filter.visit_consumer_refs(&mut |consumer| scan_consumer(g, callback, consumer));
                }
                for content in &value.fitting {
                    match content {
                        crate::world::blocks::payloads::PayloadContent::Block(reference) => g.block(node, reference),
                        crate::world::blocks::payloads::PayloadContent::Unit(reference) => g.unit_type(node, reference),
                        crate::world::blocks::payloads::PayloadContent::Other(_) => {},
                    }
                }
            }
            Consumer::PowerCondition(value) => {
                let callback = Node::Shared(CONSUMER_CALLBACK, Rc::as_ptr(&value.consume) as *const () as usize);
                if g.shared(node, callback, Rc::strong_count(&value.consume)) {
                    value.consume.visit_content_refs(&mut |reference| scan_consumer_content(g, callback, reference));
                    value.consume.visit_consumer_refs(&mut |consumer| scan_consumer(g, callback, consumer));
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

fn scan_payload_content(g: &mut Graph, owner: Node, content: &crate::world::blocks::payloads::PayloadContent) {
    match content {
        crate::world::blocks::payloads::PayloadContent::Block(block) => g.block(owner, block),
        crate::world::blocks::payloads::PayloadContent::Unit(unit) => g.unit_type(owner, unit),
        crate::world::blocks::payloads::PayloadContent::Other(_) => {},
    }
}
fn scan_drawer_nonresource_content(g: &mut Graph, owner: Node, drawer: &crate::world::draw::Drawer) {
    match &drawer.kind {
        crate::world::draw::DrawerKind::Multi(multi) => {
            for drawer in &multi.drawers { scan_drawer_nonresource_content(g, owner, drawer); }
        }
        crate::world::draw::DrawerKind::Turret(turret) => {
            for content in turret.ammo_parts.keys() {
                match content {
                    crate::ctype::ContentValue::Unit(unit) => g.unit_type(owner, unit),
                    crate::ctype::ContentValue::Item(_) => {},
                    crate::ctype::ContentValue::Liquid(_) => {},
                    crate::ctype::ContentValue::Status(_) => {},
                    crate::ctype::ContentValue::TeamEntry(team) => g.team_entry(owner, team),
                    crate::ctype::ContentValue::Block(_) | crate::ctype::ContentValue::Weather(_) | crate::ctype::ContentValue::Other(_) => {},
                }
            }
        }
        _ => {},
    }
}
fn scan_ability(g: &mut Graph, owner: Node, ability: &crate::entities::abilities::Ability) {
    use crate::entities::abilities::Ability;
    match ability {
            Ability::SpawnDeath(ability) => { for unit in &ability.unit { g.unit_type(owner, unit); } },
            Ability::UnitSpawn(ability) => { for unit in &ability.unit { g.unit_type(owner, unit); } },
            Ability::LiquidExplode(ability) => { for liquid in &ability.liquid { g.liquid(owner, liquid); } },
            Ability::LiquidRegen(ability) => { for liquid in &ability.liquid { g.liquid(owner, liquid); } },
            Ability::StatusField(ability) => { for effect in &ability.effect { g.status(owner, effect); } },
            Ability::EnergyField(ability) => { for status in &ability.status { g.status(owner, status); } },
            _ => {},
    }
}
fn scan_abilities(g: &mut Graph, owner: Node, abilities: &[crate::entities::abilities::Ability]) {
    for ability in abilities {
        scan_ability(g, owner, ability);
    }
}
fn scan_ability_refs(g: &mut Graph, owner: Node, abilities: &[crate::entities::abilities::AbilityRef]) {
    for ability in abilities {
        let node = Node::Shared(ABILITY, ability.allocation_id());
        if g.shared(owner, node, ability.reference_count()) {
            scan_ability(g, node, ability);
        }
    }
}
fn scan_payload_requirement(stack: &crate::type_::PayloadStack, g: &mut Graph, owner: Node) {
    match &stack.item {
        crate::world::blocks::payloads::PayloadContent::Block(block) => g.block(owner, block),
        crate::world::blocks::payloads::PayloadContent::Unit(unit) => g.unit_type(owner, unit),
        crate::world::blocks::payloads::PayloadContent::Other(_) => {},
    }
}

fn scan_stat_value(g: &mut Graph, owner: Node, value: &crate::world::meta::StatValue) {
    use crate::world::meta::{SpeedBoosterLiquids, StatValue};
    match value {
        StatValue::PayloadStack { stack } => {
            let node = Node::Shared(REQUIREMENT_STACK, stack.allocation_id());
            if g.shared(owner, node, stack.reference_count()) { scan_payload_requirement(&stack.borrow(), g, node); }
        }
        StatValue::Contents { contents } => {
            for content in contents {
                match content {
                    crate::world::blocks::payloads::PayloadContent::Block(reference) => g.block(owner, reference),
                    crate::world::blocks::payloads::PayloadContent::Unit(reference) => g.unit_type(owner, reference),
                    crate::world::blocks::payloads::PayloadContent::Other(_) => {},
                }
            }
        }
        StatValue::AttributeItems { outputs: stacks, .. }
        | StatValue::Items { stacks, .. } | StatValue::RequiredItems { stacks, .. } | StatValue::ItemBoosters { stacks, .. } => {
            scan_item_stack_array(g, owner, stacks);
        }
        StatValue::RequiredLiquids { stacks, .. } => {
            scan_requirement_array(g, owner, stacks, |stack, g, node| g.liquid(node, &stack.liquid));
        }
        StatValue::Liquid { liquid, .. } => g.liquid(owner, liquid),
        StatValue::ItemFilter { items, .. } => { for item in items { g.item(owner, item); } },
        StatValue::ItemEfficiency { entries, .. } => { for (item, _, _) in entries { g.item(owner, item); } },
        StatValue::ItemPercent { item, .. } => g.item(owner, item),
        StatValue::Drillables { multipliers, blocks, .. } => {
            for entries in multipliers { for (item, _) in entries { g.item(owner, item); } }
            for block in blocks { g.block(owner, block); }
        },
        StatValue::StatusEffect { status, .. } => g.status(owner, status),
        StatValue::StatusEffects { effects } => { for status in effects { g.status(owner, status); } },
        StatValue::Boosters { liquids, .. } | StatValue::SpeedBoosters { liquids, .. } => {
            match liquids {
                SpeedBoosterLiquids::Consumer(consumer) => scan_consumer(g, owner, consumer),
                SpeedBoosterLiquids::Block(block) => g.block(owner, block),
                SpeedBoosterLiquids::Static(liquids) => { for liquid in liquids { g.liquid(owner, liquid); } }
            }
        }
        StatValue::UnitAbilities { unit } | StatValue::UnitWeapons { unit } => g.unit_type(owner, unit),
        StatValue::UnitUpgrades { upgrades } => {
            for pair in upgrades {
                for unit in pair { g.unit_type(owner, unit); }
            }
        }
        StatValue::Ammo { entries, .. } => {
            for (content, _) in entries { scan_content_value(g, owner, content); }
        }
        StatValue::UnitPlans { plans } => {
            for (unit, _, items) in plans {
                g.unit_type(owner, unit);
                scan_item_stack_array(g, owner, items);
            }
        }
        StatValue::AssemblerPlans { plans } => {
            for (unit, _, payloads, items, liquids) in plans {
                g.unit_type(owner, unit);
                scan_requirement_array(g, owner, payloads, scan_payload_requirement);
                scan_item_stack_array(g, owner, items);
                scan_requirement_array(g, owner, liquids, |stack, g, node| g.liquid(node, &stack.liquid));
            }
        }
        StatValue::Sequence(values) => {
            for value in values { scan_stat_value(g, owner, value); }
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
                g.unit_type(owner, &plan.unit);
                scan_item_stack_array(g, owner, &plan.requirements);
            }
        }
        UnitDefinition::Assembler(assembler) => {
            if let Some(consumer) = &assembler.cons_payload { scan_consumer(g, owner, consumer); }
            if let Some(consumer) = &assembler.cons_item { scan_consumer(g, owner, consumer); }
            for plan in &assembler.plans {
                g.unit_type(owner, &plan.unit);
                scan_requirement_array(g, owner, &plan.requirements, scan_payload_requirement);
                scan_item_stack_array(g, owner, &plan.item_req);
                scan_requirement_array(g, owner, &plan.liquid_req, |stack, g, node| g.liquid(node, &stack.liquid));
            }
        }
        UnitDefinition::Reconstructor(reconstructor) => {
            for pair in &reconstructor.upgrades {
                for unit in pair { g.unit_type(owner, unit); }
            }
            definition.visit_block_refs(&mut |block| g.block(owner, block));
        }
        UnitDefinition::AssemblerModule(_) => {
            definition.visit_block_refs(&mut |block| g.block(owner, block));
        }
    }
}

fn scan_producer_requirement_cache(
    g: &mut Graph,
    owner: Node,
    producer: &crate::world::blocks::payloads::BlockProducer,
) {
    let node = Node::Shared(PRODUCER_REQUIREMENTS_CACHE, producer.requirements_cache_allocation_id());
    if g.shared(owner, node, producer.requirements_cache_reference_count()) {
        for (block, items) in producer.requirements_cache().iter() {
            g.block(node, block);
            scan_item_stack_array(g, node, items);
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
            for block in &constructor.filter { g.block(owner, block); }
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
        sequence.visit_unit_refs(&mut |unit| g.unit_type(node, unit));
    }
}


pub(crate) fn scan_type_io_object(g: &mut Graph, owner: Node, object: &Object) {
    scan_type_io_object_with(g, owner, object, &|g, owner, reference| {
        g.building(owner, reference);
    });
}

/// Pending saved values retain boxed coordinates and already bound object handles.
pub(crate) fn scan_saved_type_io_object(
    g: &mut Graph,
    owner: Node,
    object: &Object<crate::ContentId, crate::TilePosition>,
) {
    match object {
        Object::TechNode(reference) => g.tech_node(owner, reference),
        Object::Unit(reference) => g.unit(owner, reference),
        Object::Objects(objects) => {
            let array = Node::Shared(TYPE_IO_OBJECT_ARRAY, objects.allocation_id());
            if g.shared(owner, array, objects.reference_count()) {
                for object in objects.borrow().iter() {
                    scan_saved_type_io_object(g, array, object);
                }
            }
        }
        _ => {}
    }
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
        Object::Block(reference) => g.block(owner, reference),
        Object::UnitType(reference) => g.unit_type(owner, reference),
        Object::Item(reference) => g.item(owner, reference),
        Object::Liquid(reference) => g.liquid(owner, reference),
        Object::Status(reference) => g.status(owner, reference),
        Object::TeamEntry(reference) => g.team_entry(owner, reference),
        Object::TechNode(reference) => g.tech_node(owner, reference),
        Object::Building(reference) => building(g, owner, reference),
        Object::Unit(reference) => g.unit(owner, reference),
        Object::Objects(objects) => {
            let array = Node::Shared(TYPE_IO_OBJECT_ARRAY, objects.allocation_id());
            if g.shared(owner, array, objects.reference_count()) {
                for object in objects.borrow().iter() {
                    scan_type_io_object_with(g, array, object, building);
                }
            }
        }
        Object::Null
        | Object::Integer(_)
        | Object::Long(_)
        | Object::Float(_)
        | Object::String(_)
        | Object::StringUtf16(_)
        | Object::Content(..)
        | Object::Weather(_)
        | Object::IntSeq(_)
        | Object::Point2(_)
        | Object::Point2Array(_)
        | Object::Boolean(_)
        | Object::Double(_)
        | Object::LAccess(_)
        | Object::Bytes(_)
        | Object::Booleans(_)
        // UnitBox owns only its saved mutable ID, not a reference to a unit.
        | Object::UnitBox(_)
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
    scan_unlockable_tech_nodes(g, node, &block.content);
    scan_item_stack_array(g, node, &block.research_cost);
    scan_item_stack_array(g, node, &block.requirements);
    for item in block.research_cost_multipliers.keys() { g.item(node, item); }
    for item in &block.item_drop { g.item(node, item); }
    for liquid in &block.light_liquid { g.liquid(node, liquid); }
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
            for value in values { scan_stat_value(g, node, value); }
        }
    }
    for content in &block.database_tabs {
        match content {
            crate::ctype::ContentValue::Block(reference) => g.block(node, reference),
            crate::ctype::ContentValue::Unit(reference) => g.unit_type(node, reference),
            crate::ctype::ContentValue::Item(reference) => g.item(node, reference),
            crate::ctype::ContentValue::Liquid(reference) => g.liquid(node, reference),
            crate::ctype::ContentValue::Status(reference) => g.status(node, reference),
            crate::ctype::ContentValue::TeamEntry(reference) => g.team_entry(node, reference),
            crate::ctype::ContentValue::Weather(_) | crate::ctype::ContentValue::Other(_) => {},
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
    if let Some(liquids) = &build.liquids { g.liquid(node, liquids.current()); }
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
fn scan_player(g: &mut Graph, player: &crate::entities::comp::Player) {
    let node = Node::Player(player.reference.allocation_id());
    g.object(node, player.reference.reference_count());
    player.visit_retained_units(&mut |unit| g.unit(node, unit));
    if let Some(block) = &player.selected_block { g.block(node, block); }
    for plan in player.preview_plans_current.iter().chain(player.preview_plans_assembling.iter()) {
        if let Some(block) = &plan.block { g.block(node, block); }
        if let Some(config) = &plan.config { scan_config(g, node, config); }
    }
}
fn scan_unit(g: &mut Graph, unit: &Unit) {
    let node = Node::Unit(unit.object_id);
    g.object(node, unit.reference.reference_count());
    scan_item_stack(g, node, &unit.stack);
    for entry in &unit.statuses {
        let shared = Node::Shared(STATUS_ENTRY, entry.allocation_id());
        if g.shared(node, shared, entry.reference_count()) {
            if let Some(effect) = &entry.borrow().effect { g.status(shared, effect); }
        }
    }
    for segment in unit.parent_segment.iter()
        .chain(unit.child_segment.iter())
        .chain(unit.head_segment.iter())
    {
        g.unit(node, segment);
    }
    for reference in unit.type_ref.iter().chain(unit.docked_type.iter()) {
        g.unit_type(node, reference);
    }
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
    if let crate::entities::units::unit_controller::UnitControllerKind::Logic(Some(controller)) =
        &unit.controller
    {
        g.building(node, controller);
    }
    if let crate::entities::units::unit_controller::UnitControllerKind::Player(player) = &unit.controller {
        g.edge(node, Node::Player(player.allocation_id()));
    }
    if let crate::entities::units::unit_controller::UnitControllerKind::Missile {
        shooter: Some(shooter),
    } = &unit.controller {
        g.unit(node, shooter);
    }
    scan_weapon_mounts(g, node, &unit.mounts);
    scan_ability_refs(g, node, &unit.abilities);
    scan_unit_payload_sequence(g, node, &unit.payloads);
    for plan in &unit.plans {
        scan_build_plan(g, node, plan);
    }
}
fn scan_weapon_mounts(
    g: &mut Graph,
    owner: Node,
    mounts: &crate::entities::units::weapon_mount::WeaponMounts,
) {
    let array = Node::Shared(WEAPON_MOUNT_ARRAY, mounts.allocation_id());
    if g.shared(owner, array, mounts.reference_count()) {
        for reference in mounts.borrow().iter() {
            let node = Node::Shared(WEAPON_MOUNT, reference.allocation_id());
            if g.shared(array, node, reference.reference_count()) {
                let mount = reference.borrow();
                crate::world::retained_weapons::scan_weapon_ref(g, node, &mount.weapon);
                if let Some(target) = &mount.target {
                    scan_weapon_target(g, node, target);
                }
            }
        }
    }
}
fn scan_unit_payload_sequence(g: &mut Graph, owner: Node, sequence: &PayloadSeq) {
    let node = Node::PayloadSeq(sequence.allocation_id());
    if g.shared(owner, node, sequence.reference_count()) {
        // Borrowing the original slots avoids temporary clones changing root counts.
        for payload in sequence.borrow().iter() {
            scan_payload(g, node, payload);
        }
    }
}
fn scan_payload(g: &mut Graph, owner: Node, reference: &PayloadRef) {
    let node = Node::Payload(reference.allocation_id());
    if g.shared(owner, node, reference.reference_count()) {
        match &*reference.borrow() {
            Payload::Build(payload) => g.building(node, &payload.build),
            Payload::Unit(payload) => g.unit(node, &payload.unit),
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
            CargoState::UnloadPoint(state) => { for item in &state.item { g.item(key, item); } }
        }
    }
}
fn scan_building_owned_state(g: &mut Graph, payload: &BuildingOwnedState) {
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
        state.state.visit_resource_refs(&mut |reference| g.resource(node, reference));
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
        payloads::extra_runtime::PayloadExtraState,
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
            if let Some(content) = &s.sorted {
                scan_payload_content(g, node, content);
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
            if let Some(reference) = &s.unit {
                g.unit_type(node, reference);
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
            if let Some(payload) = &s.rec_payload { scan_payload(g, node, payload); }
        }
        PayloadState::Block(_)
        | PayloadState::UnitBlock(_)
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
        Some(DefenseState::BuildTurret(s)) => {
            g.unit(node, &s.unit);
            if let Some(unit) = &s.following {
                g.unit(node, unit);
            }
            if let Some(plan) = &s.last_plan {
                let shared = Node::Shared(BLOCK_PLAN, plan.allocation_id());
                if g.shared(node, shared, plan.reference_count()) {
                    let plan = plan.borrow();
                    g.block(shared, &plan.block);
                    if let Some(config) = &plan.config {
                        scan_config(g, shared, config);
                    }
                }
            }
        }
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
        for entry in &turret.ammo { g.item(node, &entry.item); }
        if let Some(crate::world::blocks::defense::turrets::turret::TurretTargetId::Entity(target)) =
            &turret.target
        {
            scan_weapon_target(g, node, target);
        }
        if let crate::world::blocks::defense::turrets::turret::TurretSpecialState::PayloadAmmo(state) =
            &turret.special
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
    state.visit_resource_refs(&mut |reference| g.resource(node, reference));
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
        LogisticsState::LandingPad(state) => {
            for item in state.config.iter().chain(&state.arriving) { g.item(node, item); }
        }
        LogisticsState::ItemSource(_)
        | LogisticsState::LiquidSource(_)
        | LogisticsState::ItemVoid(_)
        | LogisticsState::LiquidVoid
        | LogisticsState::StackConveyor(_)
        | LogisticsState::LaunchPad(_)
        | LogisticsState::Accelerator(_)
        | LogisticsState::DirectionBridge(_)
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
        WeaponTargetRef::Bullet(_) | WeaponTargetRef::Position(_) => {}
    }
}

fn scan_ai_targets(g: &mut Graph, owner: Node, ai: &crate::entities::units::ai_controller::AIController) {
    for target in ai.target.iter().chain(ai.bomber_target.iter()) {
        scan_weapon_target(g, owner, target);
    }
}

fn scan_build_plan(g: &mut Graph, owner: Node, plan: &crate::entities::units::BuildPlanRef) {
    // A null queue entry has no allocation or reference edge; it stays in the queue.
    if !plan.is_null() {
        let shared = Node::Shared(BUILD_PLAN, plan.allocation_id());
        if g.shared(owner, shared, plan.reference_count()) {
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

fn scan_block_plan(g: &mut Graph, owner: Node, plan: &crate::game::teams::BlockPlanRef) {
    let shared = Node::Shared(BLOCK_PLAN, plan.allocation_id());
    if g.shared(owner, shared, plan.reference_count()) {
        let plan = plan.borrow();
        g.block(shared, &plan.block);
        if let Some(config) = &plan.config {
            scan_config(g, shared, config);
        }
    }
}

fn scan_controller(g: &mut Graph, node: Node, controller: &crate::ai::types::ControllerState) {
    use crate::ai::types::{
        ControllerState,
        builder_ai::BuilderFallback,
        command_ai::CommandPosition,
        command_target::CommandTarget,
        logic_ai::ExecutionCache,
    };
    // Every stored field is a distinct reference, including two fields pointing
    // to the same object. Count each one so trial deletion subtracts the actual
    // internal references rather than keeping an unreachable target cycle alive.
    match controller {
        ControllerState::Base(ai) => scan_ai_targets(g, node, ai),
        ControllerState::Builder(ai) => {
            scan_ai_targets(g, node, &ai.base);
            if let Some(enemy) = &ai.enemy {
                scan_weapon_target(g, node, enemy);
            }
            for unit in ai.assist_following.iter().chain(ai.following.iter()) {
                g.unit(node, unit);
            }
            if let Some(plan) = &ai.last_plan {
                scan_block_plan(g, node, plan);
            }
            if let Some(fallback) = &ai.fallback {
                match fallback {
                    BuilderFallback::Prebuild(ai) => {
                        scan_ai_targets(g, node, &ai.base);
                        ai.visit_block_refs(&mut |block| g.block(node, block));
                        if let Some(plan) = ai.last_plan_ref() {
                            scan_block_plan(g, node, plan);
                        }
                    }
                    BuilderFallback::Flying(ai) => scan_ai_targets(g, node, &ai.base),
                    BuilderFallback::Ground(ai) => scan_ai_targets(g, node, &ai.base),
                }
            }
        }
        ControllerState::Ground(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Flying(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Missile(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Hug(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Suicide(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Boost(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Defender(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Miner(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Assembler(ai) => scan_ai_targets(g, node, &ai.base),
        ControllerState::Command(ai) => {
            scan_ai_targets(g, node, &ai.base);
            if let Some(building) = &ai.target_build {
                g.building(node, building);
            }
            if let Some(nested) = &ai.command_controller {
                nested.visit_target_refs(&mut |target| scan_weapon_target(g, node, target));
                nested.visit_building_refs(&mut |building| g.building(node, building));
                nested.visit_unit_refs(&mut |unit| g.unit(node, unit));
                nested.visit_block_refs(&mut |block| g.block(node, block));
                nested.visit_block_plan_refs(&mut |plan| scan_block_plan(g, node, plan));
            }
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
            scan_build_plan(g, node, &ai.plan);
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
    for list in [&power.all, &power.producers, &power.consumers, &power.batteries] {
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
    if let Some(power) = &unit.payload_power {
        scan_power_graph(g, power);
        g.root(Node::PowerGraph(power.id()));
    }
    // Payloads no longer contain entity bodies. Their UnitRef/BuildingRef fields
    // reach canonical owners. Handles in unscanned live slots are external roots;
    // handles in retired slots are counted once by the wrapper/Seq graph above.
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
pub(crate) fn collect(
    world: &mut World,
    units: &mut UnitWorld,
    players: &mut crate::entities::PlayerWorld,
    tree: &mut TechTree,
) {
    let mut graph = Graph::default();
    scan_tech_tree(&mut graph, tree);
    // The original TeamData spatial trees hold strong Building references.
    // They are World-owned roots, not another copy of an entity's inner edge.
    world.block_indexer.visit_building_refs(&mut |reference| {
        graph.root(Node::Building(reference.object_id()));
    });
    players.visit_retained(&mut |player, active_owner| {
        scan_player(&mut graph, player);
        if active_owner { graph.root(Node::Player(player.reference.allocation_id())); }
    });
    for item in world.items.objects() {
        let node = Node::Item(item.object_id());
        graph.object(node, item.reference_count());
        scan_resource_content(&mut graph, node, &item.unlockable);
    }
    for liquid in world.liquids.objects() {
        let node = Node::Liquid(liquid.object_id());
        graph.object(node, liquid.reference_count());
        scan_resource_content(&mut graph, node, &liquid.unlockable);
        graph.status(node, &liquid.effect);
        for other in &liquid.can_stay_on { graph.liquid(node, other); }
        if let Some(cell) = &liquid.cell { for other in &cell.spread_target { graph.liquid(node, other); } }
    }
    for effect in units.status_effects.objects() {
        let node = Node::Status(effect.object_id());
        graph.object(node, effect.reference_count());
        scan_resource_content(&mut graph, node, &effect.unlockable);
        for other in effect.affinities.iter().chain(&effect.opposites).chain(effect.transitions.keys()) { graph.status(node, other); }
    }
    for reference in world.items.active_refs() { graph.root(Node::Item(reference.object_id())); }
    for reference in world.liquids.active_refs() { graph.root(Node::Liquid(reference.object_id())); }
    for reference in units.status_effects.active_refs() { graph.root(Node::Status(reference.object_id())); }
    for entry in world.team_entries.objects() {
        let node = Node::TeamEntry(entry.object_id());
        graph.object(node, entry.reference_count());
        scan_unlockable_tech_nodes(&mut graph, node, &entry.unlockable);
        for category in entry.stats.to_map().values() {
            for values in category.values() {
                for value in values { scan_stat_value(&mut graph, node, value); }
            }
        }
        for content in &entry.database_tabs {
            match content {
                crate::ctype::ContentValue::Block(reference) => graph.block(node, reference),
                crate::ctype::ContentValue::Unit(reference) => graph.unit_type(node, reference),
                crate::ctype::ContentValue::Item(reference) => graph.item(node, reference),
                crate::ctype::ContentValue::Liquid(reference) => graph.liquid(node, reference),
                crate::ctype::ContentValue::Status(reference) => graph.status(node, reference),
                crate::ctype::ContentValue::TeamEntry(reference) => graph.team_entry(node, reference),
                crate::ctype::ContentValue::Weather(_) | crate::ctype::ContentValue::Other(_) => {},
            }
        }
    }
    for reference in world.team_entries.active_refs() {
        graph.root(Node::TeamEntry(reference.object_id()));
    }
    for definition in units.unit_types.objects() {
        let node = Node::UnitType(definition.unlockable.content.object_id());
        graph.object(node, definition.unlockable.content.reference_count());
        scan_unlockable_tech_nodes(&mut graph, node, &definition.unlockable);
        scan_item_stack_array(&mut graph, node, &definition.total_requirements.borrow());
        scan_item_stack_array(&mut graph, node, &definition.cached_requirements.borrow());
        scan_item_stack_array(&mut graph, node, &definition.first_requirements.borrow());
        for item in &definition.mine_items { graph.item(node, item); }
        for effect in &definition.immunities { graph.status(node, effect); }
        for reference in definition.segment_unit.iter().chain(definition.segment_end_unit.iter()) {
            graph.unit_type(node, reference);
        }
        super::retained_weapons::scan_weapon_array(&mut graph, node, &definition.weapons);
        scan_abilities(&mut graph, node, &definition.abilities);
        for category in definition.stats.to_map().values() {
            for values in category.values() {
                for value in values { scan_stat_value(&mut graph, node, value); }
            }
        }
        for content in &definition.database_tabs {
            match content {
                crate::ctype::ContentValue::Block(reference) => graph.block(node, reference),
                crate::ctype::ContentValue::Unit(reference) => graph.unit_type(node, reference),
                crate::ctype::ContentValue::Item(reference) => graph.item(node, reference),
                crate::ctype::ContentValue::Liquid(reference) => graph.liquid(node, reference),
                crate::ctype::ContentValue::Status(reference) => graph.status(node, reference),
                crate::ctype::ContentValue::TeamEntry(reference) => graph.team_entry(node, reference),
                crate::ctype::ContentValue::Weather(_) | crate::ctype::ContentValue::Other(_) => {},
            }
        }
    }
    for definition in units.unit_types.values() {
        graph.root(Node::UnitType(definition.unlockable.content.object_id()));
    }
    for reference in units.unit_types.builtin_refs() {
        graph.root(Node::UnitType(reference.object_id()));
    }
    for block in world.blocks.objects() {
        scan_block(&mut graph, block);
    }
    for block in world.blocks.active() {
        graph.root(Node::Block(block.object_id()));
    }
    for definition in world.logistics.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_resource_refs(&mut |reference| graph.resource(owner, reference));
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            use crate::world::blocks::distribution::runtime::LogisticsBlock;
            if let LogisticsBlock::Core(core) = definition { graph.unit_type(owner, &core.unit_type); }
            let generator = match definition {
                LogisticsBlock::ConsumeGenerator(generator) => Some(generator),
                LogisticsBlock::HeaterGenerator(generator) => Some(&generator.consumer),
                _ => None,
            };
            if let Some(generator) = generator {
                scan_item_multiplier_map(graph, owner, &generator.item_duration_multipliers);
                for consumer in [&generator.filter_item, &generator.filter_liquid].into_iter().flatten() {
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
            definition.visit_resource_refs(&mut |reference| graph.resource(owner, reference));
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            use crate::world::blocks::production::ProductionBlock;
            if let Some(crafter) = definition.crafter() {
                for stack in &crafter.output_item { scan_item_stack(graph, owner, stack); }
                scan_item_stack_array(graph, owner, &crafter.output_items);
            }
            match definition {
                ProductionBlock::Separator(separator) => {
                    scan_item_stack_array(graph, owner, &separator.results);
                    if let Some(consumer) = &separator.consumed_items {
                        scan_consumer(graph, owner, consumer);
                    }
                }
                ProductionBlock::Drill(drill) => {
                    scan_item_multiplier_map(graph, owner, &drill.drill_multipliers);
                }
                ProductionBlock::BurstDrill(drill) => {
                    scan_item_multiplier_map(graph, owner, &drill.drill.drill_multipliers);
                }
                ProductionBlock::BeamDrill(drill) => {
                    scan_item_multiplier_map(graph, owner, &drill.drill_multipliers);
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
            definition.visit_resource_refs(&mut |reference: &ContentRef| graph.resource(owner, reference));
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            if let crate::world::blocks::defense::runtime::DefenseBlock::Force(projector) = definition {
                for consumer in [&projector.item_consumer, &projector.coolant_consumer].into_iter().flatten() {
                    scan_consumer(graph, owner, consumer);
                }
            }
            if let crate::world::blocks::defense::runtime::DefenseBlock::TargetDummy(dummy) = definition {
                graph.unit_type(owner, &dummy.unit_type);
            }
            if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(turret) = definition {
                if let Some(unit) = &turret.unit_type { graph.unit_type(owner, unit); }
                if let Some(coolant) = &turret.base.coolant {
                    scan_consumer(graph, owner, coolant.consumer());
                }
            }
        });
    }
    for definition in world.defense.turrets.blocks.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_resource_refs(|reference| graph.resource(owner, reference));
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
            scan_drawer_nonresource_content(graph, owner, &definition.drawer);
            if let crate::world::blocks::defense::turrets::TurretDefinition::PayloadAmmo(config) = definition {
                for content in config.ammo_types.iter().map(|entry| &entry.0).chain(config.ammo_keys.iter()) {
                    if let crate::world::blocks::payloads::PayloadContent::Unit(unit) = content {
                        graph.unit_type(owner, unit);
                    }
                }
            }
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
            for effect in &definition.status { graph.status(owner, effect); }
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
            if let crate::world::blocks::units::cargo_runtime::CargoDefinition::Loader(loader) = definition {
                graph.unit_type(owner, &loader.unit_type);
            }
        });
    }
    for definition in world.processors.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for definition in world.environment.definitions.values() {
        scan_definition(&mut graph, definition, |definition, graph, owner| {
            definition.visit_resource_refs(&mut |reference| graph.resource(owner, reference));
            definition.visit_block_refs(&mut |reference| graph.block(owner, reference));
        });
    }
    for power in world.logistics.graphs.values().chain(world.logistics.retired_graphs.values()) {
        scan_power_graph(&mut graph, power);
    }
    for building in world.buildings.values() {
        root_active_building_power(&mut graph, building);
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
        if let Some(controller) = units.ai.controllers.get(&proxy.unit.id)
            .filter(|controller| controller.bound_unit_object() == Some(proxy.unit.object_id))
        {
            scan_controller(&mut graph, node, controller);
        }
    }

    for tile in world.tiles.retired.values() {
        scan_tile(&mut graph, tile);
    }
    for state in world.retired_buildings.values() {
        scan_building_owned_state(&mut graph, state);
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
    // QuadTree.remove follows the current dynamic range. A failed removal
    // leaves its original Building reference alive even after payload pickup.
    world.block_indexer.visit_turret_refs(&mut |building| {
        graph.root(Node::Building(building.object_id()));
    });
    crate::world::blocks::power::placement_callbacks::visit_retained_graphs(|id| {
        graph.root(Node::PowerGraph(id));
    });
    let live = graph.reachable();
    players.retain_reachable(|player| live.contains(&Node::Player(player.allocation_id())));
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
    let dead_block_units: Vec<_> = units.block_units.iter()
        .filter_map(|(&id, proxy)| (!live.contains(&Node::Unit(proxy.unit.object_id))).then_some(id))
        .collect();
    for object in dead_buildings {
        // Wrapped children already occupy their own canonical owners. Dropping
        // this holder releases one reference; it never mutates a retained Seq.
        world.retired_buildings.remove(&object).unwrap();
    }
    for object in dead_units {
        let mut unit = units.retired_units.remove(&object).unwrap();
        preserve_unit_power(world, &live, &mut unit);
    }
    for id in dead_block_units {
        let mut proxy = units.block_units.remove(&id).unwrap();
        if units.ai.controllers.get(&proxy.unit.id)
            .is_some_and(|controller| controller.bound_unit_object() == Some(proxy.unit.object_id))
        {
            units.ai.controllers.remove(&proxy.unit.id);
        }
        preserve_unit_power(world, &live, &mut proxy.unit);
    }
    units
        .retired_controllers
        .retain(|object, _| units.retired_units.contains_key(object));
    world
        .cargo
        .state_refs
        .borrow_mut()
        .retain(|_, state| state.strong_count() != 0);
    let live_tech_nodes = live.iter().filter_map(|node| match node {
        Node::TechNode(object) => Some(*object),
        _ => None,
    }).collect();
    tree.sweep_retired(&live_tech_nodes);
    let live_unit_types = live.iter().filter_map(|node| match node {
        Node::UnitType(object) => Some(*object),
        _ => None,
    }).collect();
    units.unit_types.sweep_retired(&live_unit_types);
    let live_team_entries = live.iter().filter_map(|node| match node {
        Node::TeamEntry(object) => Some(*object),
        _ => None,
    }).collect();
    world.team_entries.sweep_retired(&live_team_entries);
    let live_items = live.iter().filter_map(|node| if let Node::Item(id) = node { Some(*id) } else { None }).collect();
    world.items.sweep_retired(&live_items);
    let live_liquids = live.iter().filter_map(|node| if let Node::Liquid(id) = node { Some(*id) } else { None }).collect();
    world.liquids.sweep_retired(&live_liquids);
    let live_statuss = live.iter().filter_map(|node| if let Node::Status(id) = node { Some(*id) } else { None }).collect();
    units.status_effects.sweep_retired(&live_statuss);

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

