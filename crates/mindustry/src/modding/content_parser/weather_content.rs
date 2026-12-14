// Source: core/src/mindustry/mod/ContentParser.java (Weather parser)
// Source: core/src/mindustry/type/Weather.java and type/weather/{ParticleWeather,RainWeather}.java
// Source: core/src/mindustry/type/weather/MagneticStorm.java and SolarFlare.java
use super::PendingContent;
use crate::{
    content::ContentRegistry,
    ctype::{ContentRef, ContentType, ContentValue, ModOrigin},
    entities::{UnitWorld, WeatherWorld},
    io::json_reader::{Jval, parse_hjson_document},
    modding::{
        block_class_map::CLASSES,
        content_research::PendingResearch,
        data::AssetRef,
        declared_assets::DeclaredReadAssets,
        mods::{ContentLoadRun, LoadedMod},
        patch_fields::{Field, PatchObject, string, unlockable_field},
    },
    type_::{
        StatusEffect, StatusEffectStore,
        weather::{ParticleWeather, RainWeather, Weather, WeatherKind},
    },
    ui::Bundle,
};
use std::{cell::RefCell, path::PathBuf};

pub(in crate::modding) fn declare_map(
    asset_ref: &AssetRef,
    asset_index: usize,
    weather: &mut WeatherWorld,
    registry: &mut ContentRegistry,
) -> Result<PendingContent, String> {
    let mut asset = asset_ref.content_mut();
    // ContentParser.parse escapes '#' only for .json files before Jval.read.
    let json;
    let data = if asset.base.path.ends_with(".json") {
        json = asset.data.replace('#', "\\#");
        &json
    } else {
        &asset.data
    };
    let Jval::Object(mut fields) = parse_hjson_document(data).map_err(|error| error.to_string())? else {
        return Err("Content must be a JSON object".into());
    };
    for (name, value) in &fields {
        if name == "name" || name == "description" { string(value)?; }
    }
    let mut warnings = Vec::new();
    let reference = declare_weather(
        &format!("dp-{}", asset.base.name), &mut fields, weather, registry, &mut warnings, false,
    )?;
    super::metadata(
        &mut weather.definition_mut(&reference).unlockable,
        &asset, Some(asset_ref), ModOrigin::DataPatch, &mut fields,
    )?;
    let target = ContentValue::Weather(reference);
    asset.content = Some(target.clone());
    asset.errored = false;
    Ok(PendingContent { key: target.key(), target, asset_index, fields, warnings })
}

pub(super) fn declare(
    name: &str,
    fields: &mut Vec<(String, Jval)>,
    weather: &mut WeatherWorld,
    registry: &mut ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<ContentRef, String> {
    declare_weather(name, fields, weather, registry, warnings, true)
}

fn declare_weather(
    name: &str,
    fields: &mut Vec<(String, Jval)>,
    weather: &mut WeatherWorld,
    registry: &mut ContentRegistry,
    warnings: &mut Vec<String>,
    allow_class_resolution: bool,
) -> Result<ContentRef, String> {
    // getType requires the property before resolve is called. Only new
    // declarations consume it. A patch retains the original Weather subclass.
    let index = fields.iter().position(|(key, _)| key.eq_ignore_ascii_case("type"))
        .ok_or("You are missing a \"type\". It must be added before the file can be parsed.")?;
    let raw = match &fields[index].1 {
        Jval::Null => String::new(),
        value => string(value)?,
    };
    let mut chars = raw.chars();
    let mapped = match chars.next() {
        Some(first) if first.is_lowercase() => first.to_uppercase().chain(chars).collect(),
        _ => raw.clone(),
    };
    let class = CLASSES.iter()
        .find(|(simple, qualified)| *simple == mapped || (allow_class_resolution && *qualified == raw))
        .map(|entry| entry.0);
    let constructor: fn(crate::ContentId, String, &ContentRegistry) -> Weather = match class {
        // MagneticStorm and SolarFlare only invoke super(name) in this revision.
        Some("Weather" | "MagneticStorm" | "SolarFlare") => Weather::new,
        Some("ParticleWeather") => ParticleWeather::new,
        Some("RainWeather") => RainWeather::new,
        Some(other) => return Err(format!("Class '{other}' is not a Weather")),
        None => {
            // ContentParser.resolve(base, ParticleWeather.class) warns only
            // for a nonempty unresolved name. A missing key already failed above.
            if !raw.is_empty() {
                warnings.push(format!("No type '{raw}' found, defaulting to type 'ParticleWeather'"));
            }
            ParticleWeather::new
        }
    };
    let id = registry.register(ContentType::Weather, name).map_err(|error| error.to_string())?;
    let definition = constructor(id, name.to_owned(), registry);
    let reference = definition.reference();
    weather.definitions.push(definition);
    registry.bind_weather(reference.clone());
    fields.remove(index);
    Ok(reference)
}

/// The declaring mod belongs to the pending read. In particular, the owner
/// of a patched vanilla Weather is not the mod declaring its nested status.
pub(in crate::modding) struct StatusContext<'a> {
    pub loaded: &'a LoadedMod,
    pub run: &'a ContentLoadRun,
    pub bundle: Option<&'a Bundle>,
    pub research: &'a mut Vec<PendingResearch>,
}

pub(in crate::modding) enum ReadSource<'a> {
    Mod(StatusContext<'a>),
    Map(PathBuf),
}

pub(in crate::modding) fn finish_map(
    pending: &PendingContent,
    weather: &RefCell<&mut WeatherWorld>,
    units: Option<&mut UnitWorld>,
    registry: &mut ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    let ContentValue::Weather(reference) = &pending.target else { unreachable!() };
    let file = weather.borrow().definition(reference).minfo.source_file.clone().unwrap();
    // The map dispatcher scopes current_mod to dp on the same registry that
    // will collect the new inline status objects after deferred reads.
    read_fields(
        weather, reference, &pending.fields, units, registry, assets, &mut ReadSource::Map(file),
    )
}

pub(in crate::modding) fn finish_mod(
    pending: &PendingContent,
    weather: &mut WeatherWorld,
    units: Option<&mut UnitWorld>,
    registry: &mut ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    context: StatusContext<'_>,
) -> Result<Vec<String>, String> {
    let ContentValue::Weather(reference) = &pending.target else { unreachable!() };
    registry.set_current_mod(Some(context.run.mod_name.clone()));
    let result = read_fields(
        &RefCell::new(weather), reference, &pending.fields, units, registry, assets, &mut ReadSource::Mod(context),
    );
    registry.set_current_mod(None);
    result
}

fn read_fields(
    owner: &RefCell<&mut WeatherWorld>,
    reference: &ContentRef,
    fields: &[(String, Jval)],
    mut units: Option<&mut UnitWorld>,
    registry: &mut ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    context: &mut ReadSource<'_>,
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    let mut research = false;
    for (key, value) in fields {
        if matches!(context, ReadSource::Map(_)) && key.eq_ignore_ascii_case("research") {
            research = true;
            continue;
        }
        let name = key.replace(' ', "_");
        if name == "status" {
            match value {
                Jval::String(_) => {}
                Jval::Object(fields) => {
                    // Nested effects can reenter the host. Borrow Weather only to
                    // publish the result of a completed status constructor.
                    let units = units.as_deref_mut().ok_or("Inline weather status requires UnitWorld")?;
                    let status = context.declare_status(
                        fields, &mut units.status_effects, registry, assets, &mut warnings,
                    )?;
                    owner.borrow_mut().definition_mut(reference).status = Some(status);
                    continue;
                }
                _ => return Err("Weather status must be a status name or an object".into()),
            }
        }
        let mut owner = owner.borrow_mut();
        let weather = owner.definition_mut(reference);
        let Some(field) = weather.declared_field(&name)? else {
            let class = match &weather.kind {
                WeatherKind::Base => "Weather",
                WeatherKind::Particle(_) => "ParticleWeather",
                WeatherKind::Rain(_) => "RainWeather",
            };
            warnings.push(format!("Unknown field '{key}' for class '{class}'"));
            continue;
        };
        if matches!(&field, Field::Color(_)) && matches!(value, Jval::Number(_)) {
            let digits = string(value)?;
            if !matches!(digits.len(), 6 | 8) {
                warnings.push(format!("Colors should be strings, not numbers: '{digits}'"));
            }
        }
        if let (Field::ContentSet(..), Some(add)) = (&field, property(value, "add")) {
            field.append(add, registry)?;
        } else {
            assets.assign(field, value, registry, &mut warnings)?;
        }
    }
    if let (true, ReadSource::Map(file)) = (research, context) {
        warnings.push(format!("Modifying the tech tree is not allowed ({})", file.display()));
    }
    Ok(warnings)
}

impl PatchObject for Weather {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        self.declared_field(name)?.ok_or_else(|| format!("Unknown Weather field '{name}'"))
    }
}

impl Weather {
    // Java reflection exposes subclass and inherited fields at the same level.
    // A rain overlay and a particle overlay may both set "sizeMin", for example.
    fn declared_field(&mut self, name: &str) -> Result<Option<Field<'_>>, String> {
        let weather = self;
        Ok(Some(match (&mut weather.kind, name) {
            (_, "duration") => Field::F32(&mut weather.duration),
            (_, "opacityMultiplier") => Field::F32(&mut weather.opacity_multiplier),
            (_, "attrs") => Field::Attributes(&mut weather.attrs),
            (_, "sound") => Field::SoundName(&mut weather.sound),
            (_, "soundVol") => Field::F32(&mut weather.sound_vol),
            (_, "soundVolMin") => Field::F32(&mut weather.sound_vol_min),
            (_, "soundVolOscMag") => Field::F32(&mut weather.sound_vol_osc_mag),
            (_, "soundVolOscScl") => Field::F32(&mut weather.sound_vol_osc_scl),
            (_, "hidden") => Field::Bool(&mut weather.hidden),
            (_, "status") => Field::OptionalContentRef(&mut weather.status, ContentType::Status),
            (_, "statusDuration") => Field::F32(&mut weather.status_duration),
            (_, "statusAir") => Field::Bool(&mut weather.status_air),
            (_, "statusGround") => Field::Bool(&mut weather.status_ground),
            (WeatherKind::Particle(p), "particleRegion") => Field::Text(&mut p.particle_region),
            (WeatherKind::Particle(p), "color") => Field::Color(&mut p.color),
            (WeatherKind::Particle(p), "yspeed") => Field::F32(&mut p.yspeed),
            (WeatherKind::Particle(p), "xspeed") => Field::F32(&mut p.xspeed),
            (WeatherKind::Particle(p), "padding") => Field::F32(&mut p.padding),
            (WeatherKind::Particle(p), "sizeMin") => Field::F32(&mut p.size_min),
            (WeatherKind::Particle(p), "sizeMax") => Field::F32(&mut p.size_max),
            (WeatherKind::Particle(p), "density") => Field::F32(&mut p.density),
            (WeatherKind::Particle(p), "minAlpha") => Field::F32(&mut p.min_alpha),
            (WeatherKind::Particle(p), "maxAlpha") => Field::F32(&mut p.max_alpha),
            (WeatherKind::Particle(p), "force") => Field::F32(&mut p.force),
            (WeatherKind::Particle(p), "noiseScale") => Field::F32(&mut p.noise_scale),
            (WeatherKind::Particle(p), "baseSpeed") => Field::F32(&mut p.base_speed),
            (WeatherKind::Particle(p), "sinSclMin") => Field::F32(&mut p.sin_scl_min),
            (WeatherKind::Particle(p), "sinSclMax") => Field::F32(&mut p.sin_scl_max),
            (WeatherKind::Particle(p), "sinMagMin") => Field::F32(&mut p.sin_mag_min),
            (WeatherKind::Particle(p), "sinMagMax") => Field::F32(&mut p.sin_mag_max),
            (WeatherKind::Particle(p), "noiseColor") => Field::Color(&mut p.noise_color),
            (WeatherKind::Particle(p), "drawNoise") => Field::Bool(&mut p.draw_noise),
            (WeatherKind::Particle(p), "drawParticles") => Field::Bool(&mut p.draw_particles),
            (WeatherKind::Particle(p), "useWindVector") => Field::Bool(&mut p.use_wind_vector),
            (WeatherKind::Particle(p), "randomParticleRotation") => Field::Bool(&mut p.random_particle_rotation),
            (WeatherKind::Particle(p), "noiseLayers") => Field::I32(&mut p.noise_layers),
            (WeatherKind::Particle(p), "noiseLayerSpeedM") => Field::F32(&mut p.noise_layer_speed_m),
            (WeatherKind::Particle(p), "noiseLayerAlphaM") => Field::F32(&mut p.noise_layer_alpha_m),
            (WeatherKind::Particle(p), "noiseLayerSclM") => Field::F32(&mut p.noise_layer_scl_m),
            (WeatherKind::Particle(p), "noiseLayerColorM") => Field::F32(&mut p.noise_layer_color_m),
            (WeatherKind::Particle(p), "noisePath") => Field::Text(&mut p.noise_path),
            (WeatherKind::Rain(r), "yspeed") => Field::F32(&mut r.yspeed),
            (WeatherKind::Rain(r), "xspeed") => Field::F32(&mut r.xspeed),
            (WeatherKind::Rain(r), "padding") => Field::F32(&mut r.padding),
            (WeatherKind::Rain(r), "density") => Field::F32(&mut r.density),
            (WeatherKind::Rain(r), "stroke") => Field::F32(&mut r.stroke),
            (WeatherKind::Rain(r), "sizeMin") => Field::F32(&mut r.size_min),
            (WeatherKind::Rain(r), "sizeMax") => Field::F32(&mut r.size_max),
            (WeatherKind::Rain(r), "splashTimeScale") => Field::F32(&mut r.splash_time_scale),
            (WeatherKind::Rain(r), "liquid") => Field::RequiredContentRef(&mut r.liquid, ContentType::Liquid),
            (WeatherKind::Rain(r), "color") => Field::Color(&mut r.color),
            (_, "localizedName" | "description" | "details" | "credit" | "alwaysUnlocked"
                | "inlineDescription" | "hideDetails" | "hideDatabase" | "generateIcons"
                | "selectionSize" | "fullOverride" | "allDatabaseTabs" | "shownPlanets"
                | "databaseCategory" | "databaseTag" | "id" | "name" | "minfo" | "removed"
                | "stats" | "techNode" | "techNodes" | "unlocked") => {
                unlockable_field(&mut weather.unlockable, name)?
            }
            (_, "type") => return Err("Cannot assign the WeatherState provider on an existing Weather".into()),
            _ => return Ok(None),
        }))
    }
}

impl ReadSource<'_> {
    // ContentParser.java:144-154 constructs inline effects during readValue.
    // Its top-level status parser's delayed transition initializer does not run.
    pub(in crate::modding) fn declare_status(
        &mut self,
        fields: &[(String, Jval)],
        statuses: &mut StatusEffectStore,
        registry: &mut ContentRegistry,
        assets: &mut DeclaredReadAssets<'_>,
        warnings: &mut Vec<String>,
    ) -> Result<ContentRef, String> {
        let (_, name) = fields.iter().find(|(key, _)| key.eq_ignore_ascii_case("name"))
            .ok_or("Named value not found: name")?;
        let declared_name = registry.transform_name(&string(name)?);
        let id = registry.register(ContentType::Status, &declared_name)
            .map_err(|error| error.to_string())?;
        let reference = statuses.declare(StatusEffect::new(id, declared_name));
        registry.bind_status(reference.clone());
        let effect = statuses.resolve_mut(&reference);
        effect.minfo.origin = Some(match self {
            Self::Mod(context) => {
                if let Some(bundle) = context.bundle {
                    effect.load_services(bundle, None);
                }
                ModOrigin::Mod {
                    name: context.loaded.name.clone(),
                    display_name: context.loaded.meta.display_name.clone().unwrap(),
                }
            }
            Self::Map(_) => ModOrigin::DataPatch,
        });

        let research = fields.iter().position(|(key, _)| key.eq_ignore_ascii_case("research"));
        for (index, (key, value)) in fields.iter().enumerate() {
            if Some(index) == research { continue; }
            let name = key.replace(' ', "_");
            // readFields sees the original name property, after the constructor
            // has published the prefixed lookup key and read its bundle entries.
            if name == "name" {
                statuses.resolve_mut(&reference).name = string(value)?;
                continue;
            }
            if matches!(name.as_str(), "affinities" | "opposites") {
                let add = property(value, "add");
                let input = add.unwrap_or(value);
                let entries = match input {
                    Jval::Array(entries) => entries.as_slice(),
                    Jval::Object(_) => match property(input, "values") {
                        Some(Jval::Array(entries)) => entries.as_slice(),
                        None => &[],
                        _ => return Err(format!("StatusEffect.{name}.values must be an array")),
                    },
                    _ => return Err(format!("Invalid StatusEffect set in {name}")),
                };
                // Finish each nested constructor before assigning the set, without
                // borrowing its parent body across another store insertion.
                let mut resolved = std::collections::HashSet::new();
                for entry in entries {
                    match entry {
                        Jval::String(_) => Field::ContentRefSet(&mut resolved, ContentType::Status)
                            .append(entry, registry)?,
                        Jval::Object(nested) => {
                            let other = self.declare_status(nested, statuses, registry, assets, warnings)?;
                            resolved.insert(other);
                        }
                        _ => return Err(format!("Invalid StatusEffect in {name}")),
                    }
                }
                let effect = statuses.resolve_mut(&reference);
                let target = if name == "affinities" { &mut effect.affinities } else { &mut effect.opposites };
                if add.is_some() { target.extend(resolved); } else { *target = resolved; }
                continue;
            }
            let field = match statuses.resolve_mut(&reference).field(&name) {
                Ok(field) => field,
                Err(error) if matches!(name.as_str(),
                    "id" | "minfo" | "removed" | "stats" | "techNode" | "techNodes" | "unlocked"
                ) => return Err(error),
                Err(_) => {
                    warnings.push(format!("Unknown field '{key}' for class 'StatusEffect'"));
                    continue;
                }
            };
            if let (Field::ContentSet(..), Some(add)) = (&field, property(value, "add")) {
                field.append(add, registry)?;
            } else {
                assets.assign(field, value, registry, warnings)?;
            }
        }
        if let Some(index) = research {
            match self {
                Self::Mod(context) => context.research.push(PendingResearch {
                    run: context.run.clone(),
                    content: ContentValue::Status(reference.clone()),
                    value: fields[index].1.clone(),
                }),
                Self::Map(file) => warnings.push(format!("Modifying the tech tree is not allowed ({})", file.display())),
            }
        }
        Ok(reference)
    }
}

fn property<'a>(value: &'a Jval, name: &str) -> Option<&'a Jval> {
    let Jval::Object(fields) = value else { return None };
    fields.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| value)
}
