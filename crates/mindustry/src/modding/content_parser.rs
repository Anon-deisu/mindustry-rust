// Source: core/src/mindustry/mod/ContentParser.java
//! The data-asset parser declares real content before deferred field reads, so
//! forward references resolve against the same canonical registry as gameplay.
use super::{
    data::ContentAsset,
    data_patcher::PatchTarget,
    patch_fields::{Field, PatchObject, string},
};
use crate::{
    arc::graphics::Color,
    content::ContentRegistry,
    core::World,
    ctype::{ContentKey, ContentType, ModOrigin, UnlockableContent},
    entities::UnitWorld,
    io::json_reader::{Jval, parse_hjson_document},
    type_::{
        CellLiquid, Item, Liquid, StatusEffect, TeamEntry, UnitType, Weather,
        unit::{ErekirUnitType, MissileUnitType, NeoplasmUnitType, TankUnitType},
        weather::{MagneticStorm, ParticleWeather, RainWeather, SolarFlare},
    },
};
use std::path::Path;
use std::sync::Arc;

pub struct PendingContent {
    pub key: ContentKey,
    pub target: PatchTarget,
    pub asset_index: usize,
    pub fields: Vec<(String, Jval)>,
    pub warnings: Vec<String>,
}

pub struct ContentParser;
impl ContentParser {
    pub fn declare(
        asset: &mut ContentAsset,
        asset_index: usize,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
    ) -> Result<PendingContent, String> {
        let name = format!("dp-{}", asset.base.name);
        Self::declare_named(
            asset,
            asset_index,
            &name,
            ModOrigin::DataPatch,
            world,
            units,
            registry,
        )
    }

    fn declare_named(
        asset: &mut ContentAsset,
        asset_index: usize,
        name: &str,
        origin: ModOrigin,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
    ) -> Result<PendingContent, String> {
        let Jval::Object(mut fields) =
            parse_hjson_document(&asset.data).map_err(|error| error.to_string())?
        else {
            return Err("Content must be a JSON object".into());
        };
        for (name, value) in &fields {
            if name == "name" || name == "description" {
                string(value)?;
            }
        }
        let class = fields
            .iter()
            .find(|(key, _)| key == "type")
            .map(|(_, value)| string(value))
            .transpose()?;
        let mut warnings = Vec::new();
        match asset.content_type {
            ContentType::Block => {
                let allow_patching = matches!(&origin, ModOrigin::Mod { .. });
                let class = super::block_content::resolve_class(
                    class.as_deref(),
                    allow_patching,
                    &mut warnings,
                )?;
                let id = registry
                    .register(ContentType::Block, name)
                    .map_err(|error| error.to_string())?;
                let reference = super::block_content::install(world, class, id, name);
                registry.bind_block(reference.clone());
                asset.content = Some(PatchTarget::Block(reference.clone()));
                metadata(
                    &mut world.resolve_block_mut(&reference).content,
                    asset,
                    origin,
                    &mut fields,
                )?;
                fields.retain(|(name, _)| name != "type");
            }
            ContentType::Item => {
                let id = registry
                    .register(ContentType::Item, name)
                    .map_err(|error| error.to_string())?;
                let mut value = Item::new(id, name, Color::BLACK);
                metadata(&mut value.unlockable, asset, origin, &mut fields)?;
                // `type: Item` is accepted by Java's reflective parser as an
                // unknown constructor marker (and ignored).  Strip it before
                // the typed Rust field pass, which has no reflective unknown
                // field fallback.
                fields.retain(|(key, _)| key != "type");
                world.items.push(value);
                asset.content = Some(PatchTarget::Other(ContentKey {
                    content_type: ContentType::Item,
                    id,
                }));
            }
            ContentType::Liquid => {
                let cell = match class.as_deref() {
                    None | Some("Liquid") | Some("liquid") => false,
                    Some("CellLiquid") | Some("cellLiquid") => true,
                    Some(value) => {
                        return Err(format!(
                            "Concrete liquid class '{value}' has no typed parser"
                        ));
                    }
                };
                let id = registry
                    .register(ContentType::Liquid, name)
                    .map_err(|error| error.to_string())?;
                let mut value = Liquid::new(id, name, Color::BLACK);
                if cell {
                    value.cell = Some(CellLiquid::default());
                }
                metadata(&mut value.unlockable, asset, origin, &mut fields)?;
                if let Some(index) = fields.iter().position(|(key, _)| key == "type") {
                    fields.remove(index);
                }
                world.liquids.push(value);
                asset.content = Some(PatchTarget::Other(ContentKey {
                    content_type: ContentType::Liquid,
                    id,
                }));
            }
            ContentType::Status => {
                let units = units.ok_or("New StatusEffect requires the canonical UnitWorld")?;
                let id = registry
                    .register(ContentType::Status, name)
                    .map_err(|error| error.to_string())?;
                let mut value = StatusEffect::new(id, name);
                metadata(&mut value.unlockable, asset, origin, &mut fields)?;
                // StatusEffect declarations may carry the same optional
                // `type: StatusEffect` marker as Java content files.
                fields.retain(|(key, _)| key != "type");
                units.status_effects.push(value);
                asset.content = Some(PatchTarget::Other(ContentKey {
                    content_type: ContentType::Status,
                    id,
                }));
            }
            ContentType::Unit => {
                let units = units.ok_or("New UnitType requires the canonical UnitWorld")?;
                let id = registry
                    .register(ContentType::Unit, name)
                    .map_err(|error| error.to_string())?;
                let template = fields
                    .iter()
                    .find(|(key, _)| key == "template")
                    .map(|(_, value)| string(value))
                    .transpose()?;
                let constructor = class.as_deref().or(template.as_deref()).unwrap_or("flying");
                let mut value = match constructor {
                    "flying" | "UnitType" | "unit" => UnitType::new(id, name),
                    "mech" => {
                        let mut unit = UnitType::new(id, name);
                        unit.constructor = crate::type_::UnitEntityKind::Mech;
                        unit
                    }
                    "legs" => {
                        let mut unit = UnitType::new(id, name);
                        unit.constructor = crate::type_::UnitEntityKind::Legs;
                        unit
                    }
                    "naval" => {
                        let mut unit = UnitType::new(id, name);
                        unit.constructor = crate::type_::UnitEntityKind::WaterMove;
                        unit.naval = true;
                        unit
                    }
                    "payload" => {
                        let mut unit = UnitType::new(id, name);
                        unit.constructor = crate::type_::UnitEntityKind::Payload;
                        unit
                    }
                    "missile" => MissileUnitType::new(id, name),
                    "tank" => TankUnitType::new(id, name),
                    "hover" => {
                        let mut unit = UnitType::new(id, name);
                        unit.constructor = crate::type_::UnitEntityKind::ElevationMove;
                        unit.hovering = true;
                        unit
                    }
                    "tether" => {
                        let mut unit = UnitType::new(id, name);
                        unit.constructor = crate::type_::UnitEntityKind::BuildingTetherPayload;
                        unit
                    }
                    "crawl" => {
                        let mut unit = UnitType::new(id, name);
                        unit.constructor = crate::type_::UnitEntityKind::Crawl;
                        unit
                    }
                    "erekir" | "ErekirUnitType" => ErekirUnitType::new(id, name),
                    "neoplasm" | "NeoplasmUnitType" => NeoplasmUnitType::new(id, name),
                    value => return Err(format!("Invalid unit type: '{value}'")),
                };
                value.before_parse();
                metadata(&mut value.unlockable, asset, origin, &mut fields)?;
                fields.retain(|(key, _)| key != "type" && key != "template");
                units.unit_types.insert(id, Arc::new(value));
                asset.content = Some(PatchTarget::Other(ContentKey {
                    content_type: ContentType::Unit,
                    id,
                }));
            }
            ContentType::Weather => {
                let id = registry
                    .register(ContentType::Weather, name)
                    .map_err(|error| error.to_string())?;
                let mut value = match class.as_deref() {
                    None | Some("ParticleWeather") | Some("particle") | Some("particleWeather") => {
                        ParticleWeather::new(id, name)
                    }
                    Some("RainWeather") | Some("rain") | Some("rainWeather") => {
                        RainWeather::new(id, name)
                    }
                    Some("SolarFlare") | Some("solarFlare") => SolarFlare::new(id, name),
                    Some("MagneticStorm") | Some("magneticStorm") => {
                        MagneticStorm::new(id, name)
                    }
                    Some("Weather") | Some("weather") => Weather::new(id, name),
                    Some(value) => return Err(format!("Invalid weather type: '{value}'")),
                };
                metadata(&mut value.unlockable, asset, origin, &mut fields)?;
                fields.retain(|(key, _)| key != "type");
                registry.bind_weather(value);
                asset.content = Some(PatchTarget::Other(ContentKey {
                    content_type: ContentType::Weather,
                    id,
                }));
            }
            ContentType::Team => {
                let team_value = fields
                    .iter()
                    .find(|(key, _)| key == "team")
                    .map(|(_, value)| value)
                    .ok_or("Team field missing")?;
                let team = parse_team(team_value)?;
                let id = registry
                    .register(ContentType::Team, name)
                    .map_err(|error| error.to_string())?;
                let mut value = TeamEntry::new(id, name, team.id);
                metadata(&mut value.unlockable, asset, origin, &mut fields)?;
                fields.retain(|(key, _)| key != "team" && key != "type");
                registry.bind_team_entry(value);
                asset.content = Some(PatchTarget::Other(ContentKey {
                    content_type: ContentType::Team,
                    id,
                }));
            }
            kind => {
                return Err(format!(
                    "Concrete {} content construction has not been ported",
                    kind.name()
                ));
            }
        }
        let target = asset.content.as_ref().unwrap().clone();
        let key = target.key();
        asset.errored = false;
        Ok(PendingContent {
            key,
            target,
            asset_index,
            fields,
            warnings,
        })
    }

    /// Binds mod declarations before their deferred fields, including vanilla
    /// replacement through the original locate(name, mod-name) order.
    pub fn declare_mod(
        loaded: &super::mods::LoadedMod,
        file: &Path,
        content_type: ContentType,
        json: String,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
    ) -> Result<PendingContent, String> {
        let name = file.file_stem().unwrap().to_string_lossy();
        let full_name = format!("{}-{name}", loaded.name);
        let mut asset = ContentAsset::new(&file.to_string_lossy(), content_type, json);
        let Jval::Object(declaration_fields) =
            parse_hjson_document(&asset.data).map_err(|error| error.to_string())?
        else {
            return Err("Content must be a JSON object".into());
        };
        let explicit_block_type = content_type == ContentType::Block
            && declaration_fields.iter().any(|(name, _)| name == "type");
        let existing = registry
            .id(content_type, &name)
            .or_else(|| registry.id(content_type, &full_name));
        if let Some(id) = existing.filter(|_| !explicit_block_type) {
            let Jval::Object(mut fields) =
                parse_hjson_document(&asset.data).map_err(|error| error.to_string())?
            else {
                return Err("Content must be a JSON object".into());
            };
            let key = ContentKey { content_type, id };
            let target = if content_type == ContentType::Block {
                PatchTarget::Block(registry.block_reference(id))
            } else {
                PatchTarget::Other(key)
            };
            match content_type {
                ContentType::Weather => {
                    registry
                        .with_weather_mut(id, |weather| {
                            weather.minfo.source_file = Some(file.to_owned());
                            read_metadata(&mut weather.unlockable, &mut fields)
                        })
                        .ok_or("Missing weather owner")??;
                }
                ContentType::Team => {
                    registry
                        .with_team_entry_mut(id, |entry| {
                            entry.minfo.source_file = Some(file.to_owned());
                            read_metadata(&mut entry.unlockable, &mut fields)
                        })
                        .ok_or("Missing team entry owner")??;
                }
                _ => {
                    let value = unlockable_mut_with_registry(world, units, &target, registry)?;
                    // Replacements preserve the definition's original mod ownership.
                    value.minfo.source_file = Some(file.to_owned());
                    read_metadata(value, &mut fields)?;
                }
            }
            if content_type == ContentType::Team {
                if let Some(index) = fields.iter().position(|(key, _)| key == "team") {
                    fields.remove(index);
                }
            }
            // Java's existing-content parsers either strip `type` explicitly
            // (UnitType) or let reflective readFields ignore it.  The typed
            // Rust pass reports unknown fields, so discard constructor markers
            // before deferred reads.  `template` is likewise constructor-only
            // for a newly declared UnitType and is ignored on overrides.
            if matches!(
                content_type,
                ContentType::Item
                    | ContentType::Liquid
                    | ContentType::Status
                    | ContentType::Weather
                    | ContentType::Unit
                    | ContentType::Team
            ) {
                fields.retain(|(key, _)| {
                    key != "type" && (content_type != ContentType::Unit || key != "template")
                });
            }
            return Ok(PendingContent {
                key,
                target,
                asset_index: 0,
                fields,
                warnings: Vec::new(),
            });
        }
        let mut pending = Self::declare_named(
            &mut asset,
            0,
            &full_name,
            ModOrigin::Mod {
                name: loaded.name.clone(),
                display_name: loaded.meta.display_name.clone().unwrap(),
            },
            world,
            units,
            registry,
        )?;
        if explicit_block_type && existing.is_some() {
            pending.warnings.insert(0, format!("{full_name} re-declares a type and is interpreted as a new block; omit type to override an existing block"));
        }
        Ok(pending)
    }

    pub fn declare_mod_with_bundle(
        loaded: &super::mods::LoadedMod,
        file: &Path,
        content_type: ContentType,
        json: String,
        world: &mut World,
        mut units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
        bundle: Option<&mut crate::ui::Bundle>,
    ) -> Result<PendingContent, String> {
        let Some(bundle) = bundle else {
            return Self::declare_mod(loaded, file, content_type, json, world, units, registry);
        };
        let name = file.file_stem().unwrap().to_string_lossy();
        let full_name = format!("{}-{name}", loaded.name);
        let existing = registry
            .id(content_type, &name)
            .or_else(|| registry.id(content_type, &full_name));
        let entry_name = match existing {
            Some(id) => registry.name(content_type, id).unwrap(),
            None => &full_name,
        };
        let prefix = format!("{content_type}.{entry_name}.");
        let Jval::Object(mut fields) =
            parse_hjson_document(&json).map_err(|error| error.to_string())?
        else {
            return Err("Content must be a JSON object".into());
        };
        let block = content_type == ContentType::Block;
        let existing_block_reference = if block {
            existing.map(|id| registry.block_reference(id))
        } else {
            None
        };
        for field in ["name", "description"] {
            if let Some((_, value)) = fields.iter().find(|(key, _)| key == field) {
                let key = format!("{prefix}{field}");
                let text = string(value)?;
                if bundle.get(&key).is_none() {
                    put_base_bundle(bundle, key, text.clone());
                    // readBundle mutates the existing content before an explicit
                    // type can select a distinct new mod-prefixed Block.
                    if block {
                        if let Some(reference) = &existing_block_reference {
                            let content = &mut world.resolve_block_mut(reference).content;
                            if field == "name" {
                                content.localized_name = text;
                            } else {
                                content.description = Some(text);
                            }
                        }
                    }
                }
            }
        }
        let json = if block {
            fields.retain(|(key, _)| key != "name" && key != "description");
            Jval::Object(fields).to_plain()
        } else {
            json
        };
        let pending = Self::declare_mod(
            loaded,
            file,
            content_type,
            json,
            world,
            units.as_deref_mut(),
            registry,
        )?;
        // Existing Block metadata was handled by readBundle above. Merely
        // changing speed must not reset a prior mod's localizedName.
        let existing_block = matches!((&existing_block_reference, &pending.target),
            (Some(existing), PatchTarget::Block(reference)) if existing == reference
        );
        if !existing_block {
            let localized_prefix = if block {
                let value = unlockable_mut(world, units.as_deref_mut(), &pending.target)?;
                format!("{content_type}.{}.", value.name)
            } else {
                prefix
            };
            if content_type == ContentType::Weather {
                registry
                    .with_weather_mut(pending.key.id, |weather| {
                        if let Some(name) = bundle.get(&format!("{localized_prefix}name")) {
                            weather.localized_name = name.into();
                        }
                        if let Some(description) = bundle.get(&format!("{localized_prefix}description")) {
                            weather.description = Some(description.into());
                        }
                    })
                    .ok_or("Missing weather owner")?;
            } else if content_type == ContentType::Team {
                registry
                    .with_team_entry_mut(pending.key.id, |entry| {
                        if let Some(name) = bundle.get(&format!("{localized_prefix}name")) {
                            entry.localized_name = name.into();
                        }
                        if let Some(description) = bundle.get(&format!("{localized_prefix}description")) {
                            entry.description = Some(description.into());
                        }
                    })
                    .ok_or("Missing team entry owner")?;
            } else {
                let value = unlockable_mut(world, units, &pending.target)?;
                if let Some(name) = bundle.get(&format!("{localized_prefix}name")) {
                    value.localized_name = name.into();
                }
                if let Some(description) = bundle.get(&format!("{localized_prefix}description")) {
                    value.description = Some(description.into());
                }
            }
        }
        Ok(pending)
    }

    pub fn finish_mod_content(
        pending: &PendingContent,
        mod_name: &str,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
    ) -> Result<Vec<String>, String> {
        registry.set_current_mod(Some(mod_name.into()));
        let result =
            Self::read_definition_fields(world, units, &pending.target, &pending.fields, registry);
        registry.set_current_mod(None);
        result
    }

    pub(crate) fn read_definition_fields(
        world: &mut World,
        units: Option<&mut UnitWorld>,
        target: &PatchTarget,
        fields: &[(String, Jval)],
        registry: &ContentRegistry,
    ) -> Result<Vec<String>, String> {
        match target {
            PatchTarget::Block(reference) => {
                super::block_content_fields::read_fields(world, reference, fields, registry)
            }
            PatchTarget::Other(key) => {
                match key.content_type {
                    ContentType::Weather => registry
                        .with_weather_mut(key.id, |weather| Self::read_fields(weather, fields, registry))
                        .ok_or("Missing weather owner")??,
                    ContentType::Team => registry
                        .with_team_entry_mut(key.id, |entry| Self::read_fields(entry, fields, registry))
                        .ok_or("Missing team entry owner")??,
                    ContentType::Unit => {
                        let units = units.ok_or("Missing unit owner")?;
                        let unit = Arc::get_mut(
                            units.unit_types.get_mut(&key.id).ok_or("Missing UnitType")?,
                        )
                        .ok_or("UnitType has retained owners")?;
                        Self::read_fields(unit, fields, registry)?;
                    }
                    _ => Self::read_fields(definition_mut(world, units, *key, registry)?, fields, registry)?,
                }
                Ok(Vec::new())
            }
        }
    }

    pub(crate) fn read_fields(
        object: &mut dyn PatchObject,
        fields: &[(String, Jval)],
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        for (name, value) in fields {
            let mut field = Field::Object(object);
            for segment in name.replace(' ', "_").split('.') {
                field = field.child(segment, registry)?;
            }
            read_field(field, value, registry)?;
        }
        Ok(())
    }
}

fn put_base_bundle(bundle: &mut crate::ui::Bundle, key: String, value: String) {
    if let Some(parent) = bundle.parent_mut() {
        put_base_bundle(parent, key, value);
    } else {
        bundle.put(key, value);
    }
}

pub(crate) fn parse_team(value: &Jval) -> Result<&'static crate::game::Team, String> {
    let id: crate::TeamId = match value {
        Jval::Number(number) => number
            .as_i64()
            .ok_or("Team number must be an integer")?
            .try_into()
            .map_err(|_| "Team number outside Team.all")?,
        Jval::String(name) => crate::game::Team::base_teams()
            .iter()
            .find(|team| team.name == *name)
            .map(|team| team.id)
            .ok_or_else(|| format!("Unknown team: {name}"))?,
        _ => return Err("Team must either be a string or a number".into()),
    };
    if usize::from(id) >= crate::game::Team::all().len() {
        return Err(format!("Unknown team: {id}"));
    }
    Ok(crate::game::Team::get(i32::from(id)))
}

fn metadata(
    value: &mut UnlockableContent,
    asset: &ContentAsset,
    origin: ModOrigin,
    fields: &mut Vec<(String, Jval)>,
) -> Result<(), String> {
    let data_patch = matches!(origin, ModOrigin::DataPatch);
    value.minfo.origin = Some(origin);
    value.minfo.source_file = Some(asset.base.path.clone().into());
    value.minfo.asset = data_patch.then(|| asset.base.path.clone());
    read_metadata(value, fields)
}

fn read_metadata(
    value: &mut UnlockableContent,
    fields: &mut Vec<(String, Jval)>,
) -> Result<(), String> {
    if let Some(index) = fields.iter().position(|(key, _)| key == "name") {
        value.localized_name = string(&fields.remove(index).1)?;
    }
    if let Some(index) = fields.iter().position(|(key, _)| key == "description") {
        value.description = Some(string(&fields.remove(index).1)?);
    }
    Ok(())
}

pub(crate) fn unlockable_mut<'a>(
    world: &'a mut World,
    units: Option<&'a mut UnitWorld>,
    target: &PatchTarget,
) -> Result<&'a mut UnlockableContent, String> {
    let key = match target {
        PatchTarget::Block(reference) => {
            return Ok(&mut world.resolve_block_mut(reference).content);
        }
        PatchTarget::Other(key) => *key,
    };
    Ok(match key.content_type {
        ContentType::Item => &mut world.items[key.id as usize].unlockable,
        ContentType::Liquid => &mut world.liquids[key.id as usize].unlockable,
        ContentType::Status => {
            &mut units.ok_or("Missing status owner")?.status_effects[key.id as usize].unlockable
        }
        _ => {
            return Err(format!(
                "{} content metadata owner has not been ported",
                key.content_type
            ));
        }
    })
}

pub(crate) fn unlockable_mut_with_registry<'a>(
    world: &'a mut World,
    units: Option<&'a mut UnitWorld>,
    target: &PatchTarget,
    registry: &ContentRegistry,
) -> Result<&'a mut UnlockableContent, String> {
    let key = match target {
        PatchTarget::Block(reference) => {
            return Ok(&mut world.resolve_block_mut(reference).content);
        }
        PatchTarget::Other(key) => *key,
    };
    match key.content_type {
        ContentType::Unit => {
            let units = units.ok_or("Missing unit owner")?;
            let unit = units
                .unit_types
                .get_mut(&key.id)
                .ok_or("Missing UnitType")?;
            Ok(&mut Arc::get_mut(unit)
                .ok_or("UnitType has retained owners")?
                .unlockable)
        }
        ContentType::Weather | ContentType::Team => Err(format!(
            "{} metadata is owned by ContentRegistry",
            key.content_type
        )),
        ContentType::Item => Ok(&mut world.items[key.id as usize].unlockable),
        ContentType::Liquid => Ok(&mut world.liquids[key.id as usize].unlockable),
        ContentType::Status => Ok(&mut units.ok_or("Missing status owner")?.status_effects[key.id as usize].unlockable),
        _ => Err(format!("{} content metadata owner has not been ported", key.content_type)),
    }
}

pub(crate) fn read_field(
    field: Field<'_>,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    if field.nested() && !matches!(field, Field::Attributes(_)) {
        if let Jval::Object(children) = value {
            // New content properties are ordinary ContentParser object reads,
            // not DataPatcher append expressions.
            match field {
                Field::Object(object) => {
                    return ContentParser::read_fields(object, children, registry);
                }
                Field::Color(color) => {
                    return ContentParser::read_fields(color, children, registry);
                }
                field => return field.assign(value, registry),
            }
        }
    }
    field.assign(value, registry)
}

pub(crate) fn definition_mut<'a>(
    world: &'a mut World,
    units: Option<&'a mut UnitWorld>,
    key: ContentKey,
    _registry: &ContentRegistry,
) -> Result<&'a mut dyn PatchObject, String> {
    Ok(match key.content_type {
        ContentType::Item => &mut world.items[key.id as usize],
        ContentType::Liquid => &mut world.liquids[key.id as usize],
        ContentType::Status => {
            &mut units.ok_or("Missing status owner")?.status_effects[key.id as usize]
        }
        ContentType::Unit => Arc::get_mut(
            units
                .ok_or("Missing unit owner")?
                .unit_types
                .get_mut(&key.id)
                .ok_or("Missing UnitType")?,
        )
        .ok_or("UnitType has retained owners")?,
        ContentType::Weather => return Err(format!("Weather '{}' requires registry owner access", key.id)),
        ContentType::Team => return Err(format!("TeamEntry '{}' requires registry owner access", key.id)),
        _ => return Err("Content constructor did not produce a supported typed definition".into()),
    })
}

pub(crate) fn initialize(
    world: &mut World,
    mut units: Option<&mut UnitWorld>,
    target: &PatchTarget,
    registry: &ContentRegistry,
) -> Result<(), String> {
    initialize_init(world, units.as_deref_mut(), target)?;
    match target {
        PatchTarget::Other(key) if key.content_type == ContentType::Weather => registry
            .with_weather_mut(key.id, |weather| weather.unlockable.post_init())
            .ok_or("Missing weather owner")?,
        PatchTarget::Other(key) if key.content_type == ContentType::Team => registry
            .with_team_entry_mut(key.id, |entry| entry.unlockable.post_init())
            .ok_or("Missing team entry owner")?,
        _ => unlockable_mut_with_registry(world, units, target, registry)?.post_init(),
    }
    Ok(())
}

pub(crate) fn initialize_init(
    world: &mut World,
    units: Option<&mut UnitWorld>,
    target: &PatchTarget,
) -> Result<(), String> {
    let key = match target {
        PatchTarget::Block(reference) => {
            if world
                .defense
                .blocks
                .get(&reference.object_id())
                .is_some_and(|definition| {
                    matches!(
                        &*definition.borrow(),
                        crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(_)
                    )
                })
            {
                let definition = world.defense.blocks[&reference.object_id()].clone();
                let mut definition = definition.borrow_mut();
                let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) =
                    &mut *definition
                else {
                    unreachable!()
                };
                let block = world.blocks.resolve_mut(reference);
                config.base.init(block);
                block.initialize_content(&world.items, &world.liquids, false);
                if config.elevation < 0.0 {
                    config.elevation = block.size as f32 / 2.0;
                }
                let units = units.unwrap();
                let unit = std::sync::Arc::get_mut(
                    units
                        .unit_types
                        .get_mut(&config.unit_type.unwrap())
                        .unwrap(),
                )
                .unwrap();
                config.after_patch(unit);
                return Ok(());
            }
            return super::block_content_init::initialize(world, reference);
        }
        PatchTarget::Other(key) => *key,
    };
    match key.content_type {
        ContentType::Item => {}
        ContentType::Liquid => {
            let liquid = &mut world.liquids[key.id as usize];
            liquid.init();
        }
        ContentType::Status => {
            let units = units.ok_or("Missing status owner")?;
            let effect = &units.status_effects[key.id as usize];
            let opposites: Vec<_> = effect.opposites.iter().copied().collect();
            let affinities: Vec<_> = effect.affinities.iter().copied().collect();
            for other in opposites {
                units.status_effects[key.id as usize]
                    .trans(other, crate::type_::StatusTransition::Opposite);
                units.status_effects[other as usize]
                    .opposites
                    .insert(key.id);
                units.status_effects[other as usize]
                    .trans(key.id, crate::type_::StatusTransition::Opposite);
            }
            for other in affinities {
                units.status_effects[other as usize]
                    .affinities
                    .insert(key.id);
                units.status_effects[key.id as usize].trans(
                    other,
                    crate::type_::StatusTransition::Damage {
                        amount: crate::type_::StatusDamage::Transition,
                        piercing: true,
                        wave_trigger: None,
                    },
                );
            }
        }
        ContentType::Unit => {
            let unit = Arc::get_mut(
                units
                    .ok_or("Missing unit owner")?
                    .unit_types
                    .get_mut(&key.id)
                    .ok_or("Missing UnitType")?,
            )
            .ok_or("UnitType has retained owners")?;
            unit.init_path_type();
        }
        ContentType::Weather | ContentType::Team => {}
        _ => return Err("Unimplemented initialization for this content type".into()),
    }
    Ok(())
}
