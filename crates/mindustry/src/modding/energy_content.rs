// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/power/{ThermalGenerator,ConsumeGenerator,HeaterGenerator}.java
use super::{
    crafter_content::read_drawer, declared_assets::DeclaredReadAssets,
    drill_content::read_multipliers, patch_fields::PatchObject,
};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    type_::{ItemStore, LiquidStore},
    world::{
        Block, BlockClass,
        blocks::{distribution::runtime::LogisticsBlock, power::HeaterGenerator},
        consumers::{ConsumeLiquidFilter, Consumer, ConsumerRef},
    },
};

pub(super) fn construct(class: BlockClass) -> (&'static str, LogisticsBlock) {
    match class {
        BlockClass::ThermalGenerator => ("ThermalGenerator", LogisticsBlock::ThermalGenerator(Default::default())),
        BlockClass::ConsumeGenerator => ("ConsumeGenerator", LogisticsBlock::ConsumeGenerator(Default::default())),
        _ => unreachable!(),
    }
}

// The inherited fields, effects, attribute and output stack use BlockPatch.
pub(super) fn read_field(
    world: &World,
    reference: &ContentRef,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    if !matches!(name, "drawer" | "itemDurationMultipliers" | "filterItem" | "filterLiquid" | "generationType") {
        return Ok(false);
    }
    let Some(definition) = world.logistics.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    let mut definition = definition.borrow_mut();
    let generator = match &mut *definition {
        LogisticsBlock::PowerGenerator(config) => config,
        LogisticsBlock::ThermalGenerator(config) => &mut config.generator,
        LogisticsBlock::VariableReactor(config) => &mut config.generator,
        LogisticsBlock::ImpactReactor(config) => &mut config.generator,
        LogisticsBlock::NuclearReactor(config) => &mut config.generator,
        LogisticsBlock::ConsumeGenerator(config)
        | LogisticsBlock::HeaterGenerator(HeaterGenerator { consumer: config, .. }) => match name {
            "itemDurationMultipliers" => {
                read_multipliers(&mut config.item_duration_multipliers, value, registry)?;
                return Ok(true);
            }
            "filterItem" | "filterLiquid" => {
                let slot = if name == "filterItem" { &mut config.filter_item } else { &mut config.filter_liquid };
                *slot = read_filter(name, value, registry, assets, warnings)?;
                return Ok(true);
            }
            _ => &mut config.generator,
        },
        _ => return Ok(false),
    };
    match name {
        "drawer" => {
            generator.drawer = read_drawer(
                value, registry, !world.resolve_block(reference).content.is_patch_content(), warnings,
            )?;
        }
        // Stat has no class parser, enum conversion or zero-argument constructor.
        "generationType" => return Err("Cannot deserialize PowerGenerator.generationType as Stat".into()),
        _ => return Ok(false),
    }
    Ok(true)
}

// Arc reads the two nullable filter fields as concrete objects. They are not
// consumers added by readBlockConsumers. ConsumeGenerator.init rebinds both.
fn read_filter(
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    warnings: &mut Vec<String>,
) -> Result<Option<ConsumerRef>, String> {
    let fields = match value {
        Jval::Null => return Ok(None),
        Jval::Object(fields) => fields,
        _ => return Err(format!("Expected a consumer object for '{name}'")),
    };
    let mut filter = match name {
        "filterItem" => Consumer::ItemFilter(Default::default()),
        "filterLiquid" => Consumer::LiquidFilter(ConsumeLiquidFilter::new(|_| false, 0.0)),
        _ => unreachable!(),
    };
    for (key, value) in fields {
        match key.as_str() {
            "optional" | "booster" | "update" => {}
            "amount" if name == "filterLiquid" => {}
            "filter" | "multiplier" => return Err(format!("Cannot construct function field '{name}.{key}'")),
            "class" if !matches!(value, Jval::Null) => return Err(format!("Cannot resolve class for '{name}'")),
            _ => continue,
        }
        assets.assign(filter.field(key)?, value, registry, warnings)?;
    }
    Ok(Some(ConsumerRef::new(filter)))
}

pub(super) fn initialize(
    block: &mut Block,
    definition: &mut LogisticsBlock,
    items: &ItemStore,
    liquids: &LiquidStore,
) {
    match definition {
        LogisticsBlock::ThermalGenerator(config) => {
            config.prepare_init(block);
            block.initialize_content(items, liquids, false);
            config.finish_init(block);
        }
        LogisticsBlock::ConsumeGenerator(config) => {
            // Built-ins already ran init. A no-type override may have replaced
            // their fuel. findConsumer must search the final consumeBuilder.
            block.consumers.clear();
            config.init(block);
            block.initialize_content(items, liquids, false);
        }
        LogisticsBlock::HeaterGenerator(config) => {
            // HeaterGenerator inherits ConsumeGenerator.init and the final fuel lookup.
            block.consumers.clear();
            config.init(block);
            block.initialize_content(items, liquids, false);
        }
        _ => unreachable!(),
    }
}
