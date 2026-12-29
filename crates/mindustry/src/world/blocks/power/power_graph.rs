// Source: core/src/mindustry/world/blocks/power/PowerGraph.java
// Source: core/src/mindustry/entities/comp/PowerGraphUpdaterComp.java
// Source: core/src/mindustry/entities/GroupDefs.java

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::sync::atomic::{AtomicI32, Ordering};

use crate::arc::math::Mathf;
use crate::ctype::ContentRef;
use crate::entities::entity_group::{EntityIdGroup, next_id};
use crate::world::{Block, Building, BuildingRef};

/// Resolves the original buildings retained by each graph, including retired
/// and carried owners. Coordinates are not graph member identities.
pub trait PowerWorld {
    fn power_graph_group(&self) -> &EntityIdGroup;
    fn building(&self, reference: &BuildingRef) -> &Building;
    fn building_mut(&mut self, reference: &BuildingRef) -> &mut Building;
    fn block(&self, reference: &ContentRef) -> &Block;
    fn power_production(&self, reference: &BuildingRef) -> f32;
    fn requested_power(&self, reference: &BuildingRef) -> f32;
    fn cheating(&self, reference: &BuildingRef) -> bool;
    fn power_connections(&self, reference: &BuildingRef) -> Vec<BuildingRef>;
}

static NEXT_GRAPH_ID: AtomicI32 = AtomicI32::new(0);

#[derive(Debug)]
pub struct PowerGraph {
    pub producers: Vec<BuildingRef>,
    pub consumers: Vec<BuildingRef>,
    pub batteries: Vec<BuildingRef>,
    pub all: Vec<BuildingRef>,
    pub updater_active: bool,
    updater_id: Option<crate::EntityId>,
    updater_group: Option<EntityIdGroup>,
    power_balance: [f32; 60],
    balance_index: usize,
    balance_samples: usize,
    last_power_produced: f32,
    last_power_needed: f32,
    last_power_stored: f32,
    last_scaled_power_in: f32,
    last_scaled_power_out: f32,
    last_capacity: f32,
    energy_delta: f32,
    graph_id: i32,
}

impl Default for PowerGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl PowerGraph {
    pub fn new() -> Self {
        Self::with_updater(true)
    }

    pub fn without_updater() -> Self {
        Self::with_updater(false)
    }

    fn with_updater(has_updater: bool) -> Self {
        Self {
            producers: Vec::new(),
            consumers: Vec::new(),
            batteries: Vec::new(),
            all: Vec::new(),
            updater_active: false,
            updater_id: has_updater.then(next_id),
            updater_group: None,
            power_balance: [0.0; 60],
            balance_index: 0,
            balance_samples: 0,
            last_power_produced: 0.0,
            last_power_needed: 0.0,
            last_power_stored: 0.0,
            last_scaled_power_in: 0.0,
            last_scaled_power_out: 0.0,
            last_capacity: 0.0,
            energy_delta: 0.0,
            graph_id: NEXT_GRAPH_ID.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn id(&self) -> i32 {
        self.graph_id
    }
    /// PowerGraphUpdater.id is a generated entity ID, distinct from graphID.
    /// The isolated graph created by PayloadComp has no updater entity.
    pub fn updater_id(&self) -> crate::EntityId {
        self.updater_id.unwrap()
    }
    pub fn last_scaled_power_in(&self) -> f32 {
        self.last_scaled_power_in
    }
    pub fn last_scaled_power_out(&self) -> f32 {
        self.last_scaled_power_out
    }
    pub fn last_capacity(&self) -> f32 {
        self.last_capacity
    }
    pub fn last_power_needed(&self) -> f32 {
        self.last_power_needed
    }
    pub fn last_power_produced(&self) -> f32 {
        self.last_power_produced
    }
    pub fn last_power_stored(&self) -> f32 {
        self.last_power_stored
    }
    pub fn has_power_balance_samples(&self) -> bool {
        self.balance_samples >= 60
    }

    pub fn power_balance(&self) -> f32 {
        if self.balance_samples == 0 {
            return 0.0;
        }
        let mut total = 0.0;
        for i in 0..self.balance_samples.min(60) {
            total += self.power_balance[i];
        }
        total / self.balance_samples.min(60) as f32
    }

    pub fn satisfaction(&self) -> f32 {
        if Mathf::zero(self.last_power_produced) {
            0.0
        } else if Mathf::zero(self.last_power_needed) {
            1.0
        } else {
            Mathf::clamp(self.last_power_produced / self.last_power_needed)
        }
    }

    pub fn power_produced(&self, world: &impl PowerWorld, delta: f32) -> f32 {
        let mut total = 0.0;
        for id in &self.producers {
            total += world.power_production(id) * world.building(id).delta(delta);
        }
        total
    }

    pub fn power_needed(&self, world: &impl PowerWorld, delta: f32) -> f32 {
        let mut total = 0.0;
        for id in &self.consumers {
            let building = world.building(id);
            if building.should_consume_power {
                total += world.requested_power(id) * building.delta(delta);
            }
        }
        total
    }

    pub fn battery_stored(&self, world: &impl PowerWorld) -> f32 {
        let mut total = 0.0;
        for id in &self.batteries {
            let b = world.building(id);
            if b.enabled {
                total += b.power.as_ref().unwrap().status
                    * world
                        .block(&b.block)
                        .cons_power
                        .as_ref()
                        .unwrap()
                        .power()
                        .capacity;
            }
        }
        total
    }

    pub fn battery_capacity(&self, world: &impl PowerWorld) -> f32 {
        let mut total = 0.0;
        for id in &self.batteries {
            let b = world.building(id);
            if b.enabled {
                total += (1.0 - b.power.as_ref().unwrap().status)
                    * world
                        .block(&b.block)
                        .cons_power
                        .as_ref()
                        .unwrap()
                        .power()
                        .capacity;
            }
        }
        total
    }

    pub fn total_battery_capacity(&self, world: &impl PowerWorld) -> f32 {
        self.total_battery_capacity_with(
            |reference| world.building(reference),
            |reference| world.block(reference),
        )
    }

    /// The same source loop with original-member resolution supplied by a
    /// read-only scene, including buildings carried by its canonical UnitWorld.
    pub fn total_battery_capacity_with<'a>(
        &self,
        mut resolve_building: impl FnMut(&BuildingRef) -> &'a Building,
        mut resolve_block: impl FnMut(&ContentRef) -> &'a Block,
    ) -> f32 {
        let mut total = 0.0;
        for reference in &self.batteries {
            let building = resolve_building(reference);
            if building.enabled {
                total += resolve_block(&building.block)
                    .cons_power
                    .as_ref()
                    .unwrap()
                    .power()
                    .capacity;
            }
        }
        total
    }

    pub fn use_batteries(&mut self, world: &mut impl PowerWorld, needed: f32) -> f32 {
        let stored = self.battery_stored(world);
        if Mathf::equal(stored, 0.0) {
            return 0.0;
        }
        let used = Mathf::min(stored, needed);
        let fraction = Mathf::min(1.0, needed / stored);
        for id in &self.batteries {
            let b = world.building_mut(id);
            if b.enabled {
                b.power.as_mut().unwrap().status *= 1.0 - fraction;
            }
        }
        used
    }

    pub fn charge_batteries(&mut self, world: &mut impl PowerWorld, excess: f32) -> f32 {
        let capacity = self.battery_capacity(world);
        let charged_fraction = Mathf::min(excess / capacity, 1.0);
        if Mathf::equal(capacity, 0.0) {
            return 0.0;
        }
        for id in &self.batteries {
            let b = world.building(id);
            if b.enabled
                && world
                    .block(&b.block)
                    .cons_power
                    .as_ref()
                    .unwrap()
                    .power()
                    .capacity
                    > 0.0
            {
                let status = &mut world.building_mut(id).power.as_mut().unwrap().status;
                *status += (1.0 - *status) * charged_fraction;
            }
        }
        Mathf::min(excess, capacity)
    }

    pub fn transfer_power(&mut self, world: &mut impl PowerWorld, amount: f32) {
        if amount > 0.0 {
            self.charge_batteries(world, amount);
        } else {
            self.use_batteries(world, -amount);
        }
        self.energy_delta += amount;
    }

    pub fn distribute_power(
        &self,
        world: &mut impl PowerWorld,
        needed: f32,
        produced: f32,
        charged: bool,
        delta: f32,
    ) {
        let coverage = if Mathf::zero(needed)
            && Mathf::zero(produced)
            && !charged
            && Mathf::zero(self.last_power_stored)
        {
            0.0
        } else if Mathf::zero(needed) {
            1.0
        } else {
            Mathf::min(1.0, produced / needed)
        };
        for id in &self.consumers {
            let b = world.building(id);
            let cons = world.block(&b.block).cons_power.as_ref().unwrap().clone();
            let status = if cons.power().buffered {
                if Mathf::zero(cons.power().capacity) {
                    continue;
                }
                let rate = world.requested_power(id) * coverage * b.delta(delta);
                Mathf::clamp(b.power.as_ref().unwrap().status + rate / cons.power().capacity)
            } else if b.should_consume_power {
                coverage
            } else {
                let estimate = Mathf::min(
                    1.0,
                    produced / (needed + cons.power().usage * b.delta(delta)),
                );
                if estimate.is_nan() {
                    0.0
                } else {
                    estimate
                }
            };
            world.building_mut(id).power.as_mut().unwrap().status = status;
        }
    }

    pub fn update(&mut self, world: &mut impl PowerWorld, delta: f32) {
        if self.consumers.first().is_some_and(|id| world.cheating(id)) {
            for id in &self.consumers {
                world.building_mut(id).power.as_mut().unwrap().status = 1.0;
            }
            self.last_power_needed = 1.0;
            self.last_power_produced = 1.0;
            return;
        }
        let needed = self.power_needed(world, delta);
        let mut produced = self.power_produced(world, delta);
        self.last_power_needed = needed;
        self.last_power_produced = produced;
        self.last_scaled_power_in = (produced + self.energy_delta) / delta;
        self.last_scaled_power_out = needed / delta;
        self.last_capacity = self.total_battery_capacity(world);
        self.last_power_stored = self.battery_stored(world);
        self.power_balance[self.balance_index] = (produced - needed + self.energy_delta) / delta;
        self.balance_index = (self.balance_index + 1) % 60;
        self.balance_samples = (self.balance_samples + 1).min(60);
        self.energy_delta = 0.0;
        if !(self.consumers.is_empty() && self.producers.is_empty() && self.batteries.is_empty()) {
            let mut charged = false;
            if !Mathf::equal(needed, produced) {
                if needed > produced {
                    let used = self.use_batteries(world, needed - produced);
                    produced += used;
                    self.last_power_produced += used;
                } else if produced > needed {
                    charged = true;
                    produced -= self.charge_batteries(world, produced - needed);
                }
            }
            self.distribute_power(world, needed, produced, charged, delta);
        }
    }

    pub fn add(&mut self, world: &mut impl PowerWorld, id: &BuildingRef) {
        let block = world.block(&world.building(id).block);
        let produces = block.outputs_power;
        let consumes = block.consumes_power;
        let buffered = block
            .cons_power
            .as_ref()
            .is_some_and(|p| p.power().buffered);
        let has_consumer = block.cons_power.is_some();
        self.add_fields(
            world.building_mut(id),
            produces,
            consumes,
            buffered,
            has_consumer,
        );
    }

    /// Building.init creates its graph before Tile.build receives that object.
    pub fn add_building(&mut self, building: &mut Building, block: &Block) {
        self.add_fields(
            building,
            block.outputs_power,
            block.consumes_power,
            block
                .cons_power
                .as_ref()
                .is_some_and(|p| p.power().buffered),
            block.cons_power.is_some(),
        );
    }

    fn add_fields(
        &mut self,
        building: &mut Building,
        produces: bool,
        consumes: bool,
        buffered: bool,
        has_consumer: bool,
    ) {
        let Some(power) = building.power.as_mut() else {
            return;
        };
        if power.graph == self.graph_id && power.init {
            return;
        }
        power.graph = self.graph_id;
        power.init = true;
        let id = building.object_ref();
        self.all.push(id.clone());
        if produces && consumes && !buffered {
            self.producers.push(id.clone());
            self.consumers.push(id.clone());
        } else if produces && consumes {
            self.batteries.push(id.clone());
        } else if produces {
            self.producers.push(id.clone());
        } else if consumes && has_consumer {
            self.consumers.push(id.clone());
        }
    }

    /// Returns the ID of the surviving graph, choosing the larger graph just
    /// as Java's addGraph does. The graph scheduler must unregister the loser.
    pub fn merge(&mut self, other: &mut Self, world: &mut impl PowerWorld) -> i32 {
        if self.graph_id == other.graph_id {
            return self.graph_id;
        }
        if other.all.len() > self.all.len() {
            return other.merge(self, world);
        }
        other.remove_updater();
        for id in &other.all {
            self.add(world, id);
        }
        self.check_add(world.power_graph_group());
        self.graph_id
    }

    pub fn check_add(&mut self, group: &EntityIdGroup) {
        if self.updater_id.is_some() && !self.updater_active {
            group.add(self.graph_id);
            self.updater_group = Some(group.clone());
            self.updater_active = true;
        }
    }

    pub(crate) fn remove_updater(&mut self) {
        if let Some(group) = self.updater_group.take() {
            group.remove(self.graph_id);
            self.updater_active = false;
        }
    }

    pub fn clear(&mut self) {
        self.all.clear();
        self.producers.clear();
        self.consumers.clear();
        self.batteries.clear();
        self.remove_updater();
    }

    pub fn remove_list(&mut self, tile: &BuildingRef) {
        for list in [
            &mut self.all,
            &mut self.producers,
            &mut self.consumers,
            &mut self.batteries,
        ] {
            if let Some(index) = list.iter().position(|id| id == tile) {
                list.swap_remove(index);
            }
        }
    }

    /// Returns the replaced graph IDs whose updater entities Java add() removes.
    pub fn reflow(&mut self, world: &mut impl PowerWorld, tile: &BuildingRef) -> BTreeSet<i32> {
        let mut queue = VecDeque::from([tile.clone()]);
        let mut closed = HashSet::new();
        let mut replaced = BTreeSet::new();
        while let Some(child) = queue.pop_front() {
            let old_graph = world.building(&child).power.as_ref().unwrap().graph;
            if old_graph != self.graph_id && replaced.insert(old_graph) {
                // add(child) removes the previous updater before checkAdd().
                // EntityGroup's unordered removal affects the next update order.
                world.power_graph_group().remove(old_graph);
            }
            self.add(world, &child);
            self.check_add(world.power_graph_group());
            for next in world.power_connections(&child) {
                if closed.insert(world.building(&next).pos()) {
                    queue.push_back(next);
                }
            }
        }
        replaced
    }

    /// Invalidates this graph and returns the newly separated branches.
    pub fn remove(
        &mut self,
        world: &mut impl PowerWorld,
        tile: &BuildingRef,
        delta: f32,
    ) -> Vec<Self> {
        let mut graphs = Vec::new();
        for other in world.power_connections(tile) {
            if world.building(&other).power.as_ref().unwrap().graph != self.graph_id {
                continue;
            }
            let mut graph = Self::new();
            graph.check_add(world.power_graph_group());
            self.remove_updater();
            graph.add(world, &other);
            let mut queue = VecDeque::from([other]);
            while let Some(child) = queue.pop_front() {
                graph.add(world, &child);
                for next in world.power_connections(&child) {
                    if &next != tile
                        && world.building(&next).power.as_ref().unwrap().graph != graph.graph_id
                    {
                        graph.add(world, &next);
                        queue.push_back(next);
                    }
                }
            }
            graph.update(world, delta);
            graphs.push(graph);
        }
        self.remove_updater();
        graphs
    }
}
