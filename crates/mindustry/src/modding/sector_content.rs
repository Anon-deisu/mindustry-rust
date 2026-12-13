// Source: core/src/mindustry/mod/ContentParser.java (sector, readBundle)
use super::{
    content_parser::{ContentParser, PendingContent},
    data_patcher::PatchTarget,
    declared_assets::DeclaredReadAssets,
    mods::LoadedMod,
    patch_fields::{Field, PatchObject, integer, string, unlockable_field},
    planet_content::ModCampaignContent,
};
use crate::{
    content::{ContentRegistry, Planets},
    core::World,
    ctype::{ContentKey, ContentType, ModOrigin, UnlockableContent},
    io::json_reader::{Jval, parse_hjson_document},
    type_::SectorPreset,
    ui::Bundle,
};
use std::path::Path;

pub(crate) fn declare_mod(
    loaded: &LoadedMod,
    file: &Path,
    json: String,
    _world: &mut World,
    registry: &mut ContentRegistry,
    context: &mut ModCampaignContent<'_>,
    mut bundle: Option<&mut Bundle>,
) -> Result<PendingContent, String> {
    let name = file.file_stem().unwrap().to_string_lossy();
    let full_name = format!("{}-{name}", loaded.name);
    let existing = registry.id(ContentType::Sector, &name)
        .or_else(|| registry.id(ContentType::Sector, &full_name));
    let mut fields = match parse_hjson_document(&json).map_err(|error| error.to_string())? {
        Jval::Object(fields) => fields,
        Jval::String(_) => {
            existing.ok_or_else(|| format!("SectorPreset '{name}' not found."))?;
            Vec::new()
        }
        _ => return Err("SectorPreset must be an object or a content reference".into()),
    };

    let entry_name = existing.map_or(full_name.as_str(), |id| {
        registry.name(ContentType::Sector, id).unwrap()
    });
    let localized_name = read_bundle(&mut fields, bundle.as_deref_mut(), entry_name, "name")?;
    let description = read_bundle(&mut fields, bundle.as_deref_mut(), entry_name, "description")?;

    let id = if let Some(id) = existing {
        id
    } else {
        if !matches!(property(&fields, "sector"), Some(Jval::Number(_))) {
            return Err("SectorPresets must have a sector number.".into());
        }
        let id = registry.register(ContentType::Sector, &full_name)
            .map_err(|error| error.to_string())?;
        let mut preset = SectorPreset::new(id, full_name, None);
        if let Some(bundle) = bundle.as_deref() {
            preset.load_services(bundle, None);
        }
        preset.minfo.origin = Some(ModOrigin::Mod {
            name: loaded.name.clone(),
            display_name: loaded.meta.display_name.clone().unwrap(),
        });
        // This is the canonical campaign owner; no second preset store is built.
        context.presets.all.push(preset);
        id
    };
    let preset = &mut context.presets.all[id as usize];
    if let Some(name) = localized_name {
        preset.localized_name = name;
    }
    if let Some(description) = description {
        preset.description = Some(description);
    }
    preset.minfo.source_file = Some(file.to_owned());
    let key = ContentKey { content_type: ContentType::Sector, id };
    Ok(PendingContent {
        key,
        target: PatchTarget::Other(key),
        asset_index: 0,
        fields,
        warnings: Vec::new(),
    })
}

fn property<'a>(fields: &'a [(String, Jval)], name: &str) -> Option<&'a Jval> {
    fields.iter().find(|(key, _)| key == name).map(|(_, value)| value)
}

// readBundle consumes both properties. A localized bundle entry takes priority
// over inline text, including when a later mod patches an existing preset.
fn read_bundle(
    fields: &mut Vec<(String, Jval)>,
    bundle: Option<&mut Bundle>,
    entry_name: &str,
    field: &str,
) -> Result<Option<String>, String> {
    let Some(index) = fields.iter().position(|(key, _)| key == field) else {
        return Ok(None);
    };
    let (_, value) = fields.remove(index);
    let key = format!("sector.{entry_name}.{field}");
    if bundle.as_deref().is_some_and(|bundle| bundle.get(&key).is_some()) {
        return Ok(None);
    }
    let text = string(&value)?;
    if let Some(bundle) = bundle {
        put_base_bundle(bundle, key, text.clone());
    }
    Ok(Some(text))
}

pub(crate) fn metadata<'a>(
    context: &'a mut ModCampaignContent<'_>,
    key: ContentKey,
) -> &'a mut UnlockableContent {
    &mut context.presets.all[key.id as usize].unlockable
}

pub(crate) fn finish_mod(
    pending: &PendingContent,
    mod_name: &str,
    _world: &mut World,
    registry: &mut ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    context: &mut ModCampaignContent<'_>,
) -> Result<Vec<String>, String> {
    registry.set_current_mod(Some(mod_name.into()));
    let result = finish(pending, mod_name, registry, assets, context);
    registry.set_current_mod(None);
    result
}

fn finish(
    pending: &PendingContent,
    mod_name: &str,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    context: &mut ModCampaignContent<'_>,
) -> Result<Vec<String>, String> {
    let preset = &mut context.presets.all[pending.key.id as usize];
    let mut planet = preset.planet.unwrap_or(Planets::SERPULO);
    if let Some(value) = property(&pending.fields, "planet") {
        let name = match value {
            Jval::Null => "serpulo".to_owned(),
            value => string(value)?,
        };
        planet = registry.id(ContentType::Planet, &name)
            .or_else(|| registry.id(ContentType::Planet, &format!("{mod_name}-{name}")))
            .ok_or_else(|| format!("Planet '{name}' not found."))?;
    }
    if let Some(value) = property(&pending.fields, "sector") {
        // Only detach when this preset still owns the previous sector's slot.
        preset.remove_content(&mut context.planets.all);
        let requested = match value {
            Jval::Null => 0,
            value => integer(value)?,
        };
        let count = context.planets.all[planet as usize].sectors.len() as i32;
        let sector = requested.checked_rem(count)
            .ok_or("Cannot assign a preset to an empty planet.")?;
        if sector < -1 {
            return Err(format!("Sector index {sector} is out of bounds for a planet with {count} sectors."));
        }
        preset.initialize_from_file_tree(
            &mut context.planets.all, planet, sector, context.tree, context.build,
        ).map_err(|error| error.to_string())?;
    }
    // The source replaces the default winWave consumer, it does not compose it.
    if let Some(value) = property(&pending.fields, "rules") {
        if !matches!(value, Jval::Object(_)) {
            return Err("Rules must be an object!".into());
        }
        preset.rules_json = Some(value.clone().into_serde());
    }
    let mut warnings = Vec::new();
    for field in &pending.fields {
        if !matches!(field.0.as_str(), "sector" | "planet" | "rules") {
            ContentParser::read_fields(
                preset, std::slice::from_ref(field), registry, assets, &mut warnings,
            )?;
        }
    }
    Ok(warnings)
}

impl PatchObject for SectorPreset {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "captureWave" => Field::I32(&mut self.capture_wave),
            "difficulty" => Field::F32(&mut self.difficulty),
            "startWaveTimeMultiplier" => Field::F32(&mut self.start_wave_time_multiplier),
            "addStartingItems" => Field::Bool(&mut self.add_starting_items),
            "noLighting" => Field::Bool(&mut self.no_lighting),
            "isLastSector" => Field::Bool(&mut self.is_last_sector),
            "requireUnlock" => Field::Bool(&mut self.require_unlock),
            "showHidden" => Field::Bool(&mut self.show_hidden),
            "showSectorLandInfo" => Field::Bool(&mut self.show_sector_land_info),
            "overrideLaunchDefaults" => Field::Bool(&mut self.override_launch_defaults),
            "allowLaunchSchematics" => Field::Bool(&mut self.allow_launch_schematics),
            "allowLaunchLoadout" => Field::Bool(&mut self.allow_launch_loadout),
            "attackAfterWaves" => Field::Bool(&mut self.attack_after_waves),
            "originalPosition" => Field::I32(&mut self.original_position),
            "outline" => Field::Bool(&mut self.outline),
            "outlineRadius" => Field::I32(&mut self.outline_radius),
            "outlineColor" => Field::Color(&mut self.outline_color),
            "fileName" => Field::OptionalText(&mut self.file_name),
            "planet" => Field::OptionalContent(&mut self.planet, ContentType::Planet),
            name => return unlockable_field(&mut self.unlockable, name),
        })
    }
}

fn put_base_bundle(bundle: &mut Bundle, key: String, value: String) {
    if let Some(parent) = bundle.parent_mut() {
        put_base_bundle(parent, key, value);
    } else {
        bundle.put(key, value);
    }
}
