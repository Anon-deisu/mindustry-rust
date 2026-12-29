// Source: core/src/mindustry/mod/ContentParser.java
//! The data-asset parser declares real content before deferred field reads, so
//! forward references resolve against the same canonical registry as gameplay.
use super::{
    data::{ContentAsset, DataAsset},
    data_patcher::PatchTarget,
    patch_fields::{string, Field, PatchObject},
};
use crate::{
    arc::graphics::Color,
    content::ContentRegistry,
    content::{Planets, SectorPresets},
    core::World,
    ctype::{ContentKey, ContentType, ModOrigin, UnlockableContent},
    entities::{CombatWorld, UnitWorld},
    io::json_reader::{parse_hjson_document, Jval},
    type_::{
        unit::{ErekirUnitType, MissileUnitType, NeoplasmUnitType, TankUnitType},
        weather::{MagneticStorm, ParticleWeather, RainWeather, SolarFlare},
        CellLiquid, Item, Liquid, Planet, RuleSetter, SectorPreset, StatusEffect, TeamEntry,
        UnitType, Weather,
    },
};
use std::path::Path;
use std::sync::Arc;

/// Live campaign owners used by Planet/SectorPreset content.  These are
/// borrowed from the application so declarations update the same vectors that
/// map generation, renderer and save code consume.
pub struct CampaignContentOwners<'a> {
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub loadouts: &'a crate::content::Loadouts,
    pub waves: &'a mut crate::game::Waves,
    pub assets: Option<&'a Path>,
    pub file_tree: Option<&'a crate::core::FileTree>,
    pub build: i32,
}

pub struct PendingContent {
    pub key: ContentKey,
    pub target: PatchTarget,
    pub asset_index: usize,
    pub fields: Vec<(String, Jval)>,
    pub warnings: Vec<String>,
}

pub struct ContentParser;
impl ContentParser {
    fn declare_campaign_named(
        asset: &mut ContentAsset,
        name: &str,
        origin: ModOrigin,
        fields: &mut Vec<(String, Jval)>,
        campaign: &mut CampaignContentOwners<'_>,
        registry: &mut ContentRegistry,
    ) -> Result<(), String> {
        let kind = asset.content_type;
        match kind {
            ContentType::Planet => {
                // Planet's constructor performs a nullable `locate` for its
                // parent immediately (unlike SectorPreset, which resolves its
                // planet in the deferred read queue). An unresolved/forward
                // parent therefore means no parent rather than a load error.
                let parent = match take_value(fields, "parent") {
                    None | Some(Jval::Null) => None,
                    Some(value) => {
                        let name = string(&value)?;
                        registry
                            .id(ContentType::Planet, &name)
                            .or_else(|| {
                                registry.id(ContentType::Planet, &registry.transform_name(&name))
                            })
                    }
                };
                let radius = take_f32(fields, "radius")?.unwrap_or(1.0);
                let sector_size = take_i32(fields, "sectorSize")?.unwrap_or(0).max(0) as usize;
                let mesh = take_value(fields, "mesh")
                    .map(|mesh| parse_surface_mesh_loader(&mesh, registry))
                    .transpose()?;
                let clouds = take_value(fields, "cloudMesh")
                    .map(|mesh| parse_cloud_mesh_loader(&mesh, registry))
                    .transpose()?;
                let rules = take_value(fields, "rules")
                    .map(parse_rule_setter)
                    .transpose()?;
                let id = registry
                    .register(kind, name)
                    .map_err(|error| error.to_string())?;
                let core = registry.block_reference(crate::content::Blocks::CORE_SHARD);
                let mut planet = Planet::new(
                    id,
                    name,
                    parent,
                    radius,
                    &mut campaign.planets.all,
                    core.clone(),
                );
                if sector_size > 0 {
                    planet.set_sector_grid(sector_size, registry.count(ContentType::Item), core);
                }
                // ContentParser appends the empty selector sector after the
                // Planet constructor, even when a generated grid is present.
                planet.sectors.push(crate::type_::Sector::empty(
                    id,
                    registry.count(ContentType::Item),
                    registry.block_reference(crate::content::Blocks::CORE_SHARD),
                ));
                if let Some(mesh) = mesh {
                    planet.mesh_loader = mesh;
                }
                if let Some(clouds) = clouds {
                    planet.cloud_mesh_loader = clouds;
                }
                if let Some(rules) = rules {
                    planet.rule_setter = rules;
                }
                metadata(&mut planet.unlockable, asset, origin, fields)?;
                fields.retain(|(key, _)| key != "type");
                campaign.planets.all.push(planet);
                asset.content = Some(PatchTarget::Other(ContentKey {
                    content_type: kind,
                    id,
                }));
            }
            ContentType::Sector => {
                field_i32(fields, "sector", 0)?;
                if !fields.iter().any(|(key, _)| key == "sector") {
                    return Err("SectorPresets must have a sector number".into());
                }
                let rules = take_value(fields, "rules")
                    .map(parse_rule_setter)
                    .transpose()?;
                let id = registry
                    .register(kind, name)
                    .map_err(|error| error.to_string())?;
                let mut preset = SectorPreset::new(id, name, None);
                if let Some(rules) = rules {
                    preset.rule_setter = Some(rules);
                }
                metadata(&mut preset.unlockable, asset, origin, fields)?;
                fields.retain(|(key, _)| !matches!(key.as_str(), "type" | "map" | "file"));
                campaign.presets.all.push(preset);
                asset.content = Some(PatchTarget::Other(ContentKey {
                    content_type: kind,
                    id,
                }));
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    pub fn declare(
        asset: &mut ContentAsset,
        asset_index: usize,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
        combat: Option<&mut CombatWorld>,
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
            None,
            combat,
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
        mut campaign: Option<&mut CampaignContentOwners<'_>>,
        combat: Option<&mut CombatWorld>,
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
            ContentType::Planet | ContentType::Sector => {
                let campaign = campaign.as_deref_mut().ok_or_else(|| {
                    format!("{} content requires campaign owners", asset.content_type)
                })?;
                Self::declare_campaign_named(asset, name, origin, &mut fields, campaign, registry)?;
            }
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
                // Constructors publish their base and subtype together. A
                // rejected constructor must not leave a hole in loader IDs.
                let reference = super::block_content::install(world, class, id, name, combat)
                    .inspect_err(|_| registry.remove_last())?;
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
                // "template" selects UnitType defaults. "type" only selects the
                // generated entity class; e.g. a tank does not imply TankUnitType.
                let template = take_value(&mut fields, "template")
                    .as_ref()
                    .map(string)
                    .transpose()?
                    .unwrap_or_default();
                let template = super::block_content::resolve_nested(
                    &template, "UnitType", &mut warnings, registry,
                );
                let create: fn(crate::ContentId, &str) -> UnitType = match template {
                    "UnitType" => |id, name| UnitType::new(id, name),
                    "ErekirUnitType" => |id, name| ErekirUnitType::new(id, name),
                    "NeoplasmUnitType" => |id, name| NeoplasmUnitType::new(id, name),
                    "TankUnitType" => |id, name| TankUnitType::new(id, name),
                    "MissileUnitType" => |id, name| MissileUnitType::new(id, name),
                    _ => return Err(format!("Class '{template}' is not a UnitType")),
                };
                let mut constructor = crate::type_::UnitEntityKind::Unit;
                if let Some(kind) = take_value(&mut fields, "type") {
                    if !matches!(kind, Jval::String(_)) {
                        return Err(format!("Unit '{name}' has an incorrect type. Types must be strings."));
                    }
                    Field::UnitKind(&mut constructor).assign(&kind, registry)?;
                }
                let id = registry
                    .register(ContentType::Unit, name)
                    .map_err(|error| error.to_string())?;
                let mut value = create(id, name);
                if class.is_some() {
                    value.constructor = constructor;
                }
                metadata(&mut value.unlockable, asset, origin, &mut fields)?;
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
                    Some("MagneticStorm") | Some("magneticStorm") => MagneticStorm::new(id, name),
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
        mut campaign: Option<&mut CampaignContentOwners<'_>>,
        combat: Option<&mut CombatWorld>,
    ) -> Result<PendingContent, String> {
        let name = file.file_stem().unwrap().to_string_lossy();
        let full_name = format!("{}-{name}", loaded.name);
        let mut asset = ContentAsset::new(&file.to_string_lossy(), content_type, json);
        let declaration = parse_hjson_document(&asset.data).map_err(|error| error.to_string())?;
        let Jval::Object(declaration_fields) = &declaration else {
            if matches!(content_type, ContentType::Planet | ContentType::Sector) {
                let Jval::String(reference_name) = declaration else {
                    return Err("Content must be a JSON object or content-name string".into());
                };
                let id = registry
                    // Java ContentParser.locate prefers a vanilla/name match,
                    // then tries the current mod-prefixed content name.
                    .id(content_type, &reference_name)
                    .or_else(|| registry.id(content_type, &registry.transform_name(&reference_name)))
                    .ok_or_else(|| {
                        format!("Unknown {} content '{reference_name}'", content_type.name())
                    })?;
                let key = ContentKey { content_type, id };
                return Ok(PendingContent {
                    key,
                    target: PatchTarget::Other(key),
                    asset_index: 0,
                    fields: Vec::new(),
                    warnings: Vec::new(),
                });
            }
            return Err("Content must be a JSON object".into());
        };
        let explicit_block_type = content_type == ContentType::Block
            && declaration_fields.iter().any(|(name, _)| name == "type");
        let registered = registry
            .id(content_type, &name)
            .or_else(|| registry.id(content_type, &full_name));
        let existing = (content_type != ContentType::Planet)
            .then_some(registered)
            .flatten();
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
                ContentType::Planet => {
                    let campaign = campaign
                        .as_deref_mut()
                        .ok_or("Planet replacement requires campaign owners")?;
                    let planet = campaign
                        .planets
                        .all
                        .get_mut(id as usize)
                        .ok_or("Planet exists in registry but has no live definition")?;
                    planet.minfo.source_file = Some(file.to_owned());
                    read_metadata(&mut planet.unlockable, &mut fields)?;
                }
                ContentType::Sector => {
                    let campaign = campaign
                        .as_deref_mut()
                        .ok_or("Sector replacement requires campaign owners")?;
                    let preset = campaign
                        .presets
                        .all
                        .get_mut(id as usize)
                        .ok_or("Sector exists in registry but has no live definition")?;
                    preset.minfo.source_file = Some(file.to_owned());
                    read_metadata(&mut preset.unlockable, &mut fields)?;
                    if let Some(rules) = take_value(&mut fields, "rules") {
                        preset.rule_setter = Some(parse_rule_setter(rules)?);
                    }
                }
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
                    let value = unlockable_mut(world, units, &target)?;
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
                    | ContentType::Planet
                    | ContentType::Sector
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
            campaign,
            combat,
        )?;
        if explicit_block_type && registered.is_some() {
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
        mut campaign: Option<&mut CampaignContentOwners<'_>>,
        combat: Option<&mut CombatWorld>,
    ) -> Result<PendingContent, String> {
        if matches!(content_type, ContentType::Planet | ContentType::Sector)
            && matches!(
                parse_hjson_document(&json).map_err(|error| error.to_string())?,
                Jval::String(_)
            )
        {
            // Planet/Sector string references use locate() and have no
            // localized fields to feed through readBundle.
            return Self::declare_mod(
                loaded,
                file,
                content_type,
                json,
                world,
                units,
                registry,
                campaign,
                combat,
            );
        }
        let Some(bundle) = bundle else {
            return Self::declare_mod(
                loaded,
                file,
                content_type,
                json,
                world,
                units,
                registry,
                campaign,
                combat,
            );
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
                    } else if let Some(id) = existing.filter(|_| {
                        matches!(content_type, ContentType::Planet | ContentType::Sector)
                    }) {
                        // Java readBundle updates the located content object as
                        // a side effect before parsing. Planet object
                        // declarations deliberately construct a new mod
                        // planet, but a missing base bundle key still updates
                        // the vanilla Planet found by locate(). SectorPreset
                        // declarations replace that same existing owner.
                        let campaign = campaign.as_deref_mut().ok_or_else(|| {
                            format!("{content_type} bundle localization requires campaign owners")
                        })?;
                        let unlockable = if content_type == ContentType::Planet {
                            &mut campaign.planets.all[id as usize].unlockable
                        } else {
                            &mut campaign.presets.all[id as usize].unlockable
                        };
                        if field == "name" {
                            unlockable.localized_name = text;
                        } else {
                            unlockable.description = Some(text);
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
            campaign.as_deref_mut(),
            combat,
        )?;
        if let PatchTarget::Block(reference) = &pending.target {
            super::block_content::environment::localize(world, reference, bundle);
        }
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
                        if let Some(description) =
                            bundle.get(&format!("{localized_prefix}description"))
                        {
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
                        if let Some(description) =
                            bundle.get(&format!("{localized_prefix}description"))
                        {
                            entry.description = Some(description.into());
                        }
                    })
                    .ok_or("Missing team entry owner")?;
            } else if matches!(content_type, ContentType::Planet | ContentType::Sector) {
                let campaign = campaign.as_deref_mut().ok_or_else(|| {
                    format!("{content_type} localization requires campaign owners")
                })?;
                if content_type == ContentType::Planet {
                    // Planet's ContentParser is intentionally different from
                    // SectorPreset: an object declaration always constructs a
                    // new mod-prefixed Planet even if locate() found a vanilla
                    // planet. Java readBundle still uses the located planet's
                    // key, then removes name/description before constructing
                    // the new object. The constructor therefore resolves its
                    // own full-name bundle key (or falls back to that name).
                    let value = &mut campaign.planets.all[pending.key.id as usize].unlockable;
                    let own_prefix = format!("{content_type}.{}.", value.name);
                    value.localized_name = bundle
                        .get(&format!("{own_prefix}name"))
                        .unwrap_or(&value.name)
                        .to_owned();
                    value.description = bundle
                        .get(&format!("{own_prefix}description"))
                        .map(str::to_owned);
                } else {
                    let value = &mut campaign.presets.all[pending.key.id as usize].unlockable;
                    if let Some(name) = bundle.get(&format!("{localized_prefix}name")) {
                        value.localized_name = name.into();
                    }
                    if let Some(description) = bundle.get(&format!("{localized_prefix}description")) {
                        value.description = Some(description.into());
                    }
                }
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
        mut campaign: Option<&mut CampaignContentOwners<'_>>,
        combat: Option<&mut CombatWorld>,
    ) -> Result<Vec<String>, String> {
        registry.set_current_mod(Some(mod_name.into()));
        let result = Self::read_definition_fields(
            world,
            units,
            &pending.target,
            &pending.fields,
            registry,
            campaign.as_deref_mut(),
            combat,
        );
        registry.set_current_mod(None);
        result
    }

    pub(crate) fn read_definition_fields(
        world: &mut World,
        units: Option<&mut UnitWorld>,
        target: &PatchTarget,
        fields: &[(String, Jval)],
        registry: &ContentRegistry,
        mut campaign: Option<&mut CampaignContentOwners<'_>>,
        mut combat: Option<&mut CombatWorld>,
    ) -> Result<Vec<String>, String> {
        match target {
            PatchTarget::Block(reference) => {
                super::block_content_fields::read_fields(world, reference, fields, registry, combat)
            }
            PatchTarget::Other(key) => {
                let mut warnings = Vec::new();
                match key.content_type {
                    ContentType::Planet => {
                        let campaign = campaign
                            .as_deref_mut()
                            .ok_or("Planet field reads require campaign owners")?;
                        let planet = campaign
                            .planets
                            .all
                            .get_mut(key.id as usize)
                            .ok_or("Planet exists in registry but has no live definition")?;
                        let mut remaining = fields.to_vec();
                        if let Some(generator) = take_value(&mut remaining, "generator") {
                            planet.generator = parse_planet_generator(&generator)?;
                            if let Jval::Object(properties) = &generator
                                && let Some((_, loadout)) = properties.iter().find(|(key, _)| key == "defaultLoadout")
                            {
                                planet.generator_loadout = Some(parse_schematic(
                                    loadout,
                                    campaign.loadouts,
                                    campaign.file_tree,
                                    world,
                                    registry,
                                )?);
                            }
                        }
                        if let Some(mesh) = take_value(&mut remaining, "mesh") {
                            planet.mesh_loader = parse_surface_mesh_loader(&mesh, registry)?;
                        }
                        if let Some(mesh) = take_value(&mut remaining, "cloudMesh") {
                            planet.cloud_mesh_loader = parse_cloud_mesh_loader(&mesh, registry)?;
                        }
                        if let Some(rules) = take_value(&mut remaining, "rules") {
                            planet.rule_setter = parse_rule_setter(rules)?;
                        }
                        if let Some(value) = take_value(&mut remaining, "campaignRules") {
                            planet.campaign_rules = parse_campaign_rules(value)?;
                        }
                        if let Some(value) = take_value(&mut remaining, "campaignRuleDefaults") {
                            planet.campaign_rule_defaults = parse_campaign_rules(value)?;
                        }
                        if let Some(value) = take_value(&mut remaining, "ambientMusic") {
                            planet.ambient_music = parse_music_names(value)?;
                        }
                        if let Some(value) = take_value(&mut remaining, "darkMusic") {
                            planet.dark_music = parse_music_names(value)?;
                        }
                        if let Some(value) = take_value(&mut remaining, "data") {
                            planet.data = Some(
                                serde_json::from_value(value.into_serde())
                                    .map_err(|error| format!("Planet.data: {error}"))?,
                            );
                        }
                        if let Some(value) = take_value(&mut remaining, "unlockedOnLand") {
                            let values = match value {
                                Jval::Array(values) => values,
                                Jval::Null => Vec::new(),
                                _ => return Err("Planet.unlockedOnLand must be an array".into()),
                            };
                            planet.unlocked_on_land = values
                                .iter()
                                .map(|value| {
                                    let name = string(value)?;
                                    let transformed = registry.transform_name(&name);
                                    [
                                        ContentType::Block,
                                        ContentType::Item,
                                        ContentType::Unit,
                                        ContentType::Liquid,
                                        ContentType::Planet,
                                    ]
                                    .into_iter()
                                    .find_map(|kind| {
                                        let id = registry
                                            .id(kind, &name)
                                            .or_else(|| registry.id(kind, &transformed))?;
                                        Some(if kind == ContentType::Block {
                                            crate::ctype::ContentValue::Block(
                                                registry.block_reference(id),
                                            )
                                        } else {
                                            crate::ctype::ContentValue::Other(ContentKey {
                                                content_type: kind,
                                                id,
                                            })
                                        })
                                    })
                                        .ok_or_else(|| {
                                            format!("Unknown planet unlockedOnLand content '{name}'")
                                        })
                                })
                                .collect::<Result<Vec<_>, String>>()?;
                        }
                        if let Some(value) = take_value(&mut remaining, "sectorCaptureReplacements") {
                            let entries = match value {
                                Jval::Object(entries) => entries,
                                Jval::Null => Vec::new(),
                                _ => return Err("Planet.sectorCaptureReplacements must be an object".into()),
                            };
                            planet.sector_capture_replacements = entries
                                .iter()
                                .map(|(from, to)| {
                                    let to = string(to)?;
                                    let transformed_from = registry.transform_name(from);
                                    let from = registry
                                        .id(ContentType::Block, &transformed_from)
                                        .or_else(|| registry.id(ContentType::Block, from))
                                        .ok_or_else(|| format!("Unknown block '{from}' in sectorCaptureReplacements"))?;
                                    let transformed_to = registry.transform_name(&to);
                                    let to = registry
                                        .id(ContentType::Block, &transformed_to)
                                        .or_else(|| registry.id(ContentType::Block, &to))
                                        .ok_or_else(|| format!("Unknown block '{to}' in sectorCaptureReplacements"))?;
                                    Ok((registry.block_reference(from), registry.block_reference(to)))
                                })
                                .collect::<Result<_, String>>()?;
                        }
                        Self::read_fields(
                            &mut CampaignFields::Planet(planet),
                            &remaining,
                            registry,
                            &mut warnings,
                        )?;
                    }
                    ContentType::Sector => {
                        let campaign = campaign
                            .as_deref_mut()
                            .ok_or("Sector field reads require campaign owners")?;
                        let mut remaining = fields.to_vec();
                        let shields =
                            if let Some(shields) = take_value(&mut remaining, "shieldSectors") {
                                let values = match shields {
                                    Jval::Array(values) => values,
                                    _ => return Err("shieldSectors must be an array".into()),
                                };
                                Some(
                                    values
                                        .iter()
                                        .map(|value| {
                                            let name = string(value)?;
                                            let id = registry
                                                .id(ContentType::Sector, &name)
                                                .or_else(|| {
                                                    registry.id(
                                                        ContentType::Sector,
                                                        &registry.transform_name(&name),
                                                    )
                                                })
                                                .ok_or_else(|| {
                                                    format!("Unknown sector preset '{name}'")
                                                })?;
                                            Ok(id)
                                        })
                                        .collect::<Result<Vec<_>, String>>()?,
                                )
                            } else {
                                None
                            };
                        let preset = campaign
                            .presets
                            .all
                            .get_mut(key.id as usize)
                            .ok_or("Sector exists in registry but has no live definition")?;
                        if let Some(rules) = take_value(&mut remaining, "rules") {
                            preset.rule_setter = Some(parse_rule_setter(rules)?);
                        }
                        if let Some(shields) = shields {
                            preset.shield_preset_ids = shields;
                        }
                        let planet = take_content_id(
                            &mut remaining,
                            "planet",
                            ContentType::Planet,
                            registry,
                        )?
                        .or(preset.planet)
                        .unwrap_or(crate::content::Planets::SERPULO);
                        if let Some(sector) = take_i32(&mut remaining, "sector")? {
                            if let Some(previous) = preset.sector {
                                let old = &mut campaign.planets.all[previous.planet as usize]
                                    .sectors[previous.id as usize];
                                if old.preset == Some(preset.id) {
                                    old.preset = None;
                                }
                            }
                            preset
                                .initialize_with_file_tree(
                                    &mut campaign.planets.all,
                                    planet,
                                    sector,
                                    true,
                                    campaign.assets,
                                    campaign.file_tree,
                                    campaign.build,
                                )
                                .map_err(|error| error.to_string())?;
                        }
                        // Java consumes these selectors before reflective reads.
                        remaining.retain(|(name, _)| {
                            !matches!(name.as_str(), "map" | "file" | "planet" | "sector")
                        });
                        Self::read_fields(
                            &mut CampaignFields::Sector(preset),
                            &remaining,
                            registry,
                            &mut warnings,
                        )?;
                    }
                    ContentType::Weather => registry
                        .with_weather_mut(key.id, |weather| {
                            Self::read_fields(weather, fields, registry, &mut warnings)
                        })
                        .ok_or("Missing weather owner")??,
                    ContentType::Team => registry
                        .with_team_entry_mut(key.id, |entry| {
                            Self::read_fields(entry, fields, registry, &mut warnings)
                        })
                        .ok_or("Missing team entry owner")??,
                    ContentType::Unit => {
                        let units = units.ok_or("Missing unit owner")?;
                        let unit = units.canonical_unit_type_mut(key.id)?;
                        unit.before_parse();
                        if let Some((_, value)) = fields.iter().find(|(name, _)| name == "requirements") {
                            super::block_content::units::read_unit_requirements(
                                world, key.id, value, registry,
                            )?;
                        }
                        if let Some((_, controller)) = fields.iter().find(|(name, _)| name == "controller")
                            .or_else(|| fields.iter().find(|(name, _)| name == "aiController"))
                        {
                            unit.ai_controller = Some(resolve_controller(controller, registry, &mut warnings)?);
                        }
                        if let Some((_, controller)) = fields.iter().find(|(name, _)| name == "defaultController") {
                            unit.controller = crate::type_::ControllerSelection::Always(
                                resolve_controller(controller, registry, &mut warnings)?,
                            );
                        }
                        if let Some((_, waves)) = fields.iter().find(|(name, _)| name == "waves") {
                            let groups = read_unit_waves(key.id, waves, registry)?;
                            campaign
                                .as_deref_mut()
                                .ok_or("Unit waves require the default wave table")?
                                .waves
                                .add_all(registry, groups)?;
                        }
                        for (name, value) in fields {
                            read_unit_field(unit, name, value, registry, combat.as_deref_mut(), &mut warnings)?;
                        }
                    }
                    _ => Self::read_fields(
                        definition_mut(world, units, *key, registry)?,
                        fields,
                        registry,
                        &mut warnings,
                    )?,
                }
                Ok(warnings)
            }
        }
    }

    pub(crate) fn read_fields(
        object: &mut dyn PatchObject,
        fields: &[(String, Jval)],
        registry: &ContentRegistry,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        for (name, value) in fields {
            read_property(object, name, value, registry, warnings)?;
        }
        Ok(())
    }
}

fn resolve_controller(
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<crate::type_::ControllerFactory, String> {
    let class = super::block_content::resolve_nested(&string(value)?, "FlyingAI", warnings, registry);
    if class == "NoAI" {
        return Ok(crate::type_::ControllerFactory::None);
    }
    let mut controller = None;
    Field::AiController(&mut controller).assign(&Jval::String(class.into()), registry)?;
    Ok(controller.unwrap())
}

fn read_unit_field(
    unit: &mut UnitType,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    combat: Option<&mut CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    match name {
        "requirements" | "controller" | "aiController" | "defaultController" | "waves" => Ok(()),
        "abilities" => super::patch_abilities::read_abilities(
            &mut unit.abilities, value, registry, combat, warnings,
        ),
        "weapons" => {
            let add = sequence_add(value);
            let Jval::Array(values) = add.unwrap_or(value) else {
                return Err("Expected weapon array".into());
            };
            let weapons = super::patch_fields::read_weapons(values, registry, combat, warnings)?;
            if add.is_some() {
                unit.weapons.extend(weapons);
            } else {
                unit.weapons = weapons;
            }
            Ok(())
        }
        "parts" => {
            let parts = super::block_content::draw_part::read_parts(value, registry, warnings)?;
            if sequence_add(value).is_some() {
                unit.parts.extend(parts);
            } else {
                unit.parts = parts;
            }
            Ok(())
        }
        _ => read_property(unit, name, value, registry, warnings),
    }
}

fn sequence_add(value: &Jval) -> Option<&Jval> {
    let Jval::Object(fields) = value else {
        return None;
    };
    fields.iter().find(|(name, _)| name == "add").map(|(_, value)| value)
}

pub(super) fn read_property(
    object: &mut dyn PatchObject,
    name: &str,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    // ContentParser ignores unrecognised property names, but not malformed
    // values on known fields. Dotted paths belong to DataPatcher, not here.
    match object.field(&name.replace(' ', "_")) {
        Ok(field) => read_field(field, value, registry, warnings),
        Err(error) if error.starts_with("Unknown ") => {
            warnings.push(format!("Unknown field '{name}'"));
            Ok(())
        }
        Err(error) => Err(error),
    }
}

enum CampaignFields<'a> {
    Planet(&'a mut Planet),
    Sector(&'a mut SectorPreset),
}

impl PatchObject for CampaignFields<'_> {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        match self {
            Self::Planet(planet) => Ok(match name {
                "orbitSpacing" => Field::F32(&mut planet.orbit_spacing),
                "radius" => Field::F32(&mut planet.radius),
                "camRadius" => Field::F32(&mut planet.cam_radius),
                "minZoom" => Field::F32(&mut planet.min_zoom),
                "maxZoom" => Field::F32(&mut planet.max_zoom),
                "drawOrbit" => Field::Bool(&mut planet.draw_orbit),
                "atmosphereRadIn" => Field::F32(&mut planet.atmosphere_rad_in),
                "atmosphereRadOut" => Field::F32(&mut planet.atmosphere_rad_out),
                "clipRadius" => Field::F32(&mut planet.clip_radius),
                "orbitRadius" => Field::F32(&mut planet.orbit_radius),
                "totalRadius" => Field::F32(&mut planet.total_radius),
                "orbitTime" => Field::F32(&mut planet.orbit_time),
                "rotateTime" => Field::F32(&mut planet.rotate_time),
                "orbitOffset" => Field::F32(&mut planet.orbit_offset),
                "sectorApproxRadius" => Field::F32(&mut planet.sector_approx_radius),
                "tidalLock" => Field::Bool(&mut planet.tidal_lock),
                "accessible" => Field::Bool(&mut planet.accessible),
                "defaultEnv" => Field::I32(&mut planet.default_env),
                "updateLighting" => Field::Bool(&mut planet.update_lighting),
                "lightSrcFrom" => Field::F32(&mut planet.light_src_from),
                "lightSrcTo" => Field::F32(&mut planet.light_src_to),
                "lightDstFrom" => Field::F32(&mut planet.light_dst_from),
                "lightDstTo" => Field::F32(&mut planet.light_dst_to),
                "startSector" => Field::I32(&mut planet.start_sector),
                "sectorSeed" => Field::I32(&mut planet.sector_seed),
                "launchCapacityMultiplier" => Field::F32(&mut planet.launch_capacity_multiplier),
                "bloom" => Field::Bool(&mut planet.bloom),
                "visible" => Field::Bool(&mut planet.visible),
                "hasAtmosphere" => Field::Bool(&mut planet.has_atmosphere),
                "allowLaunchSchematics" => Field::Bool(&mut planet.allow_launch_schematics),
                "allowLaunchLoadout" => Field::Bool(&mut planet.allow_launch_loadout),
                "allowSectorInvasion" => Field::Bool(&mut planet.allow_sector_invasion),
                "allowLegacyLaunchPads" => Field::Bool(&mut planet.allow_legacy_launch_pads),
                "clearSectorOnLose" => Field::Bool(&mut planet.clear_sector_on_lose),
                "enemyBuildSpeedMultiplier" => Field::F32(&mut planet.enemy_build_speed_multiplier),
                "enemyFactoryActivationDelay" => {
                    Field::F32(&mut planet.enemy_factory_activation_delay)
                }
                "enemyInfiniteItems" => Field::Bool(&mut planet.enemy_infinite_items),
                "enemyCoreSpawnReplace" => Field::Bool(&mut planet.enemy_core_spawn_replace),
                "prebuildBase" => Field::Bool(&mut planet.prebuild_base),
                "allowWaves" => Field::Bool(&mut planet.allow_waves),
                "allowLaunchToNumbered" => Field::Bool(&mut planet.allow_launch_to_numbered),
                "allowCampaignRules" => Field::Bool(&mut planet.allow_campaign_rules),
                "alwaysPlayMusic" => Field::Bool(&mut planet.always_play_music),
                "allowSelfSectorLaunch" => Field::Bool(&mut planet.allow_self_sector_launch),
                "autoAssignPlanet" => Field::Bool(&mut planet.auto_assign_planet),
                "showRtsAIRule" => Field::Bool(&mut planet.show_rts_ai_rule),
                "loadPlanetData" => Field::Bool(&mut planet.load_planet_data),
                "defaultAttributes" => Field::Attributes(&mut planet.default_attributes),
                "landCloudColor" => Field::Color(&mut planet.land_cloud_color),
                "lightColor" => Field::Color(&mut planet.light_color),
                "atmosphereColor" => Field::Color(&mut planet.atmosphere_color),
                "iconColor" => Field::Color(&mut planet.icon_color),
                "icon" => Field::Text(&mut planet.icon),
                "launchMusic" => Field::Text(&mut planet.launch_music),
                "defaultCore" => Field::Block(&mut planet.default_core),
                "parent" => Field::OptionalContent(&mut planet.parent, ContentType::Planet),
                "solarSystem" => Field::Content(&mut planet.solar_system, ContentType::Planet),
                "children" => Field::ContentVec(&mut planet.children, ContentType::Planet),
                "statParent" => {
                    Field::OptionalContent(&mut planet.stat_parent, ContentType::Planet)
                }
                "launchCandidates" => {
                    Field::ContentVec(&mut planet.launch_candidates, ContentType::Planet)
                }
                "updateGroup" => Field::ContentSet(&mut planet.update_group, ContentType::Planet),
                _ => {
                    return crate::modding::patch_fields::unlockable_field(
                        &mut planet.unlockable,
                        name,
                    )
                }
            }),
            Self::Sector(preset) => Ok(match name {
                "captureWave" => Field::I32(&mut preset.capture_wave),
                "difficulty" => Field::F32(&mut preset.difficulty),
                "startWaveTimeMultiplier" => Field::F32(&mut preset.start_wave_time_multiplier),
                "addStartingItems" => Field::Bool(&mut preset.add_starting_items),
                "noLighting" => Field::Bool(&mut preset.no_lighting),
                "isLastSector" => Field::Bool(&mut preset.is_last_sector),
                "requireUnlock" => Field::Bool(&mut preset.require_unlock),
                "showHidden" => Field::Bool(&mut preset.show_hidden),
                "showSectorLandInfo" => Field::Bool(&mut preset.show_sector_land_info),
                "overrideLaunchDefaults" => Field::Bool(&mut preset.override_launch_defaults),
                "allowLaunchSchematics" => Field::Bool(&mut preset.allow_launch_schematics),
                "allowLaunchLoadout" => Field::Bool(&mut preset.allow_launch_loadout),
                "attackAfterWaves" => Field::Bool(&mut preset.attack_after_waves),
                "originalPosition" => Field::I32(&mut preset.original_position),
                "outline" => Field::Bool(&mut preset.outline),
                "outlineRadius" => Field::I32(&mut preset.outline_radius),
                "outlineColor" => Field::Color(&mut preset.outline_color),
                "fileName" => Field::OptionalText(&mut preset.file_name),
                _ => {
                    return crate::modding::patch_fields::unlockable_field(
                        &mut preset.unlockable,
                        name,
                    )
                }
            }),
        }
    }
}

fn put_base_bundle(bundle: &mut crate::ui::Bundle, key: String, value: String) {
    if let Some(parent) = bundle.parent_mut() {
        put_base_bundle(parent, key, value);
    } else {
        bundle.put(key, value);
    }
}

fn take_value(fields: &mut Vec<(String, Jval)>, name: &str) -> Option<Jval> {
    fields
        .iter()
        .position(|(field, _)| field == name)
        .map(|index| fields.remove(index).1)
}

fn take_i32(fields: &mut Vec<(String, Jval)>, name: &str) -> Result<Option<i32>, String> {
    take_value(fields, name)
        .map(|value| match value {
            Jval::Number(number) => number
                .as_i64()
                .and_then(|value| i32::try_from(value).ok())
                .ok_or_else(|| format!("{name} must be a 32-bit integer")),
            _ => Err(format!("{name} must be a number")),
        })
        .transpose()
}

fn take_f32(fields: &mut Vec<(String, Jval)>, name: &str) -> Result<Option<f32>, String> {
    take_value(fields, name)
        .map(|value| match value {
            Jval::Number(number) => number
                .as_f64()
                .map(|value| value as f32)
                .ok_or_else(|| format!("{name} must be a number")),
            _ => Err(format!("{name} must be a number")),
        })
        .transpose()
}

fn take_content_id(
    fields: &mut Vec<(String, Jval)>,
    name: &str,
    kind: ContentType,
    registry: &ContentRegistry,
) -> Result<Option<crate::ContentId>, String> {
    let Some(value) = take_value(fields, name) else {
        return Ok(None);
    };
    if matches!(value, Jval::Null) {
        return Ok(None);
    }
    let name = string(&value)?;
    registry
        .id(kind, &name)
        .or_else(|| registry.id(kind, &registry.transform_name(&name)))
        .ok_or_else(|| format!("Unknown {} content '{name}'", kind.name()))
        .map(Some)
}

fn color(value: &Jval, default: &str) -> Result<Color, String> {
    let value = match value {
        Jval::String(value) => value.as_str(),
        Jval::Null => default,
        Jval::Number(_) | Jval::Bool(_) => return Color::value_of(&string(value)?).map_err(|error| error.to_string()),
        Jval::Array(_) | Jval::Object(_) => return Err("Color must be a scalar".into()),
    };
    Color::value_of(value).map_err(|error| error.to_string())
}

fn field_f32(fields: &[(String, Jval)], name: &str, default: f32) -> Result<f32, String> {
    match fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, value)| value)
    {
        Some(Jval::Number(number)) => number
            .as_f64()
            .map(|number| number as f32)
            .ok_or_else(|| format!("Mesh.{name} must be a number")),
        Some(_) => Err(format!("Mesh.{name} must be a number")),
        None => Ok(default),
    }
}

fn field_i32(fields: &[(String, Jval)], name: &str, default: i32) -> Result<i32, String> {
    match fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, value)| value)
    {
        Some(Jval::Number(number)) => number
            .as_i64()
            .and_then(|number| i32::try_from(number).ok())
            .ok_or_else(|| format!("Mesh.{name} must be a 32-bit integer")),
        Some(_) => Err(format!("Mesh.{name} must be a number")),
        None => Ok(default),
    }
}

fn field_string<'a>(
    fields: &'a [(String, Jval)],
    name: &str,
    default: &'a str,
) -> Result<&'a str, String> {
    match fields
        .iter()
        .find(|(field, _)| field == name)
        .map(|(_, value)| value)
    {
        Some(Jval::String(value)) => Ok(value),
        Some(_) => Err(format!("Mesh.{name} must be a string")),
        None => Ok(default),
    }
}

fn capitalize_mesh_type(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn parse_mesh_spec(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<crate::type_::planet::PlanetMeshSpec, String> {
    use crate::type_::planet::PlanetMeshSpec as Mesh;
    match value {
        Jval::Array(meshes) => Ok(Mesh::Multi(
            meshes
                .iter()
                .map(|mesh| parse_mesh_spec(mesh, registry))
                .collect::<Result<_, _>>()?,
        )),
        Jval::Object(fields) => {
            let kind = capitalize_mesh_type(field_string(fields, "type", "NoiseMesh")?);
            match kind.as_str() {
                "NoiseMesh" => {
                    let base = fields
                        .iter()
                        .find(|(field, _)| field == "color1")
                        .or_else(|| fields.iter().find(|(field, _)| field == "color"))
                        .map(|(_, value)| color(value, "ffffffff"))
                        .transpose()?
                        .unwrap_or(Color::WHITE);
                    let tint = fields
                        .iter()
                        .find(|(field, _)| field == "color2")
                        .or_else(|| fields.iter().find(|(field, _)| field == "color"))
                        .map(|(_, value)| color(value, "ffffffff"))
                        .transpose()?
                        .unwrap_or(Color::WHITE);
                    Ok(Mesh::Noise {
                        seed: field_i32(fields, "seed", 0)?,
                        divisions: field_i32(fields, "divisions", 1)?,
                        radius: field_f32(fields, "radius", 1.0)?,
                        octaves: field_i32(fields, "octaves", 1)?,
                        persistence: field_f32(fields, "persistence", 0.5)?,
                        scale: field_f32(fields, "scale", 1.0)?,
                        mag: field_f32(fields, "mag", 0.5)?,
                        base,
                        tint,
                        color_octaves: field_i32(fields, "colorOct", 1)?,
                        color_persistence: field_f32(fields, "colorPersistence", 0.5)?,
                        color_scale: field_f32(fields, "colorScale", 1.0)?,
                        color_threshold: field_f32(fields, "colorThreshold", 0.5)?,
                    })
                }
                "SunMesh" => {
                    let values = fields
                        .iter()
                        .find(|(field, _)| field == "colors")
                        .map(|(_, value)| value)
                        .ok_or("SunMesh requires colors")?;
                    let Jval::Array(values) = values else {
                        return Err("SunMesh.colors must be an array".into());
                    };
                    let colors = values
                        .iter()
                        .map(|value| color(value, "ffffffff"))
                        .collect::<Result<Vec<_>, _>>()?;
                    Ok(Mesh::Sun {
                        divisions: field_i32(fields, "divisions", 1)?,
                        octaves: field_i32(fields, "octaves", 1)? as f64,
                        persistence: field_f32(fields, "persistence", 0.5)? as f64,
                        scale: field_f32(fields, "scl", 1.0)? as f64,
                        power: field_f32(fields, "pow", 1.0)? as f64,
                        mag: field_f32(fields, "mag", 0.5)? as f64,
                        color_scale: field_f32(fields, "colorScale", 1.0)?,
                        colors,
                    })
                }
                "HexSkyMesh" => {
                    let color = fields
                        .iter()
                        .find(|(field, _)| field == "color")
                        .map(|(_, value)| color(value, "ffffffff"))
                        .transpose()?
                        .unwrap_or(Color::WHITE);
                    Ok(Mesh::Sky(crate::type_::planet::CloudMeshSpec {
                        seed: field_i32(fields, "seed", 0)?,
                        speed: field_f32(fields, "speed", 0.0)?,
                        radius: field_f32(fields, "radius", 1.0)?,
                        divisions: field_i32(fields, "divisions", 3)?,
                        color,
                        octaves: field_i32(fields, "octaves", 1)?,
                        persistence: field_f32(fields, "persistence", 0.5)?,
                        scale: field_f32(fields, "scale", 1.0)?,
                        threshold: field_f32(fields, "thresh", 0.5)?,
                        transform: crate::graphics::g3d::camera::IDENTITY,
                    }))
                }
                "MultiMesh" => {
                    let meshes = fields
                        .iter()
                        .find(|(field, _)| field == "meshes")
                        .map(|(_, value)| value)
                        .ok_or("MultiMesh requires meshes")?;
                    parse_mesh_spec(meshes, registry)
                }
                "MatMesh" => {
                    let mesh = fields
                        .iter()
                        .find(|(field, _)| field == "mesh")
                        .map(|(_, value)| value)
                        .ok_or("MatMesh requires mesh")?;
                    let transform = fields
                        .iter()
                        .find(|(field, _)| field == "mat")
                        .map(|(_, value)| parse_mat3d(value))
                        .transpose()?
                        .unwrap_or(crate::graphics::g3d::camera::IDENTITY);
                    Ok(Mesh::Mat {
                        mesh: Box::new(parse_mesh_spec(mesh, registry)?),
                        transform,
                    })
                }
                other => Err(format!("Unknown mesh type: {other}")),
            }
        }
        _ => Err("Meshes must be objects or arrays".into()),
    }
}

/// ContentParser validates the declaration shape immediately, but the Java
/// Planet mesh provider parses the mesh only when loaded and catches failures
/// by returning its default unlit sphere. Keep that loader boundary here.
fn parse_surface_mesh_loader(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<crate::type_::planet::PlanetMeshSpec, String> {
    if !matches!(value, Jval::Object(_) | Jval::Array(_)) {
        return Err("Meshes must be objects".into());
    }
    Ok(parse_mesh_spec(value, registry).unwrap_or_else(|error| {
        eprintln!("Error loading planet mesh: {error}");
        crate::type_::planet::PlanetMeshSpec::Sphere { divisions: 2 }
    }))
}

fn parse_mat3d(value: &Jval) -> Result<[f32; 16], String> {
    use crate::graphics::g3d::camera::{multiply, IDENTITY};
    match value {
        Jval::Null => Ok(IDENTITY),
        Jval::Array(values) if values.len() == 3 => {
            let offset = parse_mesh_vec3(value)?;
            Ok(mesh_translation(offset))
        }
        Jval::Array(_) => Err("Mat3D transform array must have three values".into()),
        Jval::Object(fields) => {
            if ["x", "y", "z"]
                .iter()
                .all(|key| fields.iter().any(|(field, _)| field == key))
            {
                return Ok(mesh_translation(crate::arc::math::Vec3::new(
                    field_f32(fields, "x", 0.0)?,
                    field_f32(fields, "y", 0.0)?,
                    field_f32(fields, "z", 0.0)?,
                )));
            }
            let mut matrix = IDENTITY;
            for (name, value) in fields {
                let operation = match name.as_str() {
                    "translate" | "trans" => Some(mesh_translation(parse_mesh_vec3(value)?)),
                    "scale" | "scl" => Some(mesh_scaling(parse_mesh_vec3(value)?)),
                    "rotate" | "rot" => {
                        let axis = parse_mesh_vec3(value)?;
                        let degrees = field_f32(fields, "degrees", 0.0)?;
                        Some(mesh_rotation(axis, degrees))
                    }
                    "multiply" | "mul" => Some(parse_mat3d(value)?),
                    "x" | "y" | "z" | "degrees" => None,
                    other => return Err(format!("Unknown matrix transformation: '{other}'")),
                };
                if let Some(operation) = operation {
                    matrix = multiply(&matrix, &operation);
                }
            }
            Ok(matrix)
        }
        _ => Err("Mat3D transform must be an object, null, or vector".into()),
    }
}

fn mesh_number(value: &Jval, field: &str) -> Result<f32, String> {
    match value {
        Jval::Number(number) => number
            .as_f64()
            .map(|number| number as f32)
            .ok_or_else(|| format!("{field} must be numeric")),
        _ => Err(format!("{field} must be numeric")),
    }
}

fn parse_mesh_vec3(value: &Jval) -> Result<crate::arc::math::Vec3, String> {
    use crate::arc::math::Vec3;
    match value {
        Jval::Array(values) if values.len() == 3 => Ok(Vec3::new(
            mesh_number(&values[0], "Mat3D vector")?,
            mesh_number(&values[1], "Mat3D vector")?,
            mesh_number(&values[2], "Mat3D vector")?,
        )),
        Jval::Object(fields) => Ok(Vec3::new(
            field_f32(fields, "x", 0.0)?,
            field_f32(fields, "y", 0.0)?,
            field_f32(fields, "z", 0.0)?,
        )),
        _ => Err("Mat3D vector must have x/y/z fields or three array values".into()),
    }
}

fn mesh_translation(value: crate::arc::math::Vec3) -> [f32; 16] {
    let mut matrix = crate::graphics::g3d::camera::IDENTITY;
    matrix[12] = value.x;
    matrix[13] = value.y;
    matrix[14] = value.z;
    matrix
}

fn mesh_scaling(value: crate::arc::math::Vec3) -> [f32; 16] {
    let mut matrix = crate::graphics::g3d::camera::IDENTITY;
    matrix[0] = value.x;
    matrix[5] = value.y;
    matrix[10] = value.z;
    matrix
}

fn mesh_rotation(axis: crate::arc::math::Vec3, degrees: f32) -> [f32; 16] {
    let axis = *axis.cpy().nor();
    let (sin, cos) = degrees.to_radians().sin_cos();
    let one_minus_cos = 1.0 - cos;
    let mut matrix = crate::graphics::g3d::camera::IDENTITY;
    matrix[0] = cos + axis.x * axis.x * one_minus_cos;
    matrix[1] = axis.y * axis.x * one_minus_cos + axis.z * sin;
    matrix[2] = axis.z * axis.x * one_minus_cos - axis.y * sin;
    matrix[4] = axis.x * axis.y * one_minus_cos - axis.z * sin;
    matrix[5] = cos + axis.y * axis.y * one_minus_cos;
    matrix[6] = axis.z * axis.y * one_minus_cos + axis.x * sin;
    matrix[8] = axis.x * axis.z * one_minus_cos + axis.y * sin;
    matrix[9] = axis.y * axis.z * one_minus_cos - axis.x * sin;
    matrix[10] = cos + axis.z * axis.z * one_minus_cos;
    matrix
}

fn parse_cloud_specs(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<Vec<crate::type_::planet::PlanetCloudSpec>, String> {
    parse_cloud_specs_transformed(value, crate::graphics::g3d::camera::IDENTITY, registry)
}

/// Cloud providers use the same deferred parse/catch shape as surface meshes,
/// except a failed cloud mesh contributes no cloud geometry.
fn parse_cloud_mesh_loader(
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<Vec<crate::type_::planet::PlanetCloudSpec>, String> {
    if !matches!(value, Jval::Object(_) | Jval::Array(_)) {
        return Err("Meshes must be objects".into());
    }
    Ok(parse_cloud_specs(value, registry).unwrap_or_else(|error| {
        eprintln!("Error loading planet cloud mesh: {error}");
        Vec::new()
    }))
}

fn parse_cloud_specs_transformed(
    value: &Jval,
    transform: [f32; 16],
    registry: &ContentRegistry,
) -> Result<Vec<crate::type_::planet::PlanetCloudSpec>, String> {
    use crate::graphics::g3d::camera::{multiply, IDENTITY};
    match value {
        Jval::Array(values) => values
            .iter()
            .map(|value| parse_cloud_specs_transformed(value, transform, registry))
            .collect::<Result<Vec<_>, _>>()
            .map(|meshes| meshes.into_iter().flatten().collect()),
        Jval::Object(fields) => {
            let kind = capitalize_mesh_type(field_string(fields, "type", "HexSkyMesh")?);
            match kind.as_str() {
                "HexSkyMesh" => {
                    let mesh_color = fields
                        .iter()
                        .find(|(field, _)| field == "color")
                        .map(|(_, value)| color(value, "ffffffff"))
                        .transpose()?
                        .unwrap_or(Color::WHITE);
                    Ok(vec![crate::type_::planet::PlanetCloudSpec::Sky(
                        crate::type_::planet::CloudMeshSpec {
                            seed: field_i32(fields, "seed", 0)?,
                            speed: field_f32(fields, "speed", 0.0)?,
                            radius: field_f32(fields, "radius", 1.0)?,
                            divisions: field_i32(fields, "divisions", 3)?,
                            color: mesh_color,
                            octaves: field_i32(fields, "octaves", 1)?,
                            persistence: field_f32(fields, "persistence", 0.5)?,
                            scale: field_f32(fields, "scale", 1.0)?,
                        threshold: field_f32(fields, "thresh", 0.5)?,
                            transform,
                        },
                    )])
                }
                "MultiMesh" => {
                    let meshes = fields
                        .iter()
                        .find(|(field, _)| field == "meshes")
                        .map(|(_, value)| value)
                        .ok_or("MultiMesh requires meshes")?;
                    parse_cloud_specs_transformed(meshes, transform, registry)
                }
                "MatMesh" => {
                    let mesh = fields
                        .iter()
                        .find(|(field, _)| field == "mesh")
                        .map(|(_, value)| value)
                        .ok_or("MatMesh requires mesh")?;
                    let matrix = fields
                        .iter()
                        .find(|(field, _)| field == "mat")
                        .map(|(_, value)| parse_mat3d(value))
                        .transpose()?
                        .unwrap_or(IDENTITY);
                    parse_cloud_specs_transformed(mesh, multiply(&transform, &matrix), registry)
                }
                "NoiseMesh" | "SunMesh" => Ok(vec![crate::type_::planet::PlanetCloudSpec::Mesh {
                    factory: Box::new(parse_mesh_spec(value, registry)?),
                    transform,
                }]),
                other => Err(format!("Unsupported cloud mesh type: {other}")),
            }
        }
        _ => Err("Cloud mesh must be an object or array".into()),
    }
}

fn parse_rule_setter(value: Jval) -> Result<RuleSetter, String> {
    let value = value.into_serde();
    if !value.is_object() {
        return Err("Rules must be an object!".into());
    }
    Ok(RuleSetter(Arc::new(move |rules, registry| {
        // The Java Planet/Sector rules closures catch malformed rule fields,
        // log them, and continue the campaign load. Match that behavior while
        // reading directly into the live Rule object so successful fields
        // before the bad field keep their ordinary JsonIO semantics.
        if let Err(error) = rules.read_json_fields(&value, registry) {
            eprintln!("Error reading campaign rules: {error}");
        }
        Ok(())
    })))
}

fn parse_campaign_rules(value: Jval) -> Result<crate::game::CampaignRules, String> {
    serde_json::from_value(value.into_serde())
        .map_err(|error| format!("Planet campaign rules: {error}"))
}

fn parse_music_names(value: Jval) -> Result<Option<Vec<String>>, String> {
    match value {
        Jval::Null => Ok(None),
        Jval::Array(values) => values
            .into_iter()
            .map(|value| match value {
                Jval::String(name) => Ok(name),
                _ => Err("Planet music entries must be strings".into()),
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        _ => Err("Planet music must be an array or null".into()),
    }
}

fn read_unit_waves(
    unit: crate::ContentId,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<Vec<crate::game::SpawnGroup>, String> {
    let Jval::Array(values) = value else {
        return Err("Unit waves must be an array".into());
    };
    values
        .iter()
        .map(|value| {
            let Jval::Object(mut fields) = value.clone() else {
                return Err("SpawnGroup must be an object".into());
            };
            // SpawnGroup.read delegates the stack to the calling Json instance:
            // mod content accepts shorthand and current-mod item references.
            let items = take_value(&mut fields, "items")
                .map(|stack| super::patch_fields::item_stack(&stack, registry))
                .transpose()?;
            let mut group = crate::game::SpawnGroup::from_json(
                &Jval::Object(fields).into_serde(),
                registry,
            )?;
            group.unit_type = unit;
            group.items = items;
            Ok(group)
        })
        .collect()
}

fn parse_schematic(
    value: &Jval,
    loadouts: &crate::content::Loadouts,
    file_tree: Option<&crate::core::FileTree>,
    world: &World,
    registry: &ContentRegistry,
) -> Result<crate::game::SchematicHandle, String> {
    use crate::game::{SchematicBlockKind, Schematics};
    use std::{cell::RefCell, rc::Rc};

    let name = string(value)?;
    match name.as_str() {
        "basicShard" => return Ok(Rc::clone(&loadouts.basic_shard)),
        "basicFoundation" => return Ok(Rc::clone(&loadouts.basic_foundation)),
        "basicNucleus" => return Ok(Rc::clone(&loadouts.basic_nucleus)),
        "basicBastion" => return Ok(Rc::clone(&loadouts.basic_bastion)),
        _ => {}
    }
    let kind = |block: &crate::ctype::ContentRef| SchematicBlockKind::for_block(world.resolve_block(block));
    let building = |position| world.build_at(position).map(crate::world::Building::object_ref);
    let schematic = if name.starts_with("bXNjaA") {
        Schematics::read_base64(&name, registry, &world.blocks, kind, &building)
    } else if DataAsset::valid_path(&name) {
        let path = file_tree
            .ok_or("Mod schematics require a file tree")?
            .get(&format!("schematics/{name}.msch"));
        Schematics::read_file(&path, registry, &world.blocks, kind, &building)
    } else {
        return Err(format!("Invalid schematic name: {name}"));
    }
    .map_err(|error| error.to_string())?;
    Ok(Rc::new(RefCell::new(schematic)))
}

fn parse_planet_generator(
    value: &Jval,
) -> Result<Option<crate::type_::PlanetGeneratorKind>, String> {
    match value {
        Jval::Null => Ok(None),
        Jval::Object(fields) => Ok(Some(crate::type_::PlanetGeneratorKind::Asteroid {
            base_seed: field_i32(fields, "baseSeed", 0)?,
            seed: field_i32(fields, "seed", 0)?,
            min: field_i32(fields, "min", 20)?,
            max: field_i32(fields, "max", 30)?,
            octaves: field_i32(fields, "octaves", 2)?,
            foct: field_i32(fields, "foct", 3)?,
            rad_min: field_f32(fields, "radMin", 12.0)?,
            rad_max: field_f32(fields, "radMax", 60.0)?,
            persistence: field_f32(fields, "persistence", 0.4)?,
            scale: field_f32(fields, "scale", 30.0)?,
            mag: field_f32(fields, "mag", 0.46)?,
            thresh: field_f32(fields, "thresh", 1.0)?,
            fmag: field_f32(fields, "fmag", 0.5)?,
            fscl: field_f32(fields, "fscl", 50.0)?,
            fper: field_f32(fields, "fper", 0.6)?,
            stone_chance: field_f32(fields, "stoneChance", 0.0)?,
            thorium_scl: field_f32(fields, "thoriumScl", 1.0)?,
            copper_scale: field_f32(fields, "copperScale", 1.0)?,
            lead_scale: field_f32(fields, "leadScale", 1.0)?,
            graphite_scale: field_f32(fields, "graphiteScale", 1.0)?,
            beryllium_scale: field_f32(fields, "berylliumScale", 1.0)?,
            carbon_chance: field_f32(fields, "carbonChance", 0.0)?,
            ice_chance: field_f32(fields, "iceChance", 0.0)?,
            beryl_chance: field_f32(fields, "berylChance", 0.0)?,
            ferric_chance: field_f32(fields, "ferricChance", 1.0)?,
        })),
        _ => Err("Planet generator must be an object or null".into()),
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
    match key.content_type {
        ContentType::Unit => {
            let units = units.ok_or("Missing unit owner")?;
            Ok(&mut units.canonical_unit_type_mut(key.id)?.unlockable)
        }
        ContentType::Weather | ContentType::Team => Err(format!(
            "{} metadata is owned by ContentRegistry",
            key.content_type
        )),
        ContentType::Item => Ok(&mut world.items[key.id as usize].unlockable),
        ContentType::Liquid => Ok(&mut world.liquids[key.id as usize].unlockable),
        ContentType::Status => Ok(&mut units.ok_or("Missing status owner")?.status_effects
            [key.id as usize]
            .unlockable),
        _ => Err(format!(
            "{} content metadata owner has not been ported",
            key.content_type
        )),
    }
}

pub(crate) fn read_field(
    field: Field<'_>,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    match (field, value) {
        (Field::Object(object), Jval::Object(children)) => {
            ContentParser::read_fields(object, children, registry, warnings)
        }
        (Field::Color(color), Jval::Object(children)) => {
            ContentParser::read_fields(color, children, registry, warnings)
        }
        (field @ (Field::ContentVec(..) | Field::Engines(_)), value) => match sequence_add(value) {
            Some(add) => field.append(add, registry),
            None => field.assign(value, registry),
        },
        (field, value) => super::block_content_fields::assign_declared(field, value, registry, warnings),
    }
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
        ContentType::Weather => {
            return Err(format!(
                "Weather '{}' requires registry owner access",
                key.id
            ))
        }
        ContentType::Team => {
            return Err(format!(
                "TeamEntry '{}' requires registry owner access",
                key.id
            ))
        }
        _ => return Err("Content constructor did not produce a supported typed definition".into()),
    })
}

#[cfg(test)]
pub(crate) fn initialize(
    world: &mut World,
    mut units: Option<&mut UnitWorld>,
    target: &PatchTarget,
    registry: &mut ContentRegistry,
    combat: Option<&CombatWorld>,
) -> Result<(), String> {
    initialize_init(world, units.as_deref_mut(), target, registry, combat)?;
    initialize_post(world, units, target, registry)
}

pub(crate) fn initialize_post(
    world: &mut World,
    units: Option<&mut UnitWorld>,
    target: &PatchTarget,
    registry: &ContentRegistry,
) -> Result<(), String> {
    match target {
        PatchTarget::Block(reference) => {
            super::block_content::post_init(world, reference, units)?;
        }
        PatchTarget::Other(key) if key.content_type == ContentType::Unit => units
            .ok_or("Missing unit owner")?
            .canonical_unit_type_mut(key.id)?
            .post_init(),
        PatchTarget::Other(key) if key.content_type == ContentType::Weather => registry
            .with_weather_mut(key.id, |weather| weather.unlockable.post_init())
            .ok_or("Missing weather owner")?,
        PatchTarget::Other(key) if key.content_type == ContentType::Team => registry
            .with_team_entry_mut(key.id, |entry| entry.unlockable.post_init())
            .ok_or("Missing team entry owner")?,
        _ => unlockable_mut(world, units, target)?.post_init(),
    }
    Ok(())
}

pub(crate) fn initialize_init(
    world: &mut World,
    units: Option<&mut UnitWorld>,
    target: &PatchTarget,
    registry: &mut ContentRegistry,
    combat: Option<&CombatWorld>,
) -> Result<(), String> {
    let key = match target {
        PatchTarget::Block(reference) => {
            return super::block_content::initialize(world, reference, units, registry, combat);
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
        // UnitType.init runs after bullet registration in the progression or
        // patch pass. It determines leg/naval movement before caching path types.
        ContentType::Unit => {}
        // Planet and SectorPreset initialization is performed by the canonical
        // campaign progression pass after all mod fields and research links
        // have been resolved. Their constructor-time sector ownership is
        // already established by declare_campaign_named.
        ContentType::Planet | ContentType::Sector | ContentType::Weather | ContentType::Team => {}
        _ => return Err("Unimplemented initialization for this content type".into()),
    }
    Ok(())
}
