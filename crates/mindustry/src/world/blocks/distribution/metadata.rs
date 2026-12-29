// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/power/ThermalGenerator.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/Junction.java
use super::runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState};
use crate::{
    TeamId,
    arc::util::strings,
    core::World,
    ctype::ContentRef,
    game::Rules,
    logic::LAccess,
    ui::{Bundle, bar::Bar},
    world::{
        Block,
        meta::{Stat, StatUnit, StatValue, Stats},
    },
};

impl LogisticsRuntime {
    pub fn is_accessible(&self, block: &Block) -> Option<bool> {
        match self.definition(&block.reference()).as_deref() {
            Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_)) => Some(true),
            _ => None,
        }
    }
    pub fn ambient_volume(world: &World, building: &crate::world::Building) -> Option<f32> {
        let definition = world.logistics.definition(&building.block)?;
        if !matches!(
            &*definition,
            LogisticsBlock::Conveyor(_)
                | LogisticsBlock::StackConveyor(_)
                | LogisticsBlock::ArmoredConveyor(_)
        ) && definition.power_generator().is_none()
        {
            return None;
        }
        let state = world
            .logistics
            .states
            .get_ref(&building.object_ref())
            .unwrap();
        let (audible, volume) = match state {
            super::runtime::LogisticsState::StackConveyor(state) => {
                (state.should_ambient_sound(), building.efficiency)
            }
            super::runtime::LogisticsState::Conveyor(state) => {
                (state.should_ambient_sound(), building.efficiency)
            }
            LogisticsState::PowerGenerator(state) | LogisticsState::SolarGenerator(state) => {
                (building.should_consume(), state.ambient_volume())
            }
            super::runtime::LogisticsState::ThermalGenerator(state) => {
                (building.should_consume(), state.generator.ambient_volume())
            }
            super::runtime::LogisticsState::ConsumeGenerator(state) => {
                (building.should_consume(), state.generator.ambient_volume())
            }
            LogisticsState::HeaterGenerator(state) => (
                building.should_consume(),
                state.consumer.generator.ambient_volume(),
            ),
            LogisticsState::NuclearReactor(state) => {
                (building.should_consume(), state.generator.ambient_volume())
            }
            LogisticsState::ImpactReactor(state) => {
                (building.should_consume(), state.ambient_volume())
            }
            LogisticsState::VariableReactor(state) => {
                (building.should_consume(), state.base.ambient_volume())
            }
            _ => unreachable!("a registered ambient override has its matching building state"),
        };
        Some(if audible {
            world.resolve_block(&building.block).ambient_sound_volume * volume
        } else {
            0.0
        })
    }
    pub fn can_place_on(
        &self,
        world: &World,
        reference: &ContentRef,
        x: i32,
        y: i32,
        _rotation: i32,
        team: TeamId,
        rules: &Rules,
    ) -> Option<bool> {
        let definition = self.definition(reference)?;
        let block = world.resolve_block(reference);
        match &*definition {
            LogisticsBlock::Core(config) => {
                let Some(tile) = world.tile(x, y) else {
                    return Some(false);
                };
                if rules.editor || rules.core_build_and_config {
                    return Some(true);
                }
                let offset = -(block.size - 1) / 2;
                let mut all_zone = true;
                let mut existing_core = false;
                for dx in 0..block.size {
                    for dy in 0..block.size {
                        let Some(part) = world.tile(x + offset + dx, y + offset + dy) else {
                            return Some(false);
                        };
                        all_zone &= world
                            .floor(&part.floor)
                            .is_some_and(|floor| floor.allow_core_placement);
                        existing_core |= matches!(
                            self.definition(&part.block).as_deref(),
                            Some(LogisticsBlock::Core(_))
                        );
                    }
                }
                if all_zone && !existing_core {
                    return Some(true);
                }
                let Some(core) = world.team_core_positions(team).first().copied() else {
                    return Some(false);
                };
                if !rules.infinite_resources
                    && !world
                        .build_at(core)
                        .unwrap()
                        .items
                        .as_ref()
                        .unwrap()
                        .has_stacks(&block.requirements, rules.build_cost_multiplier)
                {
                    return Some(false);
                }
                Some(
                    matches!(
                        self.definition(&tile.block).as_deref(),
                        Some(LogisticsBlock::Core(_))
                    ) && block.size > world.resolve_block(&tile.block).size
                        && (!config.requires_core_zone || all_zone),
                )
            }
            LogisticsBlock::ThermalGenerator(config) => {
                let offset = -(block.size - 1) / 2;
                let mut sum = 0.0;
                for dx in 0..block.size {
                    for dy in 0..block.size {
                        let Some(tile) = world.tile(x + offset + dx, y + offset + dy) else {
                            return Some(false);
                        };
                        sum += world
                            .resolve_block(&tile.floor)
                            .attributes
                            .get(config.attribute);
                    }
                }
                Some(config.can_place_on(sum))
            }
            _ => None,
        }
    }
    pub fn can_break(
        &self,
        world: &World,
        reference: &ContentRef,
        x: i32,
        y: i32,
        rules: &Rules,
    ) -> Option<bool> {
        if !matches!(
            self.definition(reference).as_deref(),
            Some(LogisticsBlock::Core(_))
        ) {
            return None;
        }
        Some(
            rules.editor
                || (rules.core_build_and_config
                    && world.build(x, y).is_some_and(|building| {
                        matches!(
                            self.definition(&building.block).as_deref(),
                            Some(LogisticsBlock::Core(_))
                        ) && world.team_core_positions(building.team).len() > 1
                    })),
        )
    }
    pub fn can_replace(&self, block: &Block, other: &Block) -> Option<bool> {
        match self.definition(&block.reference()).as_deref() {
            Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_)) => Some(
                block.can_replace(other)
                    && !matches!(
                        self.definition(&other.reference()).as_deref(),
                        Some(LogisticsBlock::StackConveyor(_))
                    ),
            ),
            Some(LogisticsBlock::Core(_)) => Some(
                block.can_replace(other)
                    || (matches!(
                        self.definition(&other.reference()).as_deref(),
                        Some(LogisticsBlock::Core(_))
                    ) && block.size >= other.size
                        && block.reference() != other.reference()),
            ),
            _ => None,
        }
    }
    pub fn stats_time_period(&self, reference: &ContentRef) -> Option<f32> {
        match self.definition(reference).as_deref() {
            Some(LogisticsBlock::ConsumeGenerator(config)) => Some(config.item_duration),
            Some(LogisticsBlock::HeaterGenerator(config)) => Some(config.consumer.item_duration),
            Some(LogisticsBlock::NuclearReactor(config)) => Some(config.item_duration),
            Some(LogisticsBlock::ImpactReactor(config)) => Some(config.item_duration),
            _ => None,
        }
    }
    pub fn append_stats(&self, reference: &ContentRef, block: &Block, stats: &mut Stats) {
        let Some(definition) = self.definition(reference) else {
            return;
        };
        match &*definition {
            LogisticsBlock::ItemSource(config) => config.set_stats(stats),
            LogisticsBlock::Core(config) => stats.add(
                Stat::UNIT_TYPE,
                StatValue::CoreUnit {
                    unit: config.unit_type,
                },
            ),
            LogisticsBlock::MassDriver(config) => {
                stats.add_number(
                    Stat::SHOOT_RANGE,
                    config.range / crate::world::TILE_SIZE,
                    StatUnit::BLOCKS,
                );
                stats.add_number(Stat::RECEIVE_RATE, 60.0, StatUnit::ITEMS_SECOND);
            }

            LogisticsBlock::StackConveyor(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                (block.item_capacity as f32 * config.speed * 60.0 + 0.5).floor(),
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::LaunchPad(config) => stats.add_number(
                Stat::LAUNCH_TIME,
                config.launch_time / 60.0,
                StatUnit::SECONDS,
            ),
            LogisticsBlock::LandingPad(config) => stats.add_number(
                Stat::COOLDOWN_TIME,
                (config.cooldown_time + config.arrival_duration) / 60.0,
                StatUnit::SECONDS,
            ),
            LogisticsBlock::DuctBridge(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.speed,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::ItemBridge(config) => {
                if config.transport_time != 0.0 {
                    stats.add_number(
                        Stat::ITEMS_MOVED,
                        60.0 / config.transport_time,
                        StatUnit::ITEMS_SECOND,
                    );
                }
            }
            LogisticsBlock::BufferedItemBridge(config) => {
                if config.bridge.transport_time != 0.0 {
                    stats.add_number(
                        Stat::ITEMS_MOVED,
                        60.0 / config.bridge.transport_time,
                        StatUnit::ITEMS_SECOND,
                    );
                }
                stats.add_number(
                    Stat::ITEMS_MOVED,
                    config.displayed_speed,
                    StatUnit::ITEMS_SECOND,
                );
            }
            LogisticsBlock::LiquidBridge(config) => {
                if config.bridge.transport_time != 0.0 {
                    stats.add_number(
                        Stat::ITEMS_MOVED,
                        60.0 / config.bridge.transport_time,
                        StatUnit::ITEMS_SECOND,
                    );
                }
            }
            LogisticsBlock::Unloader(config) => {
                stats.add_number(Stat::SPEED, 60.0 / config.speed, StatUnit::ITEMS_SECOND)
            }
            LogisticsBlock::DirectionalUnloader(config) => {
                stats.add_number(Stat::SPEED, 60.0 / config.speed, StatUnit::ITEMS_SECOND)
            }
            LogisticsBlock::Duct(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.speed,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::DuctRouter(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.speed * block.item_capacity as f32,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::StackRouter(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.router.speed * block.item_capacity as f32,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::OverflowDuct(config) => stats.add_number(
                Stat::ITEMS_MOVED,
                60.0 / config.speed,
                StatUnit::ITEMS_SECOND,
            ),
            LogisticsBlock::DuctJunction(_) => stats.remove(&Stat::ITEM_CAPACITY),
            LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config) => stats
                .add_number(
                    Stat::ITEMS_MOVED,
                    config.displayed_speed,
                    StatUnit::ITEMS_SECOND,
                ),
            LogisticsBlock::Junction(config) => {
                stats.add_number(
                    Stat::ITEMS_MOVED,
                    config.displayed_speed,
                    StatUnit::ITEMS_SECOND,
                );
                stats.add(
                    Stat::ITEM_CAPACITY,
                    StatValue::Sequence(vec![
                        StatValue::Number {
                            value: config.capacity as f32,
                            unit: StatUnit::ITEMS,
                            merge: false,
                        },
                        StatValue::Text("@unit.perSide".into()),
                    ]),
                );
            }
            LogisticsBlock::LiquidJunction => stats.remove(&Stat::LIQUID_CAPACITY),
            LogisticsBlock::PowerNode(config)
            | LogisticsBlock::LongPowerNode(crate::world::blocks::power::LongPowerNode {
                node: config,
                ..
            })
            | LogisticsBlock::PowerSource(
                crate::world::blocks::sandbox::power_source::PowerSource { node: config, .. },
            ) => {
                stats.add_number(Stat::POWER_RANGE, config.laser_range, StatUnit::BLOCKS);
                stats.add_number(
                    Stat::POWER_CONNECTIONS,
                    config.max_nodes as f32,
                    StatUnit::NONE,
                );
            }
            LogisticsBlock::PowerVoid(_) => stats.remove(&Stat::POWER_USE),
            LogisticsBlock::BeamNode(config) => {
                stats.add_number(Stat::POWER_RANGE, config.range as f32, StatUnit::BLOCKS);
            }
            LogisticsBlock::NuclearReactor(config) => {
                stats.add_number(
                    Stat::BASE_POWER_GENERATION,
                    config.generator.power_production * 60.0,
                    StatUnit::POWER_SECOND,
                );
                if block.has_items {
                    stats.add_number(
                        Stat::PRODUCTION_TIME,
                        config.item_duration / 60.0,
                        StatUnit::SECONDS,
                    );
                }
            }
            LogisticsBlock::ImpactReactor(config) => {
                stats.add_number(
                    Stat::BASE_POWER_GENERATION,
                    config.generator.power_production * 60.0,
                    StatUnit::POWER_SECOND,
                );
                if block.has_items {
                    stats.add_number(
                        Stat::PRODUCTION_TIME,
                        config.item_duration / 60.0,
                        StatUnit::SECONDS,
                    );
                }
            }
            LogisticsBlock::VariableReactor(config) => {
                stats.add_number(
                    Stat::BASE_POWER_GENERATION,
                    config.generator.power_production * 60.0,
                    StatUnit::POWER_SECOND,
                );
                stats.add_number(Stat::INPUT, config.max_heat, StatUnit::HEAT_UNITS);
            }
            LogisticsBlock::PowerGenerator(config)
            | LogisticsBlock::SolarGenerator(crate::world::blocks::power::SolarGenerator {
                generator: config,
            }) => stats.add_number(
                Stat::BASE_POWER_GENERATION,
                config.power_production * 60.0,
                StatUnit::POWER_SECOND,
            ),
            LogisticsBlock::ThermalGenerator(config) => {
                stats.add_attribute(
                    Stat::TILES,
                    config.attribute,
                    block.floating,
                    (block.size * block.size) as f32 * config.display_efficiency_scale,
                    !config.display_efficiency,
                );
                stats.add_number(
                    Stat::BASE_POWER_GENERATION,
                    config.generator.power_production * 60.0 / config.display_efficiency_scale,
                    StatUnit::POWER_SECOND,
                );
                if let Some(output) = &config.output_liquid {
                    stats.add_liquid(
                        Stat::OUTPUT,
                        output.liquid,
                        output.amount * (block.size * block.size) as f32 * 60.0,
                        true,
                    );
                }
            }
            LogisticsBlock::ConsumeGenerator(config)
            | LogisticsBlock::HeaterGenerator(crate::world::blocks::power::HeaterGenerator {
                consumer: config,
                ..
            }) => {
                stats.add_number(
                    Stat::BASE_POWER_GENERATION,
                    config.generator.power_production * 60.0,
                    StatUnit::POWER_SECOND,
                );
                if block.has_items {
                    stats.add_number(
                        Stat::PRODUCTION_TIME,
                        config.item_duration / 60.0,
                        StatUnit::SECONDS,
                    );
                }
                if let Some(output) = &config.output_liquid {
                    stats.add_liquid(Stat::OUTPUT, output.liquid, output.amount * 60.0, true);
                }
                if let LogisticsBlock::HeaterGenerator(config) = &*definition {
                    stats.add_number(Stat::OUTPUT, config.heat_output, StatUnit::HEAT_UNITS);
                }
            }
            _ => {}
        }
    }
}

impl LogisticsRuntime {
    /// Localized source stats are evaluated when the content table opens.
    /// `show_heat_output` is the caller's live planet selection/game condition.
    pub fn append_localized_stats(
        &self,
        reference: &ContentRef,
        block: &Block,
        stats: &mut Stats,
        bundle: &Bundle,
        show_heat_output: bool,
    ) {
        match self.definition(reference).as_deref() {
            Some(LogisticsBlock::MassDriver(config)) => {
                stats.add(
                    Stat::RELOAD,
                    StatValue::Text(format!(
                        "{}{} ~ {} {}",
                        strings::auto_fixed(60.0 / config.reload, 2),
                        StatUnit::PER_SECOND.localized(|key| bundle.get(key).unwrap().into()),
                        strings::auto_fixed(block.item_capacity as f32 * (60.0 / config.reload), 2),
                        StatUnit::ITEMS_SECOND.localized(|key| bundle.get(key).unwrap().into()),
                    )),
                );
            }

            Some(LogisticsBlock::NuclearReactor(config)) => {
                let meltdown = match config.meltdown_time(block.item_capacity) {
                    Some(time) => format!(
                        "{} {} {}",
                        strings::auto_fixed(time, 2),
                        StatUnit::SECONDS.localized(|key| bundle.get(key).unwrap().into()),
                        bundle.format("bar.whenfull", &[]),
                    ),
                    None => bundle.format("bar.nevermelts", &[]),
                };
                stats.add(Stat::MELTDOWN_TIME, StatValue::Text(meltdown));
                if config.heat_output > 0.0 && show_heat_output {
                    let output = format!(
                        "[red]{}[] {} {}",
                        crate::ui::fonts::icon_code("waves").unwrap(),
                        strings::fixed(config.heat_output, 0),
                        bundle.get("unit.heatunitsperside").unwrap(),
                    );
                    stats.add(
                        Stat::OUTPUT,
                        StatValue::Text(bundle.format("bar.upto", &[&output])),
                    );
                }
            }
            Some(LogisticsBlock::ImpactReactor(config)) => {
                if let Some(power) = &block.cons_power {
                    let maximum = config.stat_warmup(0.001);
                    let equal = config.stat_warmup(
                        1.0 - crate::arc::math::Mathf::pow(
                            power.power().usage / config.generator.power_production,
                            1.0 / 5.0,
                        ),
                    );
                    let seconds =
                        StatUnit::SECONDS.localized(|key| bundle.get(key).unwrap().into());
                    stats.add(
                        Stat::WARMUP_TIME,
                        StatValue::Text(format!(
                            "{} {} ~ {} {} {}",
                            strings::auto_fixed(maximum, 2),
                            seconds,
                            strings::auto_fixed(equal, 2),
                            seconds,
                            StatUnit::POWER_EQUILIBRIUM
                                .localized(|key| bundle.get(key).unwrap().into()),
                        )),
                    );
                }
            }
            _ => {}
        }
    }

    pub fn reactor_stat_tooltip(
        &self,
        reference: &ContentRef,
        stat: &Stat,
        bundle: &Bundle,
    ) -> Option<String> {
        match self.definition(reference).as_deref() {
            Some(LogisticsBlock::ImpactReactor(config)) if stat == &Stat::WARMUP_TIME => {
                Some(config.warmup_tooltip(bundle))
            }
            _ => None,
        }
    }

    /// The returned key replaces/adds the source subclass bar after base bars.
    pub fn reactor_bar(
        &self,
        building: &crate::world::Building,
        block: &Block,
        bundle: &Bundle,
    ) -> Option<(&'static str, Bar)> {
        match (
            &*self.definition(&building.block)?,
            self.states.get_ref(&building.object_ref()).unwrap(),
        ) {
            (LogisticsBlock::NuclearReactor(_), LogisticsState::NuclearReactor(state)) => {
                Some(("heat", state.heat_bar(bundle)))
            }
            (LogisticsBlock::HeaterGenerator(config), LogisticsState::HeaterGenerator(state)) => {
                Some((
                    "heat",
                    Bar::new(
                        bundle.get("bar.heat").unwrap(),
                        crate::graphics::Pal::LIGHT_ORANGE,
                        state.heat_frac(config),
                    ),
                ))
            }
            (LogisticsBlock::ImpactReactor(config), LogisticsState::ImpactReactor(state)) => {
                Some(("power", state.power_bar(config, building, block, bundle)))
            }
            _ => None,
        }
    }
}

impl LogisticsRuntime {
    /// VariableReactor appends both original bars after PowerGenerator's bars.
    pub fn variable_reactor_bars(
        &self,
        building: &crate::world::Building,
        bundle: &Bundle,
    ) -> Option<[(&'static str, Bar); 2]> {
        let definition = self.definition(&building.block)?;
        let LogisticsBlock::VariableReactor(config) = &*definition else {
            return None;
        };
        let LogisticsState::VariableReactor(state) =
            self.states.get_ref(&building.object_ref()).unwrap()
        else {
            unreachable!();
        };
        let heat = state.heat as i32;
        let percent = (crate::arc::math::Mathf::clamp(state.heat / config.max_heat) * 100.0) as i32;
        Some([
            (
                "instability",
                Bar::new(
                    bundle.get("bar.instability").unwrap(),
                    crate::graphics::Pal::SAP,
                    state.instability,
                ),
            ),
            (
                "heat",
                Bar::new(
                    bundle.format(
                        "bar.heatpercent",
                        &[&heat.to_string(), &percent.to_string()],
                    ),
                    crate::graphics::Pal::LIGHT_ORANGE,
                    state.heat / config.max_heat,
                ),
            ),
        ])
    }
}

impl LogisticsState {
    pub fn sense(&self, sensor: LAccess) -> Option<f64> {
        match self {
            Self::Conveyor(state) if sensor == LAccess::Progress => Some(state.progress()),
            Self::Duct(state) if sensor == LAccess::Progress => Some(state.progress as f64),
            Self::MassDriver(state) if sensor == LAccess::Progress => Some(state.progress() as f64),
            Self::NuclearReactor(state) => state.sense(sensor),
            Self::ImpactReactor(state) => state.sense(sensor),
            Self::VariableReactor(state) => (sensor == LAccess::Heat).then_some(state.heat as f64),
            Self::HeaterGenerator(state) => (sensor == LAccess::Heat).then_some(state.heat as f64),
            _ => None,
        }
    }
}

impl LogisticsRuntime {
    /// BeamNodeBuild.status reads the original graph, independently of enabled
    /// or ordinary consumer state.
    pub fn beam_node_status(
        world: &World,
        building: &crate::world::Building,
    ) -> Option<crate::world::meta::BlockStatus> {
        if !matches!(
            world.logistics.definition(&building.block).as_deref(),
            Some(LogisticsBlock::BeamNode(_))
        ) {
            return None;
        }
        use crate::world::meta::BlockStatus;
        let graph = world.power_graph(building.power.as_ref().unwrap().graph);
        let balance = graph.power_balance();
        Some(if balance > 0.0 {
            BlockStatus::Active
        } else if balance < 0.0 && graph.last_power_stored() > 0.0 {
            BlockStatus::NoOutput
        } else {
            BlockStatus::NoInput
        })
    }

    /// PowerNode.makePowerBalance/makeBatteryBalance, also used by BeamNode.
    /// The scene owner samples these providers against the same live graph.
    pub fn node_power_bars(
        world: &World,
        building: &crate::world::Building,
        bundle: &Bundle,
    ) -> Option<[(&'static str, Bar); 2]> {
        let definition = world.logistics.definition(&building.block)?;
        if definition.power_node().is_none() && !matches!(&*definition, LogisticsBlock::BeamNode(_))
        {
            return None;
        }
        let graph = world.power_graph(building.power.as_ref().unwrap().graph);
        let balance = graph.power_balance();
        let balance_text = format!(
            "{}{}",
            if balance >= 0.0 { "+" } else { "" },
            crate::ui::format::format_amount((balance * 60.0) as i64, bundle),
        );
        let stored = crate::ui::format::format_amount(graph.last_power_stored() as i64, bundle);
        let capacity = crate::ui::format::format_amount(graph.last_capacity() as i64, bundle);
        Some([
            (
                "power",
                Bar::new(
                    bundle.format("bar.powerbalance", &[&balance_text]),
                    crate::graphics::Pal::POWER_BAR,
                    crate::arc::math::Mathf::clamp(
                        graph.last_power_produced() / graph.last_power_needed(),
                    ),
                ),
            ),
            (
                "batteries",
                Bar::new(
                    bundle.format("bar.powerstored", &[&stored, &capacity]),
                    crate::graphics::Pal::POWER_BAR,
                    crate::arc::math::Mathf::clamp(
                        graph.last_power_stored() / graph.last_capacity(),
                    ),
                ),
            ),
        ])
    }

    /// PowerNode.setBars: inherited by LongPowerNode and PowerSource, not BeamNode.
    pub fn node_connections_bar(
        world: &World,
        building: &crate::world::Building,
        bundle: &Bundle,
    ) -> Option<(&'static str, Bar)> {
        let definition = world.logistics.definition(&building.block)?;
        let config = definition.power_node()?;
        let links = building.power.as_ref().unwrap().links.len();
        Some((
            "connections",
            Bar::new(
                bundle.format(
                    "bar.powerlines",
                    &[&links.to_string(), &config.max_nodes.to_string()],
                ),
                crate::graphics::Pal::ITEMS,
                links as f32 / config.max_nodes as f32,
            ),
        ))
    }
}
