// Source: core/src/mindustry/mod/ContentParser.java (Block parser / resolve)
pub(crate) use crate::world::BlockClass;
use crate::{ContentId, core::World, ctype::ContentRef};

pub(crate) fn resolve_class(
    type_name: Option<&str>,
    allow_patching: bool,
    warnings: &mut Vec<String>,
) -> Result<BlockClass, String> {
    let name = type_name.unwrap_or("Block");
    if name.is_empty() && allow_patching {
        return Ok(BlockClass::Block);
    }
    // These classes are absent from the pinned ClassMap. ContentParser can
    // resolve their raw Java names only when class resolution is permitted.
    if allow_patching {
        let legacy = match name {
            "mindustry.world.blocks.legacy.LegacyBlock" => Some(BlockClass::LegacyBlock),
            "mindustry.world.blocks.legacy.LegacyMechPad" => Some(BlockClass::LegacyMechPad),
            "mindustry.world.blocks.legacy.LegacyUnitFactory" => Some(BlockClass::LegacyUnitFactory),
            "mindustry.world.blocks.legacy.LegacyCommandCenter" => Some(BlockClass::LegacyCommandCenter),
            _ => None,
        };
        if let Some(class) = legacy {
            return Ok(class);
        }
    }
    let mut chars = name.chars();
    let mapped = match chars.next() {
        Some(first) if first.is_lowercase() => {
            first.to_uppercase().collect::<String>() + chars.as_str()
        }
        _ => name.to_owned(),
    };
    let class = super::block_class_map::CLASSES
        .iter()
        .find(|(simple, qualified)| *simple == mapped || (allow_patching && *qualified == name));
    let simple = match class {
        Some((simple, _)) => *simple,
        None if allow_patching => {
            warnings.push(format!(
                "No type '{name}' found, defaulting to type 'Block'"
            ));
            return Ok(BlockClass::Block);
        }
        None => return Err(format!("Type not found: {name}")),
    };
    match simple {
        "Block" => Ok(BlockClass::Block),
        "GenericCrafter" => Ok(BlockClass::GenericCrafter),
        "AttributeCrafter" => Ok(BlockClass::AttributeCrafter),
        "HeatCrafter" => Ok(BlockClass::HeatCrafter),
        "StorageBlock" => Ok(BlockClass::StorageBlock),
        "Unloader" => Ok(BlockClass::Unloader),
        "DirectionalUnloader" => Ok(BlockClass::DirectionalUnloader),
        "Drill" => Ok(BlockClass::Drill),
        "BurstDrill" => Ok(BlockClass::BurstDrill),
        "BeamDrill" => Ok(BlockClass::BeamDrill),
        "Router" => Ok(BlockClass::Router),
        "Junction" => Ok(BlockClass::Junction),
        "Duct" => Ok(BlockClass::Duct),
        "DuctRouter" => Ok(BlockClass::DuctRouter),
        "DuctJunction" => Ok(BlockClass::DuctJunction),
        "OverflowDuct" => Ok(BlockClass::OverflowDuct),
        "Sorter" => Ok(BlockClass::Sorter),
        "OverflowGate" => Ok(BlockClass::OverflowGate),
        "Conveyor" => Ok(BlockClass::Conveyor),
        "ArmoredConveyor" => Ok(BlockClass::ArmoredConveyor),
        "Pump" => Ok(BlockClass::Pump),
        "SolidPump" => Ok(BlockClass::SolidPump),
        "Fracker" => Ok(BlockClass::Fracker),
        "LiquidBlock" => Ok(BlockClass::LiquidBlock),
        "Conduit" => Ok(BlockClass::Conduit),
        "ArmoredConduit" => Ok(BlockClass::ArmoredConduit),
        "LiquidRouter" => Ok(BlockClass::LiquidRouter),
        "ItemSource" => Ok(BlockClass::ItemSource),
        "LiquidSource" => Ok(BlockClass::LiquidSource),
        "ItemVoid" => Ok(BlockClass::ItemVoid),
        "LiquidVoid" => Ok(BlockClass::LiquidVoid),
        "ItemBridge" => Ok(BlockClass::ItemBridge),
        "BufferedItemBridge" => Ok(BlockClass::BufferedItemBridge),
        "LiquidBridge" => Ok(BlockClass::LiquidBridge),
        "DuctBridge" => Ok(BlockClass::DuctBridge),
        "DirectionLiquidBridge" => Ok(BlockClass::DirectionLiquidBridge),
        "LiquidJunction" => Ok(BlockClass::LiquidJunction),
        "PowerNode" => Ok(BlockClass::PowerNode),
        "Battery" => Ok(BlockClass::Battery),
        "SolarGenerator" => Ok(BlockClass::SolarGenerator),
        "LongPowerNode" => Ok(BlockClass::LongPowerNode),
        "HeaterGenerator" => Ok(BlockClass::HeaterGenerator),
        "LaunchPad" => Ok(BlockClass::LaunchPad),
        "LandingPad" => Ok(BlockClass::LandingPad),
        "Accelerator" => Ok(BlockClass::Accelerator),
        _ => Err(format!(
            "Concrete class '{simple}' has no native Block content constructor"
        )),
    }
}

/// Move constructor output into the one canonical base/subclass owner pair.
pub(crate) fn install(world: &mut World, class: BlockClass, id: ContentId, name: &str) -> ContentRef {
    if matches!(class, BlockClass::Drill | BlockClass::BurstDrill | BlockClass::BeamDrill) {
        return super::drill_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::GenericCrafter | BlockClass::AttributeCrafter | BlockClass::HeatCrafter) {
        return super::crafter_content::construct(world, class, id, name);
    }
    if matches!(class, BlockClass::Pump | BlockClass::SolidPump | BlockClass::Fracker) {
        return super::pump_content::construct(world, class, id, name);
    }
    let (base, logistics) = super::block_content_init::construct(class, id, name, world);
    let reference = world.blocks.declare(base, class);
    if let Some(definition) = logistics {
        world.logistics.definitions.insert(
            reference.object_id(),
            crate::world::Definition::new(reference.clone(), definition),
        );
    }
    reference
}
