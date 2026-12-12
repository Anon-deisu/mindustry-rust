// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: arc-core/src/arc/util/serialization/Json.java
use super::patch_fields::{Field, array};
use crate::{
    ContentId,
    content::ContentRegistry,
    core::World,
    ctype::ContentRef,
    io::json_reader::Jval,
    type_::ItemStackArrayRef,
    world::{
        Block, BlockClass, Definition,
        blocks::{
            payloads::{PayloadDefinition, PayloadRuntime},
            units::{UnitDefinition, UnitFactory, UnitPlan},
        },
    },
};
use std::cell::RefMut;

pub(super) fn construct(world: &mut World, id: ContentId, name: &str) -> ContentRef {
    let mut block = Block::new(id, name);
    let factory = UnitFactory::new(&mut block);
    block.subclass = Some("UnitFactory".into());
    let reference = world.blocks.declare(block, BlockClass::UnitFactory);
    world.payloads.definitions.insert(
        reference.object_id(),
        Definition::new(reference.clone(), PayloadDefinition::Units(UnitDefinition::Factory(factory))),
    );
    reference
}

// Includes anonymous built-in UnitFactories targeted by a no-type mod override.
pub(super) fn factory_mut<'a>(
    payloads: &'a PayloadRuntime, reference: &ContentRef,
) -> Option<RefMut<'a, UnitFactory>> {
    let definition = payloads.definitions.get(&reference.object_id())?;
    RefMut::filter_map(definition.borrow_mut(), |config| match config {
        PayloadDefinition::Units(UnitDefinition::Factory(factory)) => Some(factory),
        _ => None,
    }).ok()
}

pub(super) fn field<'a>(factory: &'a mut UnitFactory, name: &str) -> Option<Field<'a>> {
    Some(match name {
        "capacities" => Field::I32Vec(&mut factory.capacities),
        "createSound" => Field::SoundName(&mut factory.create_sound),
        "createSoundVolume" => Field::F32(&mut factory.create_sound_volume),
        "payloadSpeed" => Field::F32(&mut factory.unit.payload.payload_speed),
        "payloadRotateSpeed" => Field::F32(&mut factory.unit.payload.payload_rotate_speed),
        "regionSuffix" => Field::Text(&mut factory.unit.payload.region_suffix),
        _ => return None,
    })
}

pub(super) fn read_plans(
    world: &World, reference: &ContentRef, value: &Jval, registry: &ContentRegistry,
) -> Result<bool, String> {
    let Some(mut factory) = factory_mut(&world.payloads, reference) else {
        return Ok(false);
    };
    let add = match value {
        Jval::Object(fields) => fields.iter().find(|(key, _)| key.eq_ignore_ascii_case("add"))
            .map(|(_, entries)| entries),
        _ => None,
    };
    // ContentParser reads the complete Seq before assigning it or calling addAll.
    let plans = array(add.unwrap_or(value))?.iter()
        .map(|entry| read_plan(entry, registry))
        .collect::<Result<Vec<_>, _>>()?;
    if add.is_some() {
        factory.plans.extend(plans);
    } else {
        factory.plans = plans;
    }
    Ok(true)
}

fn read_plan(value: &Jval, registry: &ContentRegistry) -> Result<UnitPlan, String> {
    let Jval::Object(fields) = value else {
        return Err("UnitPlan requires an object".into());
    };
    let mut unit = None;
    let mut requirements = ItemStackArrayRef::null();
    // UnitPlan's no-argument constructor leaves the time in ticks at zero.
    let mut time = 0.0;
    for (name, value) in fields {
        match name.as_str() {
            "unit" => Field::OptionalUnit(&mut unit).assign(value, registry)?,
            "requirements" => Field::ItemStackArray(&mut requirements).assign(value, registry)?,
            "time" => Field::F32(&mut time).assign(value, registry)?,
            _ => {}
        }
    }
    let unit = unit.ok_or("'unit' in UnitPlan is missing!")?;
    if requirements.is_null() {
        return Err("'requirements' in UnitPlan is missing!".into());
    }
    for entry in requirements.borrow().iter() {
        let stack = entry.as_ref().ok_or("UnitPlan.requirements contains a null ItemStack")?;
        if stack.borrow().item.is_none() {
            return Err("'item' in ItemStack is missing!".into());
        }
    }
    Ok(UnitPlan::new(unit, time, requirements))
}

pub(super) fn initialize(world: &mut World, reference: &ContentRef) -> bool {
    let Some(mut factory) = factory_mut(&world.payloads, reference) else {
        return false;
    };
    let block = world.blocks.resolve_mut(reference);
    factory.init_capacities(block, &world.items);
    // UnitType is an UnlockableContent configuration. The constructor's
    // ConsumeItemDynamic reads this factory's selected plan via ConsumptionInputs.
    block.initialize_content(&world.items, &world.liquids, true);
    true
}
