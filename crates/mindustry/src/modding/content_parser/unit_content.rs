// Source: core/src/mindustry/mod/ContentParser.java (unit parser)
// Named JSON mod declarations use the application's canonical UnitTypeStore.
use super::ContentParser;
use std::collections::HashSet;
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType},
    entities::UnitWorld,
    game::{SpawnGroup, SpawnGroupRef, Waves},
    io::json_reader::Jval,
    modding::{
        declared_assets::DeclaredReadAssets,
        patch_fields::{Field, string},
    },
    type_::{
        ItemStackArrayRef, UnitEntityKind, UnitType, UnitTypeClass,
        unit::{ErekirUnitType, MissileUnitType, NeoplasmUnitType, TankUnitType},
    },
    world::blocks::{
        payloads::PayloadDefinition,
        units::{UnitDefinition, UnitPlan},
    },
};

pub(super) fn declare(
    name: &str,
    fields: &mut Vec<(String, Jval)>,
    units: &mut UnitWorld,
    registry: &mut ContentRegistry,
) -> Result<ContentRef, String> {
    let template = fields.iter().find(|(key, _)| key == "template")
        .map(|(_, value)| string(value)).transpose()?.unwrap_or_default();
    // ClassMap accepts the simple name with the first character capitalized,
    // and ContentParser can also resolve the original qualified class name.
    let mut chars = template.chars();
    let class = match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect::<String>(),
        None => String::new(),
    };
    let class = match (class.as_str(), template.as_str()) {
        ("" | "UnitType", _) | (_, "mindustry.type.UnitType") => UnitTypeClass::Unit,
        ("ErekirUnitType", _) | (_, "mindustry.type.unit.ErekirUnitType") => UnitTypeClass::Erekir,
        ("TankUnitType", _) | (_, "mindustry.type.unit.TankUnitType") => UnitTypeClass::Tank,
        ("MissileUnitType", _) | (_, "mindustry.type.unit.MissileUnitType") => UnitTypeClass::Missile,
        ("NeoplasmUnitType", _) | (_, "mindustry.type.unit.NeoplasmUnitType") => UnitTypeClass::Neoplasm,
        _ => return Err(format!("Unit template '{template}' has no native ContentParser constructor")),
    };
    let constructor = if let Some((_, value)) = fields.iter().find(|(key, _)| key == "type") {
        if !matches!(value, Jval::String(_)) {
            return Err(format!("Unit '{name}' has an incorrect type. Types must be strings."));
        }
        let mut kind = UnitEntityKind::Unit;
        Field::UnitKind(&mut kind).assign(value, registry)?;
        Some(kind)
    } else {
        None
    };
    let id = registry.register(ContentType::Unit, name).map_err(|error| error.to_string())?;
    let mut unit = match class {
        UnitTypeClass::Unit => UnitType::new(id, name),
        UnitTypeClass::Erekir => ErekirUnitType::new(id, name),
        UnitTypeClass::Tank => TankUnitType::new(id, name),
        UnitTypeClass::Missile => MissileUnitType::new(id, name),
        UnitTypeClass::Neoplasm => NeoplasmUnitType::new(id, name, registry),
    };
    // A missing type preserves the template's constructor (notably missiles).
    if let Some(constructor) = constructor {
        unit.constructor = constructor;
    }
    let reference = units.unit_types.declare(unit);
    registry.bind_unit(reference.clone());
    // Teams.updateCount grows its canonical type-count arrays with this bound.
    units.content_unit_count = registry.count(ContentType::Unit);
    fields.retain(|(key, _)| key != "template");
    Ok(reference)
}

pub(super) fn read_mod_fields(
    world: &mut World,
    reference: &ContentRef,
    fields: &[(String, Jval)],
    units: &mut UnitWorld,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    waves: &mut Waves,
    changed_factories: &mut HashSet<ContentRef>,
) -> Result<Vec<String>, String> {
    let mut fields = fields.to_vec();
    let unit = units.resolve_unit_type_mut(reference);
    unit.before_parse();
    if let Some(value) = take(&mut fields, "requirements") {
        add_requirements(world, reference, &value, registry, changed_factories)?;
    }
    read_controllers(unit, &fields, registry)?;
    if let Some(value) = take(&mut fields, "waves") {
        add_waves(waves, reference, value, registry, units)?;
    }
    read_remaining(units.resolve_unit_type_mut(reference), fields, registry, assets)
}

pub(super) fn read_fields(
    unit: &mut UnitType,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    unit.before_parse();
    read_controllers(unit, fields, registry)?;
    read_remaining(unit, fields.to_vec(), registry, assets)
}

fn read_controllers(
    unit: &mut UnitType,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
) -> Result<(), String> {
    // ContentParser's legacy controller key assigns the AI supplier, not the
    // default per-unit controller. aiController remains a reflected field and
    // can override the legacy value in the ensuing ordinary field pass.
    if let Some((_, value)) = fields.iter().find(|(key, _)| key == "controller")
        .or_else(|| fields.iter().find(|(key, _)| key == "aiController"))
    {
        Field::AiController(&mut unit.ai_controller).assign(value, registry)?;
    }
    if let Some((_, value)) = fields.iter().find(|(key, _)| key == "defaultController") {
        Field::Controller(&mut unit.controller).assign(value, registry)?;
    }
    Ok(())
}

fn read_remaining(
    unit: &mut UnitType,
    mut fields: Vec<(String, Jval)>,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    // The type key only selects a constructor on NEW declarations. An override
    // of existing vanilla/mod content must not change its generated entity kind.
    let mut warnings = Vec::new();
    if fields.iter().any(|(key, _)| key == "template") {
        // New declarations already consumed template. On existing objects it is
        // not a reflected UnitType field and must not replace the original body.
        warnings.push("Unknown field 'template' for UnitType".into());
    }
    fields.retain(|(key, _)| !matches!(key.as_str(), "type" | "template" | "controller" | "defaultController"));
    ContentParser::read_fields(unit, &fields, registry, assets, &mut warnings)?;
    Ok(warnings)
}

fn add_waves(
    waves: &mut Waves,
    unit: &ContentRef,
    value: Jval,
    registry: &ContentRegistry,
    units: &UnitWorld,
) -> Result<(), String> {
    let Jval::Array(values) = value else {
        return Err("Unit waves must be an array".into());
    };
    let mut groups = Vec::new();
    for value in values {
        let Jval::Object(mut fields) = value else {
            return Err("SpawnGroup must be an object".into());
        };
        // SpawnGroup.read delegates items to its caller's Json. Here that is
        // ContentParser (mod-prefixed names and item/amount), not save JsonIO.
        let items = take(&mut fields, "items");
        let mut group = SpawnGroup::from_json_runtime(
            &Jval::Object(fields).into_serde(), registry, units,
        )?;
        if let Some(items) = items {
            Field::ItemStackObject(&mut group.items).assign(&items, registry)?;
            if group.items.as_ref().is_some_and(|stack| stack.borrow().item.is_none()) {
                return Err("ItemStack.item cannot be null".into());
            }
        }
        groups.push(group);
    }
    // Read the whole array before changing the shared default wave sequence.
    for group in &groups {
        group.set_unit_type(Some(unit.clone()));
    }
    let defaults = waves.get(registry)?;
    for group in groups {
        defaults.push(SpawnGroupRef::new(group));
    }
    Ok(())
}

fn take(fields: &mut Vec<(String, Jval)>, name: &str) -> Option<Jval> {
    fields.iter().position(|(key, _)| key == name).map(|index| fields.remove(index).1)
}

fn add_requirements(
    world: &World,
    unit: &ContentRef,
    value: &Jval,
    registry: &ContentRegistry,
    changed_factories: &mut HashSet<ContentRef>,
) -> Result<(), String> {
    let Jval::Object(fields) = value else {
        return Err("Unit requirements must be an object".into());
    };
    let mut block = None;
    let mut previous = None;
    let mut time = 60.0 * 10.0; // UnitReq.time is in ticks, including explicit values.
    let mut requirements = ItemStackArrayRef::new(Vec::new());
    for (name, value) in fields {
        match name.as_str() {
            "block" => Field::OptionalBlock(&mut block).assign(value, registry)?,
            "previous" => Field::OptionalUnit(&mut previous).assign(value, registry)?,
            "time" => Field::F32(&mut time).assign(value, registry)?,
            "requirements" => Field::ItemStackArray(&mut requirements).assign(value, registry)?,
            _ => {}
        }
    }
    if requirements.is_null() {
        return Err("UnitReq.requirements cannot be null".into());
    }
    for entry in requirements.borrow().iter() {
        let stack = entry.as_ref().ok_or("UnitReq.requirements contains a null ItemStack")?;
        if stack.borrow().item.is_none() {
            return Err("ItemStack.item cannot be null".into());
        }
    }
    let Some(block) = block else {
        return Err("UnitReq.block cannot be null".into());
    };
    let Some(definition) = world.payloads.definitions.get(&block.object_id()) else {
        return Err("Missing a valid 'block' in 'requirements'".into());
    };
    let mut definition = definition.borrow_mut();
    match &mut *definition {
        PayloadDefinition::Units(UnitDefinition::Factory(factory)) => {
            factory.plans.push(UnitPlan::new(unit.clone(), time, requirements));
            changed_factories.insert(block);
        }
        PayloadDefinition::Units(UnitDefinition::Reconstructor(reconstructor)) => {
            if let Some(previous) = previous {
                reconstructor.add_upgrade(previous, unit.clone());
            }
        }
        _ => return Err("Missing a valid 'block' in 'requirements'".into()),
    }
    Ok(())
}
