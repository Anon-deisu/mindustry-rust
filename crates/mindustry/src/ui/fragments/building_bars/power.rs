// Source: core/src/mindustry/world/blocks/power/PowerGenerator.java (setBars)
// Source: core/src/mindustry/world/blocks/power/ConsumeGenerator.java (setBars)
// Source: core/src/mindustry/world/blocks/power/NuclearReactor.java (setBars)
// Source: core/src/mindustry/world/blocks/power/ImpactReactor.java (setBars)
// Source: core/src/mindustry/world/blocks/power/VariableReactor.java (setBars)
// Source: core/src/mindustry/world/blocks/power/HeaterGenerator.java (setBars)
// Source: core/src/mindustry/world/blocks/power/PowerNode.java (setBars)
// Source: core/src/mindustry/world/blocks/power/BeamNode.java (setBars)
//! Subclass bar registrations and read-only samples from the original building.
use crate::{
    ContentId,
    arc::{math::Mathf, util::strings},
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar},
    world::{
        Block, Building,
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState},
            power::power_generator::GeneratorBuild,
        },
    },
};

#[derive(Clone, Copy, Debug)]
pub(super) enum PowerBarKind {
    Generation,
    ImpactGeneration,
    OutputLiquid(ContentId),
    NuclearHeat,
    VariableInstability,
    VariableHeat,
    HeaterHeat,
    NodeBalance,
    NodeBatteries,
    NodeConnections,
    DiodeBack,
    DiodeFront,
}

impl PowerBarKind {
    /// The supplier-based Bar constructor clamps its initial fraction; the
    /// String/Color overload used for heat/status and diode bars does not.
    pub(super) fn clamp_initial(self) -> bool {
        !matches!(
            self,
            Self::NuclearHeat
                | Self::VariableInstability
                | Self::HeaterHeat
                | Self::DiodeBack
                | Self::DiodeFront
        )
    }
}

/// The caller applies these entries to its ordered base bar map, then invokes
/// providers. Fixed output-liquid providers have the same unlockedNow gate as
/// Block.addLiquidBar, including when they replace an existing input-liquid key.
pub(super) fn overrides(world: &World, building: &Building) -> Vec<(String, Option<PowerBarKind>)> {
    let Some(definition) = world.logistics.definition(&building.block) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    if matches!(&*definition, LogisticsBlock::PowerDiode(_)) {
        result.extend([
            ("back".into(), Some(PowerBarKind::DiodeBack)),
            ("front".into(), Some(PowerBarKind::DiodeFront)),
        ]);
        return result;
    }
    if definition.power_node().is_some() {
        result.extend([
            ("power".into(), Some(PowerBarKind::NodeBalance)),
            ("batteries".into(), Some(PowerBarKind::NodeBatteries)),
            ("connections".into(), Some(PowerBarKind::NodeConnections)),
        ]);
        return result;
    }
    if matches!(&*definition, LogisticsBlock::BeamNode(_)) {
        result.extend([
            ("power".into(), Some(PowerBarKind::NodeBalance)),
            ("batteries".into(), Some(PowerBarKind::NodeBatteries)),
        ]);
        return result;
    }

    let generator = matches!(
        &*definition,
        LogisticsBlock::SolarGenerator(_)
            | LogisticsBlock::ThermalGenerator(_)
            | LogisticsBlock::ConsumeGenerator(_)
            | LogisticsBlock::HeaterGenerator(_)
            | LogisticsBlock::NuclearReactor(_)
            | LogisticsBlock::ImpactReactor(_)
            | LogisticsBlock::VariableReactor(_)
    );
    let block = world.resolve_block(&building.block);
    if generator && block.has_power && block.outputs_power {
        result.push(("power".into(), Some(PowerBarKind::Generation)));
    }

    let output = match &*definition {
        LogisticsBlock::ConsumeGenerator(config) => config.output_liquid.as_ref(),
        LogisticsBlock::HeaterGenerator(config) => config.consumer.output_liquid.as_ref(),
        _ => None,
    };
    if let Some(output) = output {
        result.push((
            format!("liquid-{}", world.liquids[output.liquid as usize].name),
            Some(PowerBarKind::OutputLiquid(output.liquid)),
        ));
    }
    match &*definition {
        LogisticsBlock::NuclearReactor(_) => {
            result.push(("heat".into(), Some(PowerBarKind::NuclearHeat)));
        }
        LogisticsBlock::ImpactReactor(_) => {
            result.push(("power".into(), Some(PowerBarKind::ImpactGeneration)));
        }
        LogisticsBlock::VariableReactor(_) => {
            result.push((
                "instability".into(),
                Some(PowerBarKind::VariableInstability),
            ));
            result.push(("heat".into(), Some(PowerBarKind::VariableHeat)));
        }
        LogisticsBlock::HeaterGenerator(_) => {
            result.push(("heat".into(), Some(PowerBarKind::HeaterHeat)));
        }
        _ => {}
    }
    result
}

fn state<'a>(world: &'a World, units: &'a UnitWorld, building: &Building) -> &'a LogisticsState {
    if let Some(state) = world.logistics.states.get_ref(&building.reference) {
        state
    } else {
        world
            .building_ref_parts(units)
            .find_payload(&building.reference)
            .unwrap()
            .logistics
            .as_deref()
            .unwrap()
    }
}

fn generator(state: &LogisticsState) -> &GeneratorBuild {
    match state {
        LogisticsState::SolarGenerator(state) => state,
        LogisticsState::ThermalGenerator(state) => &state.generator,
        LogisticsState::ConsumeGenerator(state) => &state.generator,
        LogisticsState::HeaterGenerator(state) => &state.consumer.generator,
        LogisticsState::NuclearReactor(state) => &state.generator,
        LogisticsState::ImpactReactor(state) => &state.generator,
        LogisticsState::VariableReactor(state) => &state.base,
        _ => unreachable!("Generator bar belongs to a generator building"),
    }
}

/// Creates only a value sample. The caller retains its Bar control, including
/// the original interpolation and damage-flash state, across draw calls.
pub(super) fn sample(
    kind: PowerBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    block: &Block,
    bundle: &Bundle,
) -> Bar {
    match kind {
        PowerBarKind::DiodeBack => super::diode::sample(
            super::diode::Side::Back,
            world,
            units,
            building,
            block,
            bundle,
        ),
        PowerBarKind::DiodeFront => super::diode::sample(
            super::diode::Side::Front,
            world,
            units,
            building,
            block,
            bundle,
        ),
        PowerBarKind::NodeBalance => {
            let [(_, power), _] =
                LogisticsRuntime::node_power_bars(world, building, bundle).unwrap();
            power
        }
        PowerBarKind::NodeBatteries => {
            let [_, (_, batteries)] =
                LogisticsRuntime::node_power_bars(world, building, bundle).unwrap();
            batteries
        }
        PowerBarKind::NodeConnections => {
            LogisticsRuntime::node_connections_bar(world, building, bundle)
                .unwrap()
                .1
        }
        PowerBarKind::OutputLiquid(id) => {
            let liquid = &world.liquids[id as usize];
            Bar::new(
                &liquid.localized_name,
                liquid.bar_color(),
                building.liquids.as_ref().unwrap().get(id) / block.liquid_capacity,
            )
        }
        PowerBarKind::Generation => {
            let state = state(world, units, building);
            let definition = world.logistics.definition(&building.block).unwrap();
            let production = state.generated_power(&definition, building).unwrap();
            Bar::new(
                bundle.format(
                    "bar.poweroutput",
                    &[&strings::fixed(production * 60.0 * building.time_scale, 1)],
                ),
                Pal::POWER_BAR,
                generator(state).production_efficiency,
            )
        }
        PowerBarKind::ImpactGeneration => {
            let definition = world.logistics.definition(&building.block).unwrap();
            let LogisticsBlock::ImpactReactor(config) = &*definition else {
                unreachable!();
            };
            let LogisticsState::ImpactReactor(state) = state(world, units, building) else {
                unreachable!();
            };
            state.power_bar(config, building, block, bundle)
        }
        PowerBarKind::NuclearHeat => {
            let LogisticsState::NuclearReactor(state) = state(world, units, building) else {
                unreachable!();
            };
            state.heat_bar(bundle)
        }
        PowerBarKind::VariableInstability => {
            let LogisticsState::VariableReactor(state) = state(world, units, building) else {
                unreachable!();
            };
            Bar::new(
                bundle.get("bar.instability").unwrap(),
                Pal::SAP,
                state.instability,
            )
        }
        PowerBarKind::VariableHeat => {
            let definition = world.logistics.definition(&building.block).unwrap();
            let LogisticsBlock::VariableReactor(config) = &*definition else {
                unreachable!();
            };
            let LogisticsState::VariableReactor(state) = state(world, units, building) else {
                unreachable!();
            };
            Bar::new(
                bundle.format(
                    "bar.heatpercent",
                    &[
                        &(state.heat as i32).to_string(),
                        &((Mathf::clamp(state.heat / config.max_heat) * 100.0) as i32).to_string(),
                    ],
                ),
                Pal::LIGHT_ORANGE,
                state.heat / config.max_heat,
            )
        }
        PowerBarKind::HeaterHeat => {
            let definition = world.logistics.definition(&building.block).unwrap();
            let LogisticsBlock::HeaterGenerator(config) = &*definition else {
                unreachable!();
            };
            let LogisticsState::HeaterGenerator(state) = state(world, units, building) else {
                unreachable!();
            };
            Bar::new(
                bundle.get("bar.heat").unwrap(),
                Pal::LIGHT_ORANGE,
                state.heat_frac(config),
            )
        }
    }
}
