// Source: core/src/mindustry/mod/ContentParser.java (Block parser / resolve)
pub(crate) use super::block_content_init::BlockClass;
use crate::{ContentId, core::World};

pub(crate) fn resolve_class(
    type_name: Option<&str>,
    allow_patching: bool,
    warnings: &mut Vec<String>,
) -> Result<BlockClass, String> {
    let name = type_name.unwrap_or("Block");
    if name.is_empty() && allow_patching {
        return Ok(BlockClass::Block);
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
        "Router" => Ok(BlockClass::Router),
        "Junction" => Ok(BlockClass::Junction),
        "Sorter" => Ok(BlockClass::Sorter),
        "OverflowGate" => Ok(BlockClass::OverflowGate),
        "Conveyor" => Ok(BlockClass::Conveyor),
        "ArmoredConveyor" => Ok(BlockClass::ArmoredConveyor),
        "LiquidBlock" => Ok(BlockClass::LiquidBlock),
        "Conduit" => Ok(BlockClass::Conduit),
        "ArmoredConduit" => Ok(BlockClass::ArmoredConduit),
        "LiquidRouter" => Ok(BlockClass::LiquidRouter),
        "LiquidJunction" => Ok(BlockClass::LiquidJunction),
        _ => Err(format!(
            "Concrete class '{simple}' has no native Block content constructor"
        )),
    }
}

/// Move constructor output into the one canonical base/subclass owner pair.
pub(crate) fn install(world: &mut World, class: BlockClass, id: ContentId, name: &str) {
    let (base, logistics) = super::block_content_init::construct(class, id, name);
    world.blocks.push(base);
    if let Some(definition) = logistics {
        world.logistics.definitions.insert(id, definition);
    }
}
