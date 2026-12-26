// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/power/ConsumeGenerator.java
// Source: core/src/mindustry/world/blocks/power/ThermalGenerator.java
use super::{
    consume_generator::{ConsumeGenerator, ConsumeGeneratorBuild},
    power_generator::GeneratorBuild,
    power_graph::PowerGraph,
    power_node::PowerNode,
    thermal_generator::{ThermalGenerator, ThermalGeneratorBuild},
};
use crate::world::blocks::liquid::LiquidWorld;
use crate::{
    TilePosition,
    core::World,
    world::{
        Block, Building,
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
        if let Some(LogisticsState::ConsumeGenerator(generator)) =
            self.states.get_mut(&building.tile)
        {
            state.trigger_valid = generator.generator.generate_time > 0.0;
            if building.enabled || state.cheating || !block.has_consumers {
                let filter = block
                    .consumers
                    .iter()
                    .find(|c| c.is_item_filter())
                    .or_else(|| block.consumers.iter().find(|c| c.is_liquid_filter()));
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

impl World {
    pub fn configure_power_link(&mut self, position: TilePosition, target: TilePosition) -> bool {
        let config = PowerNode::definition(self, position).unwrap().clone();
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
        } else if valid
            && config.link_valid(self, position, target, true)
            && self
                .build_at(position)
                .unwrap()
                .power
                .as_ref()
                .unwrap()
                .links
                .len()
                < config.max_nodes as usize
        {
            self.build_at_mut(position)
                .unwrap()
                .power
                .as_mut()
                .unwrap()
                .links
                .push(target);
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
        let first = self.build_at(first).unwrap().power.as_ref().unwrap().graph;
        let second = self.build_at(second).unwrap().power.as_ref().unwrap().graph;
        if first == second {
            return;
        }
        let mut a = self.logistics.graphs.remove(&first).unwrap();
        let mut b = self.logistics.graphs.remove(&second).unwrap();
        let survivor = a.merge(&mut b, self);
        let graph = if survivor == a.id() { a } else { b };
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
            old_ids.extend(graph.reflow(self, position));
            graph.update(self, 1.0);
            new_ids.insert(graph.id());
            self.logistics.graphs.insert(graph.id(), graph);
        }
        for old in old_ids {
            self.logistics.graphs.remove(&old);
        }
    }
    /// BuildingComp.changeTeam's power branch, after the canonical team changes.
    pub fn change_team_power(&mut self, position: TilePosition) {
        let build = self.build_at(position).unwrap();
        let team = build.team;
        let old_graph = build.power.as_ref().unwrap().graph;
        let proximity = build.proximity.clone();
        for other in proximity {
            let split = self.build_at(other).is_some_and(|other| {
                other.team != team
                    && other
                        .power
                        .as_ref()
                        .is_some_and(|power| power.graph == old_graph)
            });
            if split {
                self.reflow_team_power_branch(other);
            }
        }
        let mut index = 0;
        while index
            < self
                .build_at(position)
                .unwrap()
                .power
                .as_ref()
                .unwrap()
                .links
                .len()
        {
            let link = self
                .build_at(position)
                .unwrap()
                .power
                .as_ref()
                .unwrap()
                .links[index];
            let split = self.build_at(link).is_some_and(|other| {
                other.team != team
                    && other
                        .power
                        .as_ref()
                        .is_some_and(|power| power.graph == old_graph)
            });
            if split {
                self.build_at_mut(position)
                    .unwrap()
                    .power
                    .as_mut()
                    .unwrap()
                    .links
                    .remove(index);
                let links = &mut self
                    .build_at_mut(link)
                    .unwrap()
                    .power
                    .as_mut()
                    .unwrap()
                    .links;
                if let Some(other_index) = links.iter().position(|&other| other == position) {
                    links.remove(other_index);
                }
                self.reflow_team_power_branch(link);
            } else {
                index += 1;
            }
        }
        self.reflow_team_power_branch(position);
        for other in super::PowerWorld::power_connections(self, position) {
            self.merge_power_graphs(other, position);
        }
    }
    fn reflow_team_power_branch(&mut self, position: TilePosition) {
        let mut graph = PowerGraph::new();
        let replaced = graph.reflow(self, position);
        for old in replaced {
            self.logistics.graphs.remove(&old);
        }
        self.logistics.graphs.insert(graph.id(), graph);
    }
    pub fn auto_link_power(&mut self, position: TilePosition) {
        if let Some(config) = PowerNode::definition(self, position).cloned() {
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
            for other in config.potential_links(self, position) {
                self.configure_power_link(position, other);
            }
        } else {
            let b = self.build_at(position).unwrap();
            let block = self.block(b.block);
            if !block.connected_power {
                return;
            }
            let mut graphs = BTreeSet::from([b.power.as_ref().unwrap().graph]);
            for &neighbor in &b.proximity {
                let other = self.build_at(neighbor).unwrap();
                let other_block = self.block(other.block);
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
                        && !b.proximity.contains(&other.tile)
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
        let block = self.block(b.block);
        let offset = -(block.size - 1) / 2;
        let mut sum = 0.0;
        for dx in 0..block.size {
            for dy in 0..block.size {
                let tile = self
                    .tiles
                    .getn(b.tile_x() + offset + dx, b.tile_y() + offset + dy);
                let deep = self
                    .floors
                    .get(&tile.floor)
                    .is_some_and(|floor| floor.is_deep());
                if !(!block.floating && !block.placeable_liquid && deep) {
                    sum += self.block(tile.floor).attributes.get(attribute);
                }
            }
        }
        sum
    }
    pub fn update_thermal_generator(
        &mut self,
        position: TilePosition,
        config: &ThermalGenerator,
        state: &mut ThermalGeneratorBuild,
        delta: f32,
    ) {
        state.generator.production_efficiency = state.sum
            + self
                .logistics
                .power_environment
                .attributes
                .get(config.attribute);
        if state.generator.production_efficiency > 0.1
            && crate::arc::math::Mathf::chance_delta(
                &mut self.rng,
                config.effect_chance as f64,
                delta,
            )
        {
            self.power_effect(position, &config.generate_effect, 3.0);
        }
        if let Some(output) = &config.output_liquid {
            let b = self.build_at(position).unwrap();
            let amount = (state.generator.production_efficiency * b.delta(delta) * output.amount)
                .min(
                    self.block(b.block).liquid_capacity
                        - b.liquids.as_ref().unwrap().get(output.liquid),
                );
            self.build_at_mut(position)
                .unwrap()
                .liquids
                .as_mut()
                .unwrap()
                .add(output.liquid, amount);
            LiquidWorld::dump_liquid(self, position, output.liquid);
        }
    }
    pub fn update_consume_generator(
        &mut self,
        position: TilePosition,
        config: &ConsumeGenerator,
        state: &mut ConsumeGeneratorBuild,
        delta: f32,
    ) -> bool {
        let b = self.build_at(position).unwrap();
        let block = self.block(b.block).clone();
        let valid = b.efficiency > 0.0;
        let local_delta = b.delta(delta);
        state.warmup += (if valid { 1.0 } else { 0.0 } - state.warmup)
            * (config.warmup_speed * delta).clamp(0.0, 1.0);
        state.generator.production_efficiency = b.efficiency * state.efficiency_multiplier;
        state.total_time += state.warmup * delta;
        if valid
            && crate::arc::math::Mathf::chance_delta(
                &mut self.rng,
                config.effect_chance as f64,
                delta,
            )
        {
            self.power_effect(
                position,
                &config.generate_effect,
                config.generate_effect_range,
            );
        }
        if valid && !config.item_duration_multipliers.is_empty() {
            if let Some(filter) = block.consumers.iter().find(|c| c.is_item_filter()) {
                if let Some(item) =
                    filter.consumed_item(self.build_at(position).unwrap(), &self.items)
                {
                    state.item_duration_multiplier = config
                        .item_duration_multipliers
                        .get(&item)
                        .copied()
                        .unwrap_or(1.0);
                }
            }
        }
        if block.has_items && valid && state.generator.generate_time <= 0.0 {
            let id = self.build_at(position).unwrap().id;
            let content = ConsumerContext {
                items: &self.items,
                liquids: &self.liquids,
            };
            self.buildings
                .get_mut(&id)
                .unwrap()
                .consume(&block, content);
            self.power_effect(
                position,
                &config.consume_effect,
                config.generate_effect_range,
            );
            state.generator.generate_time = 1.0;
        }
        let mut explode = false;
        if let Some(output) = &config.output_liquid {
            let amount = (state.generator.production_efficiency * local_delta * output.amount).min(
                block.liquid_capacity
                    - self
                        .build_at(position)
                        .unwrap()
                        .liquids
                        .as_ref()
                        .unwrap()
                        .get(output.liquid),
            );
            self.build_at_mut(position)
                .unwrap()
                .liquids
                .as_mut()
                .unwrap()
                .add(output.liquid, amount);
            LiquidWorld::dump_liquid(self, position, output.liquid);
            if config.explode_on_full
                && self
                    .build_at(position)
                    .unwrap()
                    .liquids
                    .as_ref()
                    .unwrap()
                    .get(output.liquid)
                    >= block.liquid_capacity - 0.01
            {
                explode = true;
                self.logistics
                    .power_events
                    .push(PowerEvent::GeneratorPressureExplode { position });
            }
        }
        state.generator.generate_time -=
            local_delta / (config.item_duration * state.item_duration_multiplier);
        explode
    }
    fn power_effect(&mut self, position: TilePosition, name: &str, range: f32) {
        let b = self.build_at(position).unwrap();
        let (x, y) = (b.x, b.y);
        let x = x + self.rng.range(range);
        let y = y + self.rng.range(range);
        if name != "none" {
            self.logistics.power_events.push(PowerEvent::Effect {
                position,
                name: name.into(),
                x,
                y,
            });
        }
    }
}

pub fn generator_state(state: &LogisticsState) -> Option<&GeneratorBuild> {
    match state {
        LogisticsState::SolarGenerator(state) => Some(state),
        LogisticsState::ThermalGenerator(state) => Some(&state.generator),
        LogisticsState::ConsumeGenerator(state) => Some(&state.generator),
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
            _ => None,
        }
    }
}
