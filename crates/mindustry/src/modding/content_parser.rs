// Source: core/src/mindustry/mod/ContentParser.java
//! The data-asset parser declares real content before deferred field reads, so
//! forward references resolve against the same canonical registry as gameplay.
use super::{
    data::{AssetRef, ContentAsset},
    data_patcher::PatchTarget,
    patch_fields::{Field, PatchObject, string},
};
use crate::{
    arc::graphics::Color,
    content::ContentRegistry,
    core::World,
    ctype::{ContentKey, ContentType, ModOrigin, UnlockableContent},
    entities::{UnitWorld, WeatherWorld},
    io::json_reader::{Jval, parse_hjson_document},
    type_::{CellLiquid, Item, Liquid, StatusEffect},
};
use std::path::Path;

pub(super) mod unit_content;
pub(super) mod weather_content;

pub struct PendingContent {
    pub key: ContentKey,
    pub target: PatchTarget,
    pub asset_index: usize,
    pub fields: Vec<(String, Jval)>,
    pub warnings: Vec<String>,
}

pub struct ContentParser;
impl ContentParser {
    pub fn read_effect(
        value: &Jval,
        effects: &mut crate::entities::effect::EffectSystem,
        sounds: &super::declared_assets::EffectSoundContext<'_>,
        warnings: &mut Vec<String>,
        allow_class_resolution: bool,
    ) -> Result<String, String> {
        super::effect_content::read(value, effects, sounds, warnings, allow_class_resolution)
    }

    pub fn declare(
        reference: &AssetRef,
        asset_index: usize,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        registry: &mut ContentRegistry,
    ) -> Result<PendingContent, String> {
        let mut asset = reference.content_mut();
        let name = format!("dp-{}", asset.base.name);
        Self::declare_named(
            &mut asset,
            Some(reference),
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
        asset_reference: Option<&AssetRef>,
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
            .find(|(key, _)| key == "type" && asset.content_type != ContentType::Unit)
            .map(|(_, value)| string(value))
            .transpose()?;
        let mut warnings = Vec::new();
        match asset.content_type {
            ContentType::Block => {
                let allow_patching = matches!(&origin, ModOrigin::Mod { .. });
                let class = super::block_content::resolve_class(class.as_deref(), allow_patching, &mut warnings)?;
                let id = registry.register(ContentType::Block, name).map_err(|error| error.to_string())?;
                let reference = super::block_content::install(world, class, id, name, registry);
                registry.bind_block(reference.clone());
                asset.content = Some(PatchTarget::Block(reference.clone()));
                metadata(&mut world.resolve_block_mut(&reference).content, asset, asset_reference, origin, &mut fields)?;
                fields.retain(|(name, _)| name != "type");
            }
            ContentType::Item => {
                let id = registry
                    .register(ContentType::Item, name)
                    .map_err(|error| error.to_string())?;
                let mut value = Item::new(id, name, Color::BLACK);
                let reference = world.items.declare(value);
                registry.bind_item(reference.clone());
                asset.content = Some(PatchTarget::Item(reference.clone()));
                metadata(&mut world.items.resolve_mut(&reference).unlockable, asset, asset_reference, origin, &mut fields)?;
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
                let value = Liquid::new(id, name, Color::BLACK, registry.status_builtin_reference(crate::content::StatusEffects::NONE));
                let reference = world.liquids.declare(value);
                registry.bind_liquid(reference.clone());
                asset.content = Some(PatchTarget::Liquid(reference.clone()));
                let value = world.liquids.resolve_mut(&reference);
                if cell { value.cell = Some(CellLiquid::default()); }
                metadata(&mut value.unlockable, asset, asset_reference, origin, &mut fields)?;
                fields.retain(|(key, _)| key != "type");
            }
            ContentType::Unit => {
                let units = units.ok_or("New UnitType requires the canonical UnitWorld")?;
                let reference = unit_content::declare(
                    name, &mut fields, units, registry,
                    matches!(&origin, ModOrigin::Mod { .. }), &mut warnings,
                )?;
                asset.content = Some(PatchTarget::Unit(reference.clone()));
                metadata(&mut units.resolve_unit_type_mut(&reference).unlockable, asset, asset_reference, origin, &mut fields)?;
            }
            ContentType::Team => {
                let team = read_team_field(&mut fields)?;
                let id = registry.register(ContentType::Team, name).map_err(|error| error.to_string())?;
                let mut entry = crate::type_::TeamEntry::new(id, name, team);
                metadata(&mut entry.unlockable, asset, asset_reference, origin, &mut fields)?;
                let reference = world.team_entries.declare(entry);
                registry.bind_team_entry(reference.clone());
                asset.content = Some(PatchTarget::TeamEntry(reference));
            }
            ContentType::Status => {
                let units = units.ok_or("New StatusEffect requires the canonical UnitWorld")?;
                let id = registry
                    .register(ContentType::Status, name)
                    .map_err(|error| error.to_string())?;
                let mut value = StatusEffect::new(id, name);
                let reference = units.status_effects.declare(value);
                registry.bind_status(reference.clone());
                asset.content = Some(PatchTarget::Status(reference.clone()));
                metadata(&mut units.status_effects.resolve_mut(&reference).unlockable, asset, asset_reference, origin, &mut fields)?;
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
        weather: &mut WeatherWorld,
        registry: &mut ContentRegistry,
    ) -> Result<PendingContent, String> {
        let name = file.file_stem().unwrap().to_string_lossy();
        let full_name = format!("{}-{name}", loaded.name);
        let mut asset = ContentAsset::new(&file.to_string_lossy(), content_type, json);
        let Jval::Object(declaration_fields) = parse_hjson_document(&asset.data).map_err(|error| error.to_string())? else {
            return Err("Content must be a JSON object".into());
        };
        let explicit_block_type = content_type == ContentType::Block && declaration_fields.iter().any(|(name, _)| name == "type");
        let existing = registry.id(content_type, &name).or_else(|| registry.id(content_type, &full_name));
        if let Some(id) = existing.filter(|_| !explicit_block_type) {
            let Jval::Object(mut fields) =
                parse_hjson_document(&asset.data).map_err(|error| error.to_string())?
            else {
                return Err("Content must be a JSON object".into());
            };
            if content_type == ContentType::Team {
                // The source validates/removes team before locate(), even for patches;
                // an existing TeamEntry retains its original final Team.
                read_team_field(&mut fields)?;
            }
            let key = ContentKey { content_type, id };
            let target = match content_type {
                ContentType::Item => PatchTarget::Item(registry.item_reference(id)),
                ContentType::Liquid => PatchTarget::Liquid(registry.liquid_reference(id)),
                ContentType::Status => PatchTarget::Status(registry.status_reference(id)),
                ContentType::Block => PatchTarget::Block(registry.block_reference(id)),
                ContentType::Weather => PatchTarget::Weather(registry.weather_reference(id)),
                ContentType::Team => PatchTarget::TeamEntry(registry.team_entry_reference(id)),
                ContentType::Unit => PatchTarget::Unit(registry.unit_reference(id)),
                _ => PatchTarget::Other(key),
            };
            let value = mod_unlockable_mut(world, units, weather, &target)?;
            // Replacements preserve the definition's original mod ownership.
            value.minfo.source_file = Some(file.to_owned());
            read_metadata(value, &mut fields)?;
            return Ok(PendingContent {
                key,
                target,
                asset_index: 0,
                fields,
                warnings: Vec::new(),
            });
        }
        let origin = ModOrigin::Mod {
            name: loaded.name.clone(),
            display_name: loaded.meta.display_name.clone().unwrap(),
        };
        if content_type == ContentType::Weather {
            let mut fields = declaration_fields;
            for (name, value) in &fields {
                if name == "name" || name == "description" { string(value)?; }
            }
            let mut warnings = Vec::new();
            let reference = weather_content::declare(
                &full_name, &mut fields, weather, registry, &mut warnings,
            )?;
            metadata(
                &mut weather.definition_mut(&reference).unlockable,
                &asset,
                None,
                origin,
                &mut fields,
            )?;
            return Ok(PendingContent {
                key: reference.key(),
                target: PatchTarget::Weather(reference),
                asset_index: 0,
                fields,
                warnings,
            });
        }
        let mut pending = Self::declare_named(
            &mut asset,
            None,
            0,
            &full_name,
            origin,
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
        weather: &mut WeatherWorld,
        registry: &mut ContentRegistry,
        bundle: Option<&mut crate::ui::Bundle>,
    ) -> Result<PendingContent, String> {
        let Some(bundle) = bundle else {
            return Self::declare_mod(loaded, file, content_type, json, world, units, weather, registry);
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
        if content_type == ContentType::Team { required_team(&fields)?; }
        let existing_target = existing.map(|id| registry.value(ContentKey { content_type, id }));
        for field in ["name", "description"] {
            if let Some((_, value)) = fields.iter().find(|(key, _)| key == field) {
                let key = format!("{prefix}{field}");
                if bundle.get(&key).is_none() {
                    let text = string(value)?;
                    put_base_bundle(bundle, key, text.clone());
                    // readBundle updates the located object only when it inserts
                    // a missing bundle key, even when Block's explicit type will
                    // subsequently construct a different mod-prefixed object.
                    if let Some(target) = &existing_target {
                        let content = mod_unlockable_mut(world, units.as_deref_mut(), weather, target)?;
                        if field == "name" { content.localized_name = text; }
                        else { content.description = Some(text); }
                    }
                }
            }
        }
        // readBundle consumes these properties for every content type. An
        // existing localization must neither be overwritten nor parsed again.
        fields.retain(|(key, _)| key != "name" && key != "description");
        let json = Jval::Object(fields).to_plain();
        let pending = Self::declare_mod(
            loaded,
            file,
            content_type,
            json,
            world,
            units.as_deref_mut(),
            weather,
            registry,
        )?;
        // Only newly constructed objects read constructor localization. Existing
        // objects retain metadata assigned by earlier mods/deferred field reads.
        if existing_target.as_ref() != Some(&pending.target) {
            let value = mod_unlockable_mut(world, units, weather, &pending.target)?;
            let localized_prefix = format!("{content_type}.{}.", value.name);
            if let Some(name) = bundle.get(&format!("{localized_prefix}name")) {
                value.localized_name = name.into();
            }
            value.description = bundle.get(&format!("{localized_prefix}description")).map(str::to_owned);
            value.details = bundle.get(&format!("{localized_prefix}details")).map(str::to_owned);
            value.credit = bundle.get(&format!("{localized_prefix}credit")).map(str::to_owned);
        }
        Ok(pending)
    }

    pub fn finish_mod_content(
        pending: &PendingContent,
        mod_name: &str,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        waves: &mut crate::game::Waves,
        changed_factories: &mut std::collections::HashSet<crate::ctype::ContentRef>,
        registry: &mut ContentRegistry,
        assets: &mut super::declared_assets::DeclaredReadAssets<'_>,
    ) -> Result<Vec<String>, String> {
        registry.set_current_mod(Some(mod_name.into()));
        let result = match &pending.target {
            PatchTarget::Unit(reference) => match units {
                Some(units) => unit_content::read_mod_fields(
                    world, reference, &pending.fields, units, registry, assets, waves, changed_factories,
                ),
                None => Err("Missing unit owner".into()),
            },
            _ => Self::read_definition_fields(world, units, &pending.target, &pending.fields, registry, assets),
        };
        registry.set_current_mod(None);
        result
    }

    pub(crate) fn read_definition_fields(
        world: &mut World,
        units: Option<&mut UnitWorld>,
        target: &PatchTarget,
        fields: &[(String, Jval)],
        registry: &mut ContentRegistry,
        assets: &mut super::declared_assets::DeclaredReadAssets<'_>,
    ) -> Result<Vec<String>, String> {
        match target {
            PatchTarget::Block(reference) => {
                let block = world.resolve_block(reference);
                let status = if block.is_floor() && block.is_patch_content() {
                    let file = block.minfo.source_file.clone().unwrap();
                    Some((units, weather_content::ReadSource::Map(file)))
                } else {
                    None
                };
                super::block_content_fields::read_fields(world, reference, fields, registry, assets, status)
            }
            PatchTarget::Unit(reference) => {
                let units = units.ok_or("Missing unit owner")?;
                unit_content::read_fields(units.resolve_unit_type_mut(reference), fields, registry, assets)
            }
            PatchTarget::TeamEntry(reference) => {
                let mut warnings = Vec::new();
                Self::read_fields(world.team_entries.resolve_mut(reference), fields, registry, assets, &mut warnings)?;
                Ok(warnings)
            }
            target => {
                let mut warnings = Vec::new();
                Self::read_fields(definition_mut(world, units, target)?, fields, registry, assets, &mut warnings)?;
                Ok(warnings)
            }
        }
    }

    pub(crate) fn read_fields(
        object: &mut dyn PatchObject,
        fields: &[(String, Jval)],
        registry: &ContentRegistry,
        assets: &mut super::declared_assets::DeclaredReadAssets<'_>,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        for (name, value) in fields {
            let mut field = Field::Object(object);
            for segment in name.replace(' ', "_").split('.') {
                field = field.child(segment, registry)?;
            }
            read_field(field, value, registry, assets, warnings)?;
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

fn metadata(
    value: &mut UnlockableContent,
    asset: &ContentAsset,
    asset_reference: Option<&AssetRef>,
    origin: ModOrigin,
    fields: &mut Vec<(String, Jval)>,
) -> Result<(), String> {
    value.minfo.origin = Some(origin);
    value.minfo.source_file = Some(asset.base.path.clone().into());
    value.minfo.asset = asset_reference.cloned();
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

/// Mod parsing borrows the actual weather owner; data-patch owner APIs stay separate.
pub(crate) fn mod_unlockable_mut<'a>(
    world: &'a mut World,
    units: Option<&'a mut UnitWorld>,
    weather: &'a mut WeatherWorld,
    target: &PatchTarget,
) -> Result<&'a mut UnlockableContent, String> {
    match target {
        PatchTarget::Weather(reference) => Ok(&mut weather.definition_mut(reference).unlockable),
        _ => unlockable_mut(world, units, target),
    }
}

pub(crate) fn unlockable_mut<'a>(
    world: &'a mut World,
    units: Option<&'a mut UnitWorld>,
    target: &PatchTarget,
) -> Result<&'a mut UnlockableContent, String> {
    let key = match target {
        PatchTarget::Item(reference) => return Ok(&mut world.items.resolve_mut(reference).unlockable),
        PatchTarget::Liquid(reference) => return Ok(&mut world.liquids.resolve_mut(reference).unlockable),
        PatchTarget::Status(reference) => return Ok(&mut units.ok_or("Missing status owner")?.status_effects.resolve_mut(reference).unlockable),
        PatchTarget::Block(reference) => return Ok(&mut world.resolve_block_mut(reference).content),
        PatchTarget::Unit(reference) => return Ok(&mut units.ok_or("Missing unit owner")?.resolve_unit_type_mut(reference).unlockable),
        PatchTarget::TeamEntry(reference) => return Ok(&mut world.team_entries.resolve_mut(reference).unlockable),
        target => target.key(),
    };
    Err(format!("{} content metadata owner has not been ported", key.content_type))
}

pub(crate) fn read_field(
    field: Field<'_>, value: &Jval, registry: &ContentRegistry,
    assets: &mut super::declared_assets::DeclaredReadAssets<'_>, warnings: &mut Vec<String>,
) -> Result<(), String> {
    if field.nested() && !matches!(field, Field::Attributes(_)) {
        if let Jval::Object(children) = value {
            match field {
                Field::Object(object) => return ContentParser::read_fields(object, children, registry, assets, warnings),
                Field::Color(color) => return ContentParser::read_fields(color, children, registry, assets, warnings),
                field => return assets.assign(field, value, registry, warnings),
            }
        }
    }
    assets.assign(field, value, registry, warnings)
}

pub(crate) fn definition_mut<'a>(
    world: &'a mut World,
    units: Option<&'a mut UnitWorld>,
    target: &PatchTarget,
) -> Result<&'a mut dyn PatchObject, String> {
    Ok(match target {
        PatchTarget::Item(reference) => world.items.resolve_mut(reference),
        PatchTarget::Liquid(reference) => world.liquids.resolve_mut(reference),
        PatchTarget::Status(reference) => units.ok_or("Missing status owner")?.status_effects.resolve_mut(reference),
        _ => return Err("Content constructor did not produce a supported typed definition".into()),
    })
}

pub(crate) fn initialize_post(
    world: &mut World,
    units: Option<&mut UnitWorld>,
    target: &PatchTarget,
    block_post_init: &mut super::data_patcher::BlockPostInit<'_>,
    planets: &mut crate::content::Planets,
) -> Result<(), String> {
    match target {
        PatchTarget::Block(reference) => {
            let block = world.blocks.resolve_mut(reference);
            block_post_init(block, &world.items, planets);
            if let Some(crate::world::blocks::distribution::runtime::LogisticsBlock::Core(core)) =
                world.logistics.definition(reference).as_deref()
            {
                core.post_init(block, units.ok_or("Missing unit owner")?);
            }
        }
        PatchTarget::Unit(reference) => {
            units.ok_or("Missing unit owner")?.resolve_unit_type_mut(reference).post_init();
        }
        _ => unlockable_mut(world, units, target)?.post_init(),
    }
    Ok(())
}

pub(crate) fn initialize_init(
    world: &mut World,
    units: Option<&mut UnitWorld>,
    bullets: Option<&[crate::entities::bullet::BulletDefinition]>,
    target: &PatchTarget,
    registry: &mut ContentRegistry,
) -> Result<(), String> {
    let key = match target {
        PatchTarget::Block(reference) => {
            use crate::world::blocks::defense::runtime::DefenseBlock;
            if let Some(DefenseBlock::BuildTurret(config)) = world.defense.blocks
                .get(&reference.object_id()).map(|definition| definition.borrow_mut()).as_deref_mut()
            {
                let units = units.ok_or("BuildTurret requires the canonical UnitWorld")?;
                let block = world.blocks.resolve_mut(reference);
                config.base.init(block);
                block.initialize_content(&world.items, &world.liquids, false);
                if let Some(unit) = &config.unit_type {
                    // Blocks::load_turrets already bound the built-in tower's unit.
                    if config.elevation < 0.0 { config.elevation = block.size as f32 / 2.0; }
                    config.after_patch(units.resolve_unit_type_mut(unit));
                } else {
                    // BuildTurret.init runs after declarations and before the UnitType init pass.
                    let id = registry.register(ContentType::Unit, &format!("turret-unit-{}", block.name))
                        .map_err(|error| error.to_string())?;
                    let unit = config.init_after_block(block, id);
                    registry.bind_unit(units.unit_types.declare(unit));
                    units.content_unit_count = registry.count(ContentType::Unit);
                }
                return Ok(());
            }
            return super::block_content_init::initialize(world, reference, bullets);
        }
        PatchTarget::Unit(reference) => reference.key(),
        PatchTarget::TeamEntry(_) => return Ok(()),
        target => target.key(),
    };
    match key.content_type {
        ContentType::Item => {},
        ContentType::Liquid => {
            let PatchTarget::Liquid(reference) = target else { unreachable!() };
            world.liquids.resolve_mut(reference).init();
        }
        ContentType::Status => {
            let PatchTarget::Status(reference) = target else { unreachable!() };
            let effects = &mut units.ok_or("Missing status owner")?.status_effects;
            let opposites: Vec<_> = effects.resolve(reference).opposites.iter().cloned().collect();
            let affinities: Vec<_> = effects.resolve(reference).affinities.iter().cloned().collect();
            for other in opposites {
                effects.resolve_mut(reference).trans(other.clone(), crate::type_::StatusTransition::Opposite);
                effects.resolve_mut(&other).opposites.insert(reference.clone());
                effects.resolve_mut(&other).trans(reference.clone(), crate::type_::StatusTransition::Opposite);
            }
            for other in affinities {
                effects.resolve_mut(&other).affinities.insert(reference.clone());
                effects.resolve_mut(reference).trans(other, crate::type_::StatusTransition::Damage {
                    amount: crate::type_::StatusDamage::Transition, piercing: true, wave_trigger: None,
                });
            }
        }
        _ => return Err("Unimplemented initialization for this content type".into()),
    }
    Ok(())
}

// ContentParser's Team class parser validates before reserving a content ordinal.
fn read_team_field(fields: &mut Vec<(String, Jval)>) -> Result<crate::TeamId, String> {
    let index = fields.iter().position(|(name, _)| name == "team").ok_or("Team field missing.")?;
    let team = required_team(fields)?;
    fields.remove(index);
    Ok(team)
}
fn required_team(fields: &[(String, Jval)]) -> Result<crate::TeamId, String> {
    let value = &fields.iter().find(|(name, _)| name == "team").ok_or("Team field missing.")?.1;
    super::patch_fields::parse_team(value)
}
