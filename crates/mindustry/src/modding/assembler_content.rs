// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
// Source: core/src/mindustry/type/PayloadStack.java
use super::patch_fields::{Field, array, integer, payload_content, string};
use crate::{
    ContentId,
    arc::util::strings::parse_int,
    content::{Blocks, ContentRegistry, UnitTypes},
    core::World,
    ctype::{ContentRef, ContentType},
    io::json_reader::Jval,
    type_::PayloadStack,
    world::{
        Block, BlockClass, Definition, TILE_SIZE,
        blocks::{
            payloads::{PayloadContent, PayloadDefinition, PayloadRuntime},
            units::{AssemblerUnitPlan, UnitAssembler, UnitAssemblerModule, UnitDefinition},
        },
        consumers::Consumer,
    },
};
use std::cell::RefMut;

pub(super) fn construct(
    world: &mut World, class: BlockClass, id: ContentId, name: &str, registry: &ContentRegistry,
) -> ContentRef {
    let mut block = Block::new(id, name);
    let (subclass, config) = match class {
        BlockClass::UnitAssembler => {
            let drone = registry.unit_builtin_reference(UnitTypes::ASSEMBLY_DRONE);
            ("UnitAssembler", UnitDefinition::Assembler(UnitAssembler::new(&mut block, drone)))
        }
        BlockClass::UnitAssemblerModule => (
            "UnitAssemblerModule",
            UnitDefinition::AssemblerModule(UnitAssemblerModule::new(&mut block)),
        ),
        _ => unreachable!("assembler constructor requires an assembler or module"),
    };
    block.subclass = Some(subclass.into());
    let reference = world.blocks.declare(block, class);
    world.payloads.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), PayloadDefinition::Units(config)),
    );
    reference
}

pub(super) fn assembler_mut<'a>(
    payloads: &'a PayloadRuntime, reference: &ContentRef,
) -> Option<RefMut<'a, UnitAssembler>> {
    let handle = payloads.definitions.get(&reference.object_id())?;
    RefMut::filter_map(handle.borrow_mut(), |definition| match definition {
        PayloadDefinition::Units(UnitDefinition::Assembler(config)) => Some(config),
        _ => None,
    }).ok()
}

pub(super) fn field<'a>(definition: &'a mut PayloadDefinition, name: &str) -> Option<Field<'a>> {
    let payload = match definition {
        PayloadDefinition::Units(UnitDefinition::Assembler(config)) => match name {
            "areaSize" => return Some(Field::I32(&mut config.area_size)),
            "droneType" => return Some(Field::Unit(&mut config.drone_type)),
            "dronesCreated" => return Some(Field::I32(&mut config.drones_created)),
            "droneConstructTime" => return Some(Field::F32(&mut config.drone_construct_time)),
            "capacities" => return Some(Field::I32Vec(&mut config.capacities)),
            "createSound" => return Some(Field::SoundName(&mut config.create_sound)),
            "createSoundVolume" => return Some(Field::F32(&mut config.create_sound_volume)),
            _ => &mut config.payload,
        },
        PayloadDefinition::Units(UnitDefinition::AssemblerModule(module)) => match name {
            "tier" => return Some(Field::I32(&mut module.tier)),
            _ => &mut module.payload,
        },
        _ => return None,
    };
    match name {
        "payloadSpeed" => Some(Field::F32(&mut payload.payload_speed)),
        "payloadRotateSpeed" => Some(Field::F32(&mut payload.payload_rotate_speed)),
        "regionSuffix" => Some(Field::Text(&mut payload.region_suffix)),
        _ => None,
    }
}

pub(super) fn read_plans(
    world: &World, reference: &ContentRef, value: &Jval, registry: &ContentRegistry,
) -> Result<bool, String> {
    let Some(mut config) = assembler_mut(&world.payloads, reference) else {
        return Ok(false);
    };
    let add = match value {
        Jval::Object(fields) => fields.iter().find(|(key, _)| key.eq_ignore_ascii_case("add"))
            .map(|(_, entries)| entries),
        _ => None,
    };
    // Each position is a tier. Preserve repeated outputs and assign only after
    // the entire Seq has been read, including forward content references.
    let plans = array(add.unwrap_or(value))?.iter()
        .map(|entry| read_plan(entry, registry))
        .collect::<Result<Vec<_>, _>>()?;
    if add.is_some() {
        config.plans.extend(plans);
    } else {
        config.plans = plans;
    }
    Ok(true)
}

fn read_plan(value: &Jval, registry: &ContentRegistry) -> Result<AssemblerUnitPlan, String> {
    let Jval::Object(fields) = value else {
        return Err("AssemblerUnitPlan requires an object".into());
    };
    let mut unit = None;
    let mut time = 0.0;
    let mut requirements = Vec::new();
    let mut items = crate::type_::ItemStackArrayRef::empty();
    let mut liquids = crate::world::consumers::empty_liquid_requirements();
    for (key, value) in fields {
        match key.as_str() {
            "unit" => Field::OptionalUnit(&mut unit).assign(value, registry)?,
            "time" => Field::F32(&mut time).assign(value, registry)?,
            "requirements" if !matches!(value, Jval::Null) => {
                requirements = array(value)?.iter()
                    .map(|stack| read_payload(stack, registry))
                    .collect::<Result<_, _>>()?;
            }
            "itemReq" if !matches!(value, Jval::Null) => {
                Field::ItemStackArray(&mut items).assign(value, registry)?;
                for stack in items.borrow().iter() {
                    let stack = stack.as_ref().ok_or("AssemblerUnitPlan.itemReq contains a null ItemStack")?;
                    if stack.borrow().item.is_none() {
                        return Err("'item' in ItemStack is missing!".into());
                    }
                }
            }
            "liquidReq" if !matches!(value, Jval::Null) => {
                Field::RequiredLiquids(&mut liquids).assign(value, registry)?;
            }
            _ => {}
        }
    }
    let unit = unit.ok_or("'unit' in AssemblerUnitPlan is missing!")?;
    let mut plan = AssemblerUnitPlan::new(unit, time, requirements);
    plan.item_req = items;
    plan.liquid_req = liquids;
    Ok(plan)
}

fn read_payload(value: &Jval, registry: &ContentRegistry) -> Result<PayloadStack, String> {
    // ContentParser's slash form uses exact loader names, units before blocks.
    // Its explicit defaults are Blocks.router and Strings.parseInt(amount, 1).
    if let Jval::String(text) = value {
        let (name, amount) = text.split_once('/').ok_or("PayloadStack requires name/amount")?;
        let amount = parse_int(amount.split('/').next().unwrap(), 1);
        let item = if let Some(id) = registry.id(ContentType::Unit, name) {
            PayloadContent::Unit(registry.unit_reference(id))
        } else if let Some(id) = registry.id(ContentType::Block, name) {
            PayloadContent::Block(registry.block_reference(id))
        } else {
            PayloadContent::Block(registry.block_builtin_reference(Blocks::ROUTER))
        };
        return Ok(PayloadStack::new(item, amount));
    }
    let Jval::Object(fields) = value else {
        return Err("PayloadStack requires an object or name/amount".into());
    };
    let mut stack = PayloadStack::default_for(registry.block_builtin_reference(Blocks::ROUTER));
    for (key, value) in fields {
        match key.as_str() {
            "item" => stack.item = payload_content(&string(value)?, registry)?,
            "amount" => stack.amount = integer(value)?,
            _ => {}
        }
    }
    Ok(stack)
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(handle) = world.payloads.definitions.get(&reference.object_id()) else {
        return false;
    };
    match &mut *handle.borrow_mut() {
        PayloadDefinition::Units(UnitDefinition::Assembler(config)) => {
            let block = world.blocks.resolve_mut(reference);
            if let Some(payload) = &config.cons_payload {
                // The built-in already ran init before mod declarations. Reuse
                // its original three callbacks after the final declared consumers.
                let item = config.cons_item.as_ref().unwrap();
                let liquids = block.consumers.iter().find(|consumer| {
                    matches!(&*consumer.borrow(), Consumer::LiquidsDynamic(_))
                }).unwrap().clone();
                block.consume_builder.retain(|c| c != payload && c != item && c != &liquids);
                block.consume_builder.extend([payload.clone(), item.clone(), liquids]);
                block.clip_size = block.clip_size.max(
                    block.size as f32 * TILE_SIZE + (config.area_size + 1) as f32 * TILE_SIZE * 2.0,
                );
            } else {
                config.prepare_init(block);
            }
            block.initialize_content(&world.items, &world.liquids, false);
            config.init_capacities(block, &world.items);
        }
        PayloadDefinition::Units(UnitDefinition::AssemblerModule(_)) => {
            world.blocks.resolve_mut(reference).initialize_content(&world.items, &world.liquids, false);
        }
        _ => return false,
    }
    true
}
