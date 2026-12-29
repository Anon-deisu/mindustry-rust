// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/power/ConsumeGenerator.java
// Source: core/src/mindustry/world/blocks/power/ThermalGenerator.java
use super::{power_generator::GeneratorBuild, power_graph::PowerGraph, power_node::PowerNode};
use crate::{
    TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    entities::{Unit, UnitCombatAccess},
    world::{
        Block, Building, BuildingRef,
        blocks::{
            Attributes,
            distribution::runtime::{LogisticsRuntime, LogisticsState},
        },
        consumers::{ConsumerContext, ConsumptionState},
    },
};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct PowerEnvironment {
    pub solar_multiplier: f32,
    pub lighting: bool,
    pub ambient_alpha: f32,
    pub attributes: Attributes,
}
impl Default for PowerEnvironment {
    fn default() -> Self {
        Self {
            solar_multiplier: 1.0,
            lighting: false,
            ambient_alpha: 0.0,
            attributes: Attributes::default(),
        }
    }
}
#[derive(Clone, Debug)]
pub enum PowerEvent {
    Effect {
        position: TilePosition,
        name: String,
        x: f32,
        y: f32,
    },
    GeneratorPressureExplode {
        position: TilePosition,
    },
}

impl LogisticsRuntime {
    pub fn prepare_power_consumption(
        &mut self,
        building: &Building,
        block: &Block,
        content: ConsumerContext<'_>,
        mut state: ConsumptionState,
    ) -> ConsumptionState {
        state.should_consume = self.should_consume(building);
        let generator = match self.states.get_ref_mut(&building.reference) {
            Some(LogisticsState::ConsumeGenerator(generator)) => Some(generator),
            Some(LogisticsState::HeaterGenerator(generator)) => Some(&mut generator.consumer),
            _ => None,
        };
        if let Some(generator) = generator {
            state.trigger_valid = generator.generator.generate_time > 0.0;
            if building.enabled || state.cheating || !block.has_consumers {
                let definition = self.definitions.get(&building.block.object_id()).unwrap();
                let filter = {
                    let config = definition.borrow();
                    let config = match &*config {
                        crate::world::blocks::distribution::runtime::LogisticsBlock::ConsumeGenerator(config) => config,
                        crate::world::blocks::distribution::runtime::LogisticsBlock::HeaterGenerator(config) => &config.consumer,
                        _ => unreachable!("generator state has its original generator definition"),
                    };
                    config
                        .filter_item
                        .as_ref()
                        .or(config.filter_liquid.as_ref())
                        .cloned()
                };
                if let Some(filter) = filter {
                    let multiplier = filter.efficiency_multiplier(building, content);
                    if multiplier > 0.0 {
                        generator.efficiency_multiplier = multiplier;
                    }
                }
            }
        }
        state
    }
}

/// Original-reference graph access for synchronous building lifecycle callbacks.
/// The same canonical UnitWorld is borrowed, so carried/retired graph members
/// are resolved without publishing temporary live buildings.
struct ReferencePowerWorld<'a, 'units> {
    world: &'a mut World,
    access: &'a mut UnitCombatAccess<'units>,
    detached_unit: Option<&'a mut Unit>,
    detached_building: Option<&'a mut Building>,
}
impl super::PowerWorld for ReferencePowerWorld<'_, '_> {
    fn building(&self, reference: &BuildingRef) -> &Building {
        crate::world::blocks::defense::block_unit_world::resolve_building(
            self.world,
            self.access,
            reference,
            self.detached_unit.as_deref(),
            self.detached_building.as_deref(),
        )
    }
    fn building_mut(&mut self, reference: &BuildingRef) -> &mut Building {
        crate::world::blocks::defense::block_unit_world::resolve_building_mut(
            self.world,
            self.access,
            reference,
            self.detached_unit.as_deref_mut(),
            self.detached_building.as_deref_mut(),
        )
    }
    fn block(&self, reference: &crate::ctype::ContentRef) -> &Block {
        self.world.resolve_block(reference)
    }
    fn power_production(&self, reference: &BuildingRef) -> f32 {
        let building = self.building(reference);
        let parts = crate::world::blocks::defense::block_unit_world::building_ref_parts(
            self.world,
            self.access,
        );
        let payload_state = self
            .world
            .payloads
            .states
            .get(&building.id)
            .filter(|_| {
                self.world
                    .buildings
                    .get(&building.id)
                    .is_some_and(|b| b.reference == *reference)
            })
            .or_else(|| {
                self.detached_unit
                    .as_deref()
                    .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
                    .or_else(|| parts.find_payload(reference))
                    .and_then(|payload| payload.payloads.as_deref())
            });
        if let Some(state) = payload_state {
            if let Some(value) = self
                .world
                .payloads
                .payload_power_production(building, state)
            {
                return value;
            }
        }
        let state = crate::world::blocks::distribution::state_refs::state(
            self.world,
            self.access,
            reference,
            self.detached_unit.as_deref(),
            self.detached_building.as_deref(),
        );
        if let (Some(state), Some(config)) = (
            state,
            self.world
                .logistics
                .definitions
                .get(&building.block.object_id()),
        ) {
            if let Some(value) = state.generated_power(&config.borrow(), building) {
                return value;
            }
        }
        // BuildingComp.getPowerProduction, for subclasses without an override.
        0.0
    }
    fn requested_power(&self, reference: &BuildingRef) -> f32 {
        let building = self.building(reference);
        if let Some(demand) = super::super::production::ProductionRuntime::requested_power(
            self.world,
            building,
            || {
                self.detached_unit
                    .as_deref()
                    .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
                    .or_else(|| {
                        crate::world::blocks::defense::block_unit_world::building_ref_parts(
                            self.world,
                            self.access,
                        )
                        .find_payload(reference)
                    })
            },
        ) {
            return demand;
        }
        if self
            .world
            .defense
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(_)
                )
            })
        {
            let parts = crate::world::blocks::defense::block_unit_world::building_ref_parts(
                self.world,
                self.access,
            );
            let payload = self
                .detached_unit
                .as_deref()
                .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
                .or_else(|| parts.find_payload(reference));
            let state = payload
                .and_then(|p| p.defense.as_ref())
                .and_then(|p| p.defense.as_ref())
                .or_else(|| self.world.defense.states.get(&building.id))
                .unwrap();
            let crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state) = state
            else {
                unreachable!()
            };
            let unit =
                self.access
                    .resolve_ref(self.world, &state.unit, self.detached_unit.as_deref());
            let block = self.world.resolve_block(&building.block);
            let should_consume = !unit.plans.is_empty()
                && !building.is_heal_suppressed(block.suppressable, self.world.time);
            return block
                .cons_power
                .as_ref()
                .unwrap()
                .power()
                .requested_power(building, should_consume);
        }
        if self
            .world
            .defense
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(_)
                )
            })
        {
            let parts = crate::world::blocks::defense::block_unit_world::building_ref_parts(
                self.world,
                self.access,
            );
            let payload = self
                .detached_unit
                .as_deref()
                .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
                .or_else(|| parts.find_payload(reference));
            let state = payload
                .and_then(|p| p.defense.as_ref())
                .and_then(|p| p.defense.as_ref())
                .or_else(|| self.world.defense.states.get(&building.id))
                .unwrap();
            let crate::world::blocks::defense::runtime::DefenseState::RepairTurret(state) = state
            else {
                unreachable!()
            };
            let power = self
                .world
                .resolve_block(&building.block)
                .cons_power
                .as_ref()
                .unwrap()
                .power();
            return power.requested_power(building, power.repair_demand(building, state));
        }
        if self
            .world
            .cargo
            .definitions
            .contains_key(&building.block.object_id())
        {
            let body = self.world.cargo.state_ref(reference);
            return self
                .world
                .resolve_block(&building.block)
                .cons_power
                .as_ref()
                .unwrap()
                .power()
                .requested_power(building, body.borrow().should_consume(building));
        }
        if self
            .world
            .defense
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    crate::world::blocks::defense::runtime::DefenseBlock::RepairTower(_)
                )
            })
        {
            let parts = crate::world::blocks::defense::block_unit_world::building_ref_parts(
                self.world,
                self.access,
            );
            let payload = self
                .detached_unit
                .as_deref()
                .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
                .or_else(|| parts.find_payload(reference));
            let state = payload
                .and_then(|p| p.defense.as_ref())
                .and_then(|p| p.defense.as_ref())
                .or_else(|| self.world.defense.states.get(&building.id))
                .unwrap();
            let crate::world::blocks::defense::runtime::DefenseState::RepairTower(state) = state
            else {
                unreachable!()
            };
            return self
                .world
                .resolve_block(&building.block)
                .cons_power
                .as_ref()
                .unwrap()
                .power()
                .requested_power(building, state.should_consume());
        }
        let parts = crate::world::blocks::defense::block_unit_world::building_ref_parts(
            self.world,
            self.access,
        );
        let payload_state = self
            .world
            .payloads
            .states
            .get(&building.id)
            .filter(|_| {
                self.world
                    .buildings
                    .get(&building.id)
                    .is_some_and(|b| b.reference == *reference)
            })
            .or_else(|| {
                self.detached_unit
                    .as_deref()
                    .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
                    .or_else(|| parts.find_payload(reference))
                    .and_then(|payload| payload.payloads.as_deref())
            });
        if let Some(state) = payload_state {
            if let Some(value) =
                self.world
                    .payloads
                    .payload_requested_power(building, state, &self.world.blocks)
            {
                return value;
            }
        }
        let state = crate::world::blocks::distribution::state_refs::state(
            self.world,
            self.access,
            reference,
            self.detached_unit.as_deref(),
            self.detached_building.as_deref(),
        );
        let definition = self.world.logistics.definition(&building.block);
        let should_consume = match (definition.as_deref(), state) {
            (
                Some(crate::world::blocks::distribution::runtime::LogisticsBlock::LaunchPad(
                    config,
                )),
                Some(LogisticsState::LaunchPad(state)),
            ) => state.should_consume(config),
            (_, Some(state)) => state.should_consume(building),
            _ => building.should_consume(),
        };
        self.world
            .resolve_block(&building.block)
            .cons_power
            .as_ref()
            .unwrap()
            .power()
            .requested_power(building, should_consume)
    }
    fn cheating(&self, reference: &BuildingRef) -> bool {
        self.world
            .logistics
            .cheating_teams
            .contains(&self.building(reference).team)
    }
    fn power_connections(&self, reference: &BuildingRef) -> Vec<BuildingRef> {
        let building = self.building(reference);
        let Some(power) = &building.power else {
            return Vec::new();
        };
        let block = self.world.resolve_block(&building.block);
        let mut result = Vec::new();
        for other_ref in &building.proximity {
            let Some(other) = self.try_building(other_ref) else {
                continue;
            };
            let other_block = self.world.resolve_block(&other.block);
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
                result.push(other_ref.clone());
            }
        }
        for &position in &power.links {
            if let Some(other_ref) = self.world.current_build_ref(position) {
                let Some(other) = self.try_building(&other_ref) else {
                    continue;
                };
                if other.power.is_some() && other.team == building.team {
                    result.push(other_ref);
                }
            }
        }
        result
    }
}

impl ReferencePowerWorld<'_, '_> {
    fn try_building(&self, reference: &BuildingRef) -> Option<&Building> {
        if let Some(building) = self
            .detached_building
            .as_deref()
            .filter(|building| building.reference == *reference)
        {
            return Some(building);
        }
        if let Some(unit) = self.detached_unit.as_deref() {
            if let Some(payload) = crate::world::building_ref::find_in_unit(unit, reference) {
                return Some(&payload.build);
            }
        }
        crate::world::blocks::defense::block_unit_world::building_ref_parts(self.world, self.access)
            .try_resolve(reference)
    }

    fn node_link_valid(&self, receiver: &BuildingRef, other: Option<&BuildingRef>) -> bool {
        use super::PowerWorld;
        let Some(other) = other else {
            return false;
        };
        let building = self.building(receiver);
        let other = self.building(other);
        let config = PowerNode::definition_ref(self.world, &building.block).unwrap();
        config.link_valid_buildings(self.world, building, other, true)
    }

    fn reflow_configured_node(&mut self, receiver: &BuildingRef, delta: f32) -> i32 {
        let mut graph = PowerGraph::new();
        let replaced = graph.reflow(self, receiver);
        for old in replaced {
            self.world.retire_power_graph(old);
        }
        graph.update(self, delta);
        let id = graph.id();
        self.world.logistics.graphs.insert(id, graph);
        id
    }

    fn configure_node_link(
        &mut self,
        receiver: &BuildingRef,
        target: TilePosition,
        delta: f32,
    ) -> bool {
        use super::PowerWorld;
        let other = self.world.current_build_ref(target);
        let contains = self
            .building(receiver)
            .power
            .as_ref()
            .unwrap()
            .links
            .contains(&target);
        let valid = other
            .as_ref()
            .is_some_and(|other| self.building(other).power.is_some());
        if contains {
            let position = self.building(receiver).pos();
            let links = &mut self.building_mut(receiver).power.as_mut().unwrap().links;
            let index = links.iter().position(|&link| link == target).unwrap();
            links.remove(index);
            if valid {
                let links = &mut self
                    .building_mut(other.as_ref().unwrap())
                    .power
                    .as_mut()
                    .unwrap()
                    .links;
                if let Some(index) = links.iter().position(|&link| link == position) {
                    links.remove(index);
                }
            }
            let first = self.reflow_configured_node(receiver, delta);
            if valid {
                let other = other.as_ref().unwrap();
                if self.building(other).power.as_ref().unwrap().graph != first {
                    self.reflow_configured_node(other, delta);
                }
            }
            true
        } else if self.node_link_valid(receiver, other.as_ref()) && valid && {
            let building = self.building(receiver);
            let config = PowerNode::definition_ref(self.world, &building.block).unwrap();
            (building.power.as_ref().unwrap().links.len() as i32) < config.max_nodes
        } {
            let other = other.as_ref().unwrap();
            let position = self.building(receiver).pos();
            let other_position = self.building(other).pos();
            let links = &mut self.building_mut(receiver).power.as_mut().unwrap().links;
            if !links.contains(&other_position) {
                links.push(other_position);
            }
            if self.building(other).team == self.building(receiver).team {
                let links = &mut self.building_mut(other).power.as_mut().unwrap().links;
                if !links.contains(&position) {
                    links.push(position);
                }
            }
            // Both callbacks invoke receiver.power.graph.addGraph(other.power.graph).
            self.world.beam_merge_power_ref(
                receiver,
                other,
                self.access,
                self.detached_unit.as_deref_mut(),
                self.detached_building.as_deref_mut(),
            );
            true
        } else {
            false
        }
    }

    fn configure_node_offsets(&mut self, receiver: &BuildingRef, offsets: &[[i32; 2]], delta: f32) {
        use super::PowerWorld;
        // The source explicitly copies IntSeq before invoking each Integer handler.
        let old = self
            .building(receiver)
            .power
            .as_ref()
            .unwrap()
            .links
            .clone();
        for target in old {
            self.configure_node_link(receiver, target, delta);
        }
        for &[dx, dy] in offsets {
            let building = self.building(receiver);
            let x = building.tile_x().wrapping_add(dx);
            let y = building.tile_y().wrapping_add(dy);
            let target = (x as i16 as i32) << 16 | y as i16 as u16 as i32;
            self.configure_node_link(receiver, target, delta);
        }
    }

    fn reflow_team_branch(&mut self, receiver: &BuildingRef) {
        let mut graph = PowerGraph::new();
        let replaced = graph.reflow(self, receiver);
        for old in replaced {
            self.world.retire_power_graph(old);
        }
        self.world.logistics.graphs.insert(graph.id(), graph);
    }
    fn update_power_graph(&mut self, receiver: &BuildingRef) {
        use super::PowerWorld;
        let connections = self.power_connections(receiver);
        for other in connections {
            let Some(power) = self.building(&other).power.as_ref() else {
                continue;
            };
            let first = power.graph;
            let second = self.building(receiver).power.as_ref().unwrap().graph;
            if first == second {
                continue;
            }
            let mut a = self.world.take_power_graph(first);
            let mut b = self.world.take_power_graph(second);
            let survivor = a.merge(&mut b, self);
            let (graph, retired) = if survivor == a.id() { (a, b) } else { (b, a) };
            self.world
                .logistics
                .retired_graphs
                .insert(retired.id(), retired);
            self.world.logistics.graphs.insert(survivor, graph);
        }
    }
}

impl World {
    /// Tile.setTeams bulk conversion creates a fresh graph for each captured
    /// network branch and retires every replaced graph updater.
    pub(crate) fn reflow_team_power_ref(
        &mut self,
        receiver: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
    ) {
        let mut context = ReferencePowerWorld {
            world: self,
            access,
            detached_unit: None,
            detached_building: None,
        };
        let mut graph = PowerGraph::new();
        let replaced = graph.reflow(&mut context, receiver);
        for old in replaced {
            context.world.retire_power_graph(old);
        }
        context.world.logistics.graphs.insert(graph.id(), graph);
    }

    /// Tile.setTeams reflows first, then merges only same-team linked graphs.
    pub(crate) fn update_team_power_ref(
        &mut self,
        receiver: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
    ) {
        ReferencePowerWorld {
            world: self,
            access,
            detached_unit: None,
            detached_building: None,
        }
        .update_power_graph(receiver);
    }

    /// PowerNode's registered Integer handler on the original live, carried,
    /// retired, or synchronously detached receiver.
    pub fn configure_power_link_ref(
        &mut self,
        receiver: &BuildingRef,
        target: TilePosition,
        access: &mut UnitCombatAccess<'_>,
        delta: f32,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> bool {
        ReferencePowerWorld {
            world: self,
            access,
            detached_unit,
            detached_building,
        }
        .configure_node_link(receiver, target, delta)
    }

    /// Point2[] invokes the same registered Integer handler for every old and
    /// new link; receiver identity is retained across all graph callbacks.
    pub fn configure_power_offsets_ref(
        &mut self,
        receiver: &BuildingRef,
        offsets: &[[i32; 2]],
        access: &mut UnitCombatAccess<'_>,
        delta: f32,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) {
        ReferencePowerWorld {
            world: self,
            access,
            detached_unit,
            detached_building,
        }
        .configure_node_offsets(receiver, offsets, delta);
    }

    /// BeamNode.updateDirections creates this original graph before testing
    /// whether the old endpoint belongs to it after the first reflow.
    pub(crate) fn beam_reflow_power_ref(
        &mut self,
        receiver: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> i32 {
        let mut context = ReferencePowerWorld {
            world: self,
            access,
            detached_unit,
            detached_building,
        };
        let mut graph = PowerGraph::new();
        let id = graph.id();
        let replaced = graph.reflow(&mut context, receiver);
        for old in replaced {
            context.world.retire_power_graph(old);
        }
        context.world.logistics.graphs.insert(id, graph);
        id
    }
    /// BeamNode invokes this.power.graph.addGraph(next.power.graph), preserving
    /// the source receiver when equally sized graphs are merged.
    pub(crate) fn beam_merge_power_ref(
        &mut self,
        receiver: &BuildingRef,
        next: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) {
        use super::PowerWorld;
        let mut context = ReferencePowerWorld {
            world: self,
            access,
            detached_unit,
            detached_building,
        };
        let first = context.building(receiver).power.as_ref().unwrap().graph;
        let second = context.building(next).power.as_ref().unwrap().graph;
        if first == second {
            return;
        }
        let mut a = context.world.take_power_graph(first);
        let mut b = context.world.take_power_graph(second);
        let survivor = a.merge(&mut b, &mut context);
        let (graph, retired) = if survivor == a.id() { (a, b) } else { (b, a) };
        context
            .world
            .logistics
            .retired_graphs
            .insert(retired.id(), retired);
        context.world.logistics.graphs.insert(survivor, graph);
    }
    fn take_power_graph(&mut self, id: i32) -> PowerGraph {
        match self.logistics.graphs.remove(&id) {
            Some(graph) => graph,
            None => self.logistics.retired_graphs.remove(&id).unwrap(),
        }
    }
    /// BuildingComp.onProximityAdded -> updatePowerGraph. The source invokes
    /// other.power.graph.addGraph(this.power.graph), including its tie order.
    pub fn power_proximity_added_ref(
        &mut self,
        receiver: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        _frame: &mut UnitFrameContext<'_, '_>,
    ) {
        use super::PowerWorld;
        let mut context = ReferencePowerWorld {
            world: self,
            access,
            detached_unit: None,
            detached_building: None,
        };
        if context.building(receiver).power.is_none() {
            return;
        }
        context.update_power_graph(receiver);
    }
    pub fn update_power_graphs_ref(&mut self, delta: f32, access: &mut UnitCombatAccess<'_>) {
        let ids: Vec<_> = self.logistics.graphs.keys().copied().collect();
        let mut context = ReferencePowerWorld {
            world: self,
            access,
            detached_unit: None,
            detached_building: None,
        };
        for id in ids {
            let mut graph = context.world.logistics.graphs.remove(&id).unwrap();
            if graph.updater_active {
                graph.update(&mut context, delta);
            }
            context.world.logistics.graphs.insert(id, graph);
        }
    }
    /// Reads the same graph object whether its updater remains in Groups.powerGraph
    /// or it is retained by a captured/removed Building reference.
    pub fn power_graph(&self, id: i32) -> &PowerGraph {
        match self.logistics.graphs.get(&id) {
            Some(graph) => graph,
            None => &self.logistics.retired_graphs[&id],
        }
    }
    fn retire_power_graph(&mut self, id: i32) {
        if let Some(mut graph) = self.logistics.graphs.remove(&id) {
            graph.updater_active = false;
            self.logistics.retired_graphs.insert(id, graph);
        } else {
            self.logistics
                .retired_graphs
                .get_mut(&id)
                .unwrap()
                .updater_active = false;
        }
    }
    pub fn configure_power_link(&mut self, position: TilePosition, target: TilePosition) -> bool {
        let contains = self
            .build_at(position)
            .unwrap()
            .power
            .as_ref()
            .unwrap()
            .links
            .contains(&target);
        let valid = self.build_at(target).is_some_and(|b| b.power.is_some());
        if contains {
            self.build_at_mut(position)
                .unwrap()
                .power
                .as_mut()
                .unwrap()
                .links
                .retain(|&link| link != target);
            if valid {
                self.build_at_mut(target)
                    .unwrap()
                    .power
                    .as_mut()
                    .unwrap()
                    .links
                    .retain(|&link| link != position);
            }
            self.reflow_power_branches(&[position, target]);
            true
        } else if valid && {
            let config = PowerNode::definition(self, position).unwrap();
            config.link_valid(self, position, target, true)
                && self
                    .build_at(position)
                    .unwrap()
                    .power
                    .as_ref()
                    .unwrap()
                    .links
                    .len()
                    < config.max_nodes as usize
        } {
            let other_position = self.build_at(target).unwrap().pos();
            let links = &mut self
                .build_at_mut(position)
                .unwrap()
                .power
                .as_mut()
                .unwrap()
                .links;
            if !links.contains(&other_position) {
                links.push(other_position);
            }
            let other = self.build_at_mut(target).unwrap().power.as_mut().unwrap();
            if !other.links.contains(&position) {
                other.links.push(position);
            }
            self.merge_power_graphs(position, target);
            true
        } else {
            false
        }
    }
    pub fn configure_power_offsets(&mut self, position: TilePosition, offsets: &[[i32; 2]]) {
        let old = self
            .build_at(position)
            .unwrap()
            .power
            .as_ref()
            .unwrap()
            .links
            .clone();
        for target in old {
            self.configure_power_link(position, target);
        }
        let b = self.build_at(position).unwrap();
        let x = b.tile_x();
        let y = b.tile_y();
        for [dx, dy] in offsets {
            let target = ((x + dx) as i16 as i32) << 16 | (y + dy) as i16 as u16 as i32;
            self.configure_power_link(position, target);
        }
    }
    pub fn power_link_offsets(&self, position: TilePosition) -> Vec<[i32; 2]> {
        let b = self.build_at(position).unwrap();
        b.power
            .as_ref()
            .unwrap()
            .links
            .iter()
            .map(|&link| {
                [
                    (link >> 16) as i16 as i32 - b.tile_x(),
                    link as i16 as i32 - b.tile_y(),
                ]
            })
            .collect()
    }
    pub fn merge_power_graphs(&mut self, first: TilePosition, second: TilePosition) {
        let first = self.build_at(first).unwrap().object_ref();
        let second = self.build_at(second).unwrap().object_ref();
        self.merge_power_graphs_ref(&first, &second);
    }
    pub fn merge_power_graphs_ref(&mut self, first: &BuildingRef, second: &BuildingRef) {
        let first = super::super::distribution::runtime::world_power_building(self, first)
            .power
            .as_ref()
            .unwrap()
            .graph;
        let second = super::super::distribution::runtime::world_power_building(self, second)
            .power
            .as_ref()
            .unwrap()
            .graph;
        if first == second {
            return;
        }
        let mut a = self.take_power_graph(first);
        let mut b = self.take_power_graph(second);
        let survivor = a.merge(&mut b, self);
        let (graph, retired) = if survivor == a.id() { (a, b) } else { (b, a) };
        self.logistics.retired_graphs.insert(retired.id(), retired);
        self.logistics.graphs.insert(survivor, graph);
    }
    fn reflow_power_branches(&mut self, starts: &[TilePosition]) {
        let mut old_ids = BTreeSet::new();
        let mut new_ids = BTreeSet::new();
        for &position in starts {
            let Some(build) = self.build_at(position) else {
                continue;
            };
            let Some(power) = &build.power else {
                continue;
            };
            if new_ids.contains(&power.graph) {
                continue;
            }
            let mut graph = PowerGraph::new();
            let reference = self.build_at(position).unwrap().object_ref();
            old_ids.extend(graph.reflow(self, &reference));
            graph.update(self, 1.0);
            new_ids.insert(graph.id());
            self.logistics.graphs.insert(graph.id(), graph);
        }
        for old in old_ids {
            self.retire_power_graph(old);
        }
    }
    /// BuildingComp.changeTeam's power branch, after the same original team changes.
    pub fn change_team_power_ref(
        &mut self,
        receiver: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) {
        use super::PowerWorld;
        let mut context = ReferencePowerWorld {
            world: self,
            access,
            detached_unit,
            detached_building,
        };
        let old_graph = context.building(receiver).power.as_ref().unwrap().graph;
        let mut index = 0;
        while index < context.building(receiver).proximity.len() {
            let other = context.building(receiver).proximity[index].clone();
            let other_building = context.building(&other);
            let split = other_building.team != context.building(receiver).team
                && other_building
                    .power
                    .as_ref()
                    .is_some_and(|power| power.graph == old_graph);
            if split {
                context.reflow_team_branch(&other);
            }
            index += 1;
        }
        let mut index = 0;
        while index
            < context
                .building(receiver)
                .power
                .as_ref()
                .unwrap()
                .links
                .len()
        {
            let position = context.building(receiver).power.as_ref().unwrap().links[index];
            let other = context.world.current_build_ref(position);
            let split = other.as_ref().is_some_and(|other| {
                let building = context.building(other);
                building.team != context.building(receiver).team
                    && building
                        .power
                        .as_ref()
                        .is_some_and(|power| power.graph == old_graph)
            });
            if split {
                let other = other.unwrap();
                context
                    .building_mut(receiver)
                    .power
                    .as_mut()
                    .unwrap()
                    .links
                    .remove(index);
                let position = context.building(receiver).pos();
                let links = &mut context.building_mut(&other).power.as_mut().unwrap().links;
                if let Some(index) = links.iter().position(|&link| link == position) {
                    links.remove(index);
                }
                context.reflow_team_branch(&other);
            } else {
                index += 1;
            }
        }
        context.reflow_team_branch(receiver);
        context.update_power_graph(receiver);
    }
    pub fn auto_link_power(&mut self, position: TilePosition) {
        let potential_links = PowerNode::definition(self, position)
            .map(|config| config.potential_links(self, position));
        if let Some(potential_links) = potential_links {
            if !self
                .build_at(position)
                .unwrap()
                .power
                .as_ref()
                .unwrap()
                .links
                .is_empty()
            {
                return;
            }
            for other in potential_links {
                self.configure_power_link(position, other);
            }
        } else {
            let b = self.build_at(position).unwrap();
            let block = self.resolve_block(&b.block);
            if !block.connected_power {
                return;
            }
            let mut graphs = BTreeSet::from([b.power.as_ref().unwrap().graph]);
            for neighbor in &b.proximity {
                let other =
                    super::super::distribution::runtime::world_power_building(self, neighbor);
                let other_block = self.resolve_block(&other.block);
                if let Some(power) = &other.power {
                    if !(block.consumes_power
                        && other_block.consumes_power
                        && !block.outputs_power
                        && !other_block.outputs_power)
                    {
                        graphs.insert(power.graph);
                    }
                }
            }
            let mut nodes: Vec<_> = self
                .buildings
                .values()
                .filter(|other| {
                    other.team == b.team
                        && other.tile != position
                        && !b.proximity.contains(&other.object_ref())
                })
                .filter_map(|other| {
                    PowerNode::definition(self, other.tile)
                        .filter(|node| {
                            node.autolink
                                && other.power.as_ref().unwrap().links.len()
                                    < node.max_nodes as usize
                                && PowerNode::overlaps(
                                    other,
                                    b,
                                    block,
                                    node.laser_range * crate::world::TILE_SIZE,
                                )
                                && !PowerNode::insulated(self, position, other.tile)
                        })
                        .map(|_| other.tile)
                })
                .collect();
            nodes.sort_by(|a, bpos| {
                let a = self.build_at(*a).unwrap();
                let c = self.build_at(*bpos).unwrap();
                ((a.x - b.x).powi(2) + (a.y - b.y).powi(2))
                    .total_cmp(&((c.x - b.x).powi(2) + (c.y - b.y).powi(2)))
            });
            for node in nodes {
                let graph = self.build_at(node).unwrap().power.as_ref().unwrap().graph;
                if graphs.insert(graph) {
                    self.configure_power_link(node, position);
                }
            }
        }
    }
    pub fn power_attribute_sum(&self, position: TilePosition, attribute: usize) -> f32 {
        let b = self.build_at(position).unwrap();
        let block = self.resolve_block(&b.block);
        let offset = -(block.size - 1) / 2;
        let mut sum = 0.0;
        for dx in 0..block.size {
            for dy in 0..block.size {
                let tile = self
                    .tiles
                    .getn(b.tile_x() + offset + dx, b.tile_y() + offset + dy);
                let deep = self.floor(&tile.floor).is_some_and(|floor| floor.is_deep());
                if !(!block.floating && !block.placeable_liquid && deep) {
                    sum += self.resolve_block(&tile.floor).attributes.get(attribute);
                }
            }
        }
        sum
    }
    pub fn update_thermal_generator_ref(
        &mut self,
        combat: &mut crate::entities::CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
    ) -> std::io::Result<()> {
        self.update_thermal_generator_ref_with_detached(
            combat, access, frame, receiver, delta, None,
        )
    }

    /// Building.updatePayload runs the same consumption and updateTile on the
    /// original generator held by its unit or building carrier.
    pub fn update_thermal_generator_payload_ref(
        &mut self,
        combat: &mut crate::entities::CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        mut detached_unit: Option<&mut Unit>,
    ) -> std::io::Result<()> {
        let pass = super::reactor_runtime::with_reactor_detached(
            self,
            access,
            receiver,
            detached_unit.as_deref_mut(),
            |building, _, block, _, content, _, _| {
                building.update_time_scale(delta);
                let mut consumption = ConsumptionState::base(building);
                consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
                building.update_consumption(block, delta, consumption, content)
            },
        );
        if let Some(pass) = pass {
            pass.finish(
                self,
                combat,
                access,
                frame,
                detached_unit.as_deref_mut(),
                None,
            )?;
        }
        let building = crate::world::blocks::defense::block_unit_world::resolve_building(
            self,
            access,
            receiver,
            detached_unit.as_deref(),
            None,
        );
        if building.enabled || !self.resolve_block(&building.block).no_update_disabled {
            self.update_thermal_generator_ref_with_detached(
                combat,
                access,
                frame,
                receiver,
                delta,
                detached_unit,
            )?;
        }
        Ok(())
    }

    fn update_thermal_generator_ref_with_detached(
        &mut self,
        combat: &mut crate::entities::CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        mut detached_unit: Option<&mut Unit>,
    ) -> std::io::Result<()> {
        use crate::world::blocks::{
            defense::block_unit_world::{resolve_building, resolve_building_mut},
            distribution::{runtime::LogisticsBlock, state_refs},
            liquid::transfer_refs::dump_liquid_ref,
        };
        let block = resolve_building(self, access, receiver, detached_unit.as_deref(), None)
            .block
            .clone();
        let definition = self.logistics.definitions[&block.object_id()].clone();
        let environment = {
            let config = definition.borrow();
            let LogisticsBlock::ThermalGenerator(config) = &*config else {
                unreachable!()
            };
            self.logistics
                .power_environment
                .attributes
                .get(config.attribute)
        };
        let LogisticsState::ThermalGenerator(state) =
            state_refs::state_mut(self, access, receiver, detached_unit.as_deref_mut(), None)
                .unwrap()
        else {
            unreachable!()
        };
        state.generator.production_efficiency = state.sum + environment;
        let production_efficiency = state.generator.production_efficiency;
        let emit = {
            let config = definition.borrow();
            let LogisticsBlock::ThermalGenerator(config) = &*config else {
                unreachable!()
            };
            production_efficiency > 0.1
                && crate::arc::math::Mathf::chance_delta(
                    &mut self.rng,
                    config.effect_chance as f64,
                    delta,
                )
        };
        if emit {
            let building = resolve_building(self, access, receiver, detached_unit.as_deref(), None);
            let (x, y) = (building.x, building.y);
            let x = x + self.rng.range(3.0);
            let y = y + self.rng.range(3.0);
            let effect = {
                let config = definition.borrow();
                let LogisticsBlock::ThermalGenerator(config) = &*config else {
                    unreachable!()
                };
                config.generate_effect.clone()
            };
            frame.emit_position_effect(
                self,
                &effect,
                x,
                y,
                0.0,
                crate::arc::graphics::Color::WHITE,
            );
        }
        let output = {
            let config = definition.borrow();
            let LogisticsBlock::ThermalGenerator(config) = &*config else {
                unreachable!()
            };
            config.output_liquid
        };
        if let Some(output) = output {
            if self.resolve_block(&block).has_liquids {
                let building =
                    resolve_building(self, access, receiver, detached_unit.as_deref(), None);
                let LogisticsState::ThermalGenerator(state) =
                    state_refs::state(self, access, receiver, detached_unit.as_deref(), None)
                        .unwrap()
                else {
                    unreachable!()
                };
                let liquid = output.liquid;
                let amount = crate::arc::math::Mathf::min(
                    state.generator.production_efficiency * building.delta(delta) * output.amount,
                    self.resolve_block(&block).liquid_capacity
                        - building.liquids.as_ref().unwrap().get(liquid),
                );
                resolve_building_mut(self, access, receiver, detached_unit.as_deref_mut(), None)
                    .liquids
                    .as_mut()
                    .unwrap()
                    .add(liquid, amount);
                dump_liquid_ref(
                    self,
                    combat,
                    access,
                    frame,
                    receiver,
                    liquid,
                    2.0,
                    -1,
                    detached_unit.as_deref_mut(),
                    None,
                )?;
            }
        }
        Ok(())
    }
}

pub fn generator_state(state: &LogisticsState) -> Option<&GeneratorBuild> {
    match state {
        LogisticsState::PowerGenerator(state) | LogisticsState::SolarGenerator(state) => {
            Some(state)
        }
        LogisticsState::ThermalGenerator(state) => Some(&state.generator),
        LogisticsState::ConsumeGenerator(state) => Some(&state.generator),
        LogisticsState::HeaterGenerator(state) => Some(&state.consumer.generator),
        LogisticsState::NuclearReactor(state) => Some(&state.generator),
        LogisticsState::ImpactReactor(state) => Some(&state.generator),
        LogisticsState::VariableReactor(state) => Some(&state.base),
        _ => None,
    }
}

impl LogisticsState {
    pub fn should_consume(&self, building: &Building) -> bool {
        match self {
            Self::ItemBridge(state) | Self::LiquidBridge(state) => {
                state.had_valid_link && building.enabled
            }
            Self::BufferedItemBridge(state) => state.bridge.had_valid_link && building.enabled,
            _ => building.should_consume(),
        }
    }
    pub fn generated_power(
        &self,
        config: &crate::world::blocks::distribution::runtime::LogisticsBlock,
        building: &Building,
    ) -> Option<f32> {
        use crate::world::blocks::distribution::runtime::LogisticsBlock;
        match (config, self) {
            (LogisticsBlock::PowerSource(config), Self::PowerNode) => {
                Some(config.power_production(building))
            }

            (LogisticsBlock::PowerGenerator(config), Self::PowerGenerator(state)) => {
                Some(state.power_production(config, building.enabled))
            }
            (LogisticsBlock::SolarGenerator(config), Self::SolarGenerator(state)) => {
                Some(state.power_production(&config.generator, building.enabled))
            }
            (LogisticsBlock::ThermalGenerator(config), Self::ThermalGenerator(state)) => Some(
                state
                    .generator
                    .power_production(&config.generator, building.enabled),
            ),
            (LogisticsBlock::ConsumeGenerator(config), Self::ConsumeGenerator(state)) => Some(
                state
                    .generator
                    .power_production(&config.generator, building.enabled),
            ),
            (LogisticsBlock::HeaterGenerator(config), Self::HeaterGenerator(state)) => Some(
                state
                    .consumer
                    .generator
                    .power_production(&config.consumer.generator, building.enabled),
            ),
            (LogisticsBlock::NuclearReactor(config), Self::NuclearReactor(state)) => Some(
                state
                    .generator
                    .power_production(&config.generator, building.enabled),
            ),
            (LogisticsBlock::VariableReactor(config), Self::VariableReactor(state)) => Some(
                state
                    .base
                    .power_production(&config.generator, building.enabled),
            ),
            (LogisticsBlock::ImpactReactor(config), Self::ImpactReactor(state)) => Some(
                state
                    .generator
                    .power_production(&config.generator, building.enabled),
            ),
            _ => None,
        }
    }
}
