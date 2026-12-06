// Source: core/src/mindustry/game/Schematic.java
//! Runtime-backed schematic calculations operate on the retained Schematic body
//! and the current canonical block/item definitions.
use super::{
    console_host::{CanonicalRuntime, HostObject, error, object},
    console_item_seq_host::SharedItemSeq,
    script_host::{HostError, HostValue},
};
use crate::{
    ctype::{ContentRef, ContentValue},
    game::SchematicHandle,
    world::blocks::distribution::runtime::{LogisticsBlock, LogisticsRuntime},
};

pub(super) const SCHEMATIC_RUNTIME_METHODS: &[&str] = &[
    "powerProduction",
    "powerConsumption",
    "requirements",
    "hasCore",
    "findCore",
];

impl CanonicalRuntime<'_> {
    pub(super) fn schematic_call(
        &mut self,
        reference: &SchematicHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if !args.is_empty() {
            return Err(error(format!("Schematic.{name} expects no arguments")));
        }
        let schematic = reference.borrow();
        let world = &self.logic.world;
        Ok(match name {
            "powerProduction" => HostValue::Number(
                schematic.power_production(|block| {
                    displayed_power_production(&world.logistics, block)
                }) as f64,
            ),
            "powerConsumption" => {
                HostValue::Number(schematic.power_consumption(&world.blocks) as f64)
            }
            "requirements" => object(HostObject::ItemSeq(SharedItemSeq::new(
                schematic.requirements(&world.blocks, &world.items),
            ))),
            "hasCore" => HostValue::Bool(schematic.has_core(|block| {
                is_core(&world.logistics, block)
            })),
            "findCore" => object(HostObject::Content(ContentValue::Block(
                schematic.find_core(|block| is_core(&world.logistics, block)).map_err(error)?,
            ))),
            _ => return Err(error(format!("Schematic has no runtime method '{name}'"))),
        })
    }
}

// This is the Java PowerGenerator instanceof/virtual-method dispatch. A power
// source extends PowerNode, so it contributes zero just like other non-generators.
fn displayed_power_production(logistics: &LogisticsRuntime, reference: &ContentRef) -> f32 {
    let definition = logistics.definitions.get(&reference.object_id()).map(|value| value.borrow());
    match definition.as_deref() {
        Some(LogisticsBlock::SolarGenerator(block)) => block.generator.power_production,
        Some(LogisticsBlock::ThermalGenerator(block)) => block.displayed_power_production(),
        Some(LogisticsBlock::ConsumeGenerator(block)) => block.generator.power_production,
        Some(LogisticsBlock::HeaterGenerator(block)) => block.consumer.generator.power_production,
        Some(LogisticsBlock::NuclearReactor(block)) => block.generator.power_production,
        Some(LogisticsBlock::ImpactReactor(block)) => block.generator.power_production,
        Some(LogisticsBlock::VariableReactor(block)) => block.generator.power_production,
        _ => 0.0,
    }
}

fn is_core(logistics: &LogisticsRuntime, reference: &ContentRef) -> bool {
    logistics.definitions.get(&reference.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)))
}
