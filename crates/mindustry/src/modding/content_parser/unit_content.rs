// Source: core/src/mindustry/mod/ContentParser.java (unit parser)
// Named JSON mod declarations use the application's canonical UnitTypeStore.
use super::ContentParser;
use crate::{
    content::ContentRegistry,
    ctype::{ContentRef, ContentType},
    entities::UnitWorld,
    io::json_reader::Jval,
    modding::{
        declared_assets::DeclaredReadAssets,
        patch_fields::{Field, string},
    },
    type_::{
        UnitEntityKind, UnitType, UnitTypeClass,
        unit::{ErekirUnitType, MissileUnitType, NeoplasmUnitType, TankUnitType},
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

pub(super) fn read_fields(
    unit: &mut UnitType,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    unit.before_parse();
    let mut fields = fields.to_vec();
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
