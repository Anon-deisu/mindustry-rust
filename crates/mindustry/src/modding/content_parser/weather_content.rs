// Source: core/src/mindustry/mod/ContentParser.java (Weather parser)
// Source: core/src/mindustry/type/Weather.java and type/weather/{ParticleWeather,RainWeather}.java
use crate::{
    content::ContentRegistry,
    ctype::{ContentRef, ContentType},
    entities::WeatherWorld,
    io::json_reader::Jval,
    modding::{
        block_class_map::CLASSES,
        declared_assets::DeclaredReadAssets,
        patch_fields::{Field, string, unlockable_field},
    },
    type_::weather::{ParticleWeather, RainWeather, Weather, WeatherKind},
};

pub(super) fn declare(
    name: &str,
    fields: &mut Vec<(String, Jval)>,
    weather: &mut WeatherWorld,
    registry: &mut ContentRegistry,
    warnings: &mut Vec<String>,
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
        .find(|(simple, qualified)| *simple == mapped || *qualified == raw)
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

pub(super) fn read_fields(
    weather: &mut Weather,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    // Java reflection exposes subclass and inherited fields at the same level.
    // A rain overlay and a particle overlay may both set "sizeMin", for example.
    for (key, value) in fields {
        let name = key.replace(' ', "_");
        let field = match (&mut weather.kind, name.as_str()) {
            (_, "duration") => Field::F32(&mut weather.duration),
            (_, "opacityMultiplier") => Field::F32(&mut weather.opacity_multiplier),
            (_, "attrs") => Field::Attributes(&mut weather.attrs),
            (_, "sound") => Field::SoundName(&mut weather.sound),
            (_, "soundVol") => Field::F32(&mut weather.sound_vol),
            (_, "soundVolMin") => Field::F32(&mut weather.sound_vol_min),
            (_, "soundVolOscMag") => Field::F32(&mut weather.sound_vol_osc_mag),
            (_, "soundVolOscScl") => Field::F32(&mut weather.sound_vol_osc_scl),
            (_, "hidden") => Field::Bool(&mut weather.hidden),
            (_, "status") => {
                if !matches!(value, Jval::String(_)) {
                    return Err("Weather status requires a named StatusEffect".into());
                }
                Field::OptionalContentRef(&mut weather.status, ContentType::Status)
            }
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
                unlockable_field(&mut weather.unlockable, &name)?
            }
            (_, "type") => return Err("Cannot assign the WeatherState provider on an existing Weather".into()),
            (kind, _) => {
                let class = match kind {
                    WeatherKind::Base => "Weather",
                    WeatherKind::Particle(_) => "ParticleWeather",
                    WeatherKind::Rain(_) => "RainWeather",
                };
                warnings.push(format!("Unknown field '{key}' for class '{class}'"));
                continue;
            }
        };
        if matches!(&field, Field::Color(_)) && matches!(value, Jval::Number(_)) {
            let digits = string(value)?;
            if !matches!(digits.len(), 6 | 8) {
                warnings.push(format!("Colors should be strings, not numbers: '{digits}'"));
            }
        }
        assets.assign(field, value, registry, &mut warnings)?;
    }
    Ok(warnings)
}
