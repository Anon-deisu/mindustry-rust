// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/type/{Planet,SectorPreset,Sector}.java
// Source: core/src/mindustry/game/SectorInfo.java
use crate::{
    ContentId,
    content::ContentRegistry,
    ctype::{ContentRef, ContentType, ContentValue},
    game::{ExportStat, SchematicHandle},
    io::json_reader::Jval,
    modding::{
        block_content_fields::declared_float,
        content_parser::{parse_music_names, parse_planet_generator},
        patch_fields::{
            Field, PatchObject, array, content, index, integer, string, unlockable_value,
        },
    },
    type_::{PlanetData, PlanetGeneratorKind, SectorId},
};
use std::{cell::RefMut, collections::HashMap};

type Replacements = HashMap<ContentRef, ContentRef>;
type Stats = HashMap<ContentId, ExportStat>;
type Cooldowns = HashMap<ContentId, f32>;

pub(crate) enum CampaignField<'a> {
    Generator(
        &'a mut Option<PlanetGeneratorKind>,
        &'a mut Option<SchematicHandle>,
    ),
    GeneratorSeed(RefMut<'a, i32>),
    GeneratorHeight(RefMut<'a, f32>),
    Data(&'a mut Option<PlanetData>),
    Presets(&'a mut HashMap<String, i32>),
    Music(&'a mut Option<Vec<String>>),
    Unlockables(&'a mut Vec<ContentValue>),
    Unlockable(&'a mut ContentValue),
    OptionalUnlockable(&'a mut Option<ContentValue>),
    Replacements(&'a mut Replacements),
    Replacement(&'a mut Replacements, ContentRef),
    Sector(&'a mut Option<SectorId>, bool),
    Shields(&'a mut Vec<SectorId>),
    Shield(&'a mut SectorId),
    Stats(&'a mut Stats),
    Stat(&'a mut Stats, ContentId),
    Cooldowns(&'a mut Cooldowns),
    Cooldown(&'a mut Cooldowns, ContentId),
}

#[derive(Clone)]
pub(crate) enum CampaignSnapshot {
    Generator(Option<Box<PlanetGeneratorKind>>, Option<SchematicHandle>),
    GeneratorSeed(i32),
    GeneratorHeight(f32),
    Data(Option<Box<PlanetData>>),
    Presets(HashMap<String, i32>),
    Music(Option<Vec<String>>),
    Unlockables(Vec<ContentValue>),
    Unlockable(ContentValue),
    OptionalUnlockable(Option<ContentValue>),
    Replacements(Replacements),
    Replacement(Option<ContentRef>),
    Sector(Option<SectorId>),
    Shields(Vec<SectorId>),
    Shield(SectorId),
    Stats(Stats),
    Stat(Option<Box<ExportStat>>),
    Cooldowns(Cooldowns),
    Cooldown(Option<f32>),
}

fn block(value: &Jval, registry: &ContentRegistry) -> Result<ContentRef, String> {
    Ok(registry.block_reference(content(value, ContentType::Block, registry)?))
}

fn unlockables(values: &[Jval], registry: &ContentRegistry) -> Result<Vec<ContentValue>, String> {
    values
        .iter()
        .map(|v| unlockable_value(&string(v)?, registry))
        .collect()
}

pub(in crate::modding) fn read_unlockables(
    target: &mut Vec<ContentValue>,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    if let Jval::Object(children) = value
        && let Some((_, add)) = children.iter().find(|(k, _)| k.eq_ignore_ascii_case("add"))
    {
        target.extend(unlockables(array(add)?, registry)?);
    } else {
        *target = match value {
            Jval::Null => Vec::new(),
            _ => unlockables(array(value)?, registry)?,
        };
    }
    Ok(())
}

pub(in crate::modding) fn read_replacements(
    target: &mut Replacements,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    let entries = match value {
        Jval::Object(entries) => entries,
        Jval::Null => {
            target.clear();
            return Ok(());
        }
        _ => return Err("Planet.sectorCaptureReplacements must be an object".into()),
    };
    let merge = entries
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("add") && matches!(v, Jval::Bool(true)));
    let mut read = HashMap::new();
    for (name, value) in entries {
        if merge && name.eq_ignore_ascii_case("add") {
            continue;
        }
        let from = block(&Jval::String(name.clone()), registry)?;
        read.insert(from, block(value, registry)?);
    }
    if merge {
        target.extend(read);
    } else {
        *target = read;
    }
    Ok(())
}

fn read_stat(value: &Jval) -> Result<ExportStat, String> {
    let Jval::Object(fields) = value else {
        return Err("ExportStat requires an object".into());
    };
    let mut stat = ExportStat::default();
    for (name, v) in fields {
        if name == "mean" {
            stat.mean = declared_float(v)?;
        }
    }
    Ok(stat)
}

fn item_map<T>(
    value: &Jval,
    registry: &ContentRegistry,
    read: fn(&Jval) -> Result<T, String>,
) -> Result<HashMap<ContentId, T>, String> {
    let Jval::Object(entries) = value else {
        return Err("Expected item-keyed map".into());
    };
    entries
        .iter()
        .map(|(name, value)| {
            let item = content(&Jval::String(name.clone()), ContentType::Item, registry)?;
            Ok((item, read(value)?))
        })
        .collect()
}

fn put<K: Eq + std::hash::Hash, V>(map: &mut HashMap<K, V>, key: K, value: Option<V>) {
    if let Some(value) = value {
        map.insert(key, value);
    } else {
        map.remove(&key);
    }
}

impl<'a> CampaignField<'a> {
    pub(in crate::modding) fn nested(&self) -> bool {
        match self {
            Self::Music(v) => v.is_some(),
            Self::Data(v) => v.is_some(),
            Self::Generator(v, _) => v.is_some(),
            Self::Sector(v, _) => v.is_some(),
            Self::Stat(v, key) => v.contains_key(key),
            Self::Presets(_)
            | Self::Unlockables(_)
            | Self::Replacements(_)
            | Self::Shields(_)
            | Self::Shield(_)
            | Self::Stats(_)
            | Self::Cooldowns(_) => true,
            _ => false,
        }
    }

    pub(in crate::modding) fn content_target(&self) -> Option<ContentValue> {
        match self {
            Self::Unlockable(value) => Some((**value).clone()),
            Self::OptionalUnlockable(value) => (**value).clone(),
            Self::Replacement(map, key) => map.get(key).cloned().map(ContentValue::Block),
            _ => None,
        }
    }

    // Sector is not itself a Content: resolve its concrete object via the
    // owning planet, without scheduling a Planet.afterPatch callback.
    pub(in crate::modding) fn sector_target(&self) -> Option<SectorId> {
        match self {
            Self::Sector(value, _) => **value,
            Self::Shield(value) => Some(**value),
            _ => None,
        }
    }

    pub(in crate::modding) fn child(
        self,
        name: &str,
        registry: &ContentRegistry,
    ) -> Result<Field<'a>, String> {
        let field = match self {
            Self::Generator(Some(generator), _) => return generator.field(name),
            Self::Data(Some(data)) => match name {
                "presets" => Self::Presets(&mut data.presets),
                "attackSectors" => return Ok(Field::I32Vec(&mut data.attack_sectors)),
                _ => return Err(format!("Unknown PlanetData field '{name}'")),
            },
            // assign only handles ObjectMap and ObjectFloatMap keys. An
            // existing ObjectIntMap isn't replaced by an object literal.
            Self::Presets(_) => {
                return Err(format!("ObjectIntMap key '{name}' cannot be edited"));
            }
            Self::Music(Some(values)) => {
                let i = index(name, values.len())?;
                return Ok(Field::Text(&mut values[i]));
            }
            Self::Unlockables(values) => {
                let i = index(name, values.len())?;
                Self::Unlockable(&mut values[i])
            }
            Self::Replacements(map) => {
                Self::Replacement(map, block(&Jval::String(name.into()), registry)?)
            }
            Self::Shields(values) => {
                let i = index(name, values.len())?;
                Self::Shield(&mut values[i])
            }
            Self::Stats(map) => Self::Stat(
                map,
                content(&Jval::String(name.into()), ContentType::Item, registry)?,
            ),
            Self::Stat(map, key) => {
                let entry = map
                    .get_mut(&key)
                    .ok_or_else(|| format!("No ExportStat for item {key}"))?;
                return match name {
                    "mean" => Ok(Field::F32(&mut entry.mean)),
                    _ => Err(format!("Unknown ExportStat field '{name}'")),
                };
            }
            Self::Cooldowns(map) => Self::Cooldown(
                map,
                content(&Jval::String(name.into()), ContentType::Item, registry)?,
            ),
            _ => return Err(format!("Cannot resolve campaign field '{name}'")),
        };
        Ok(Field::Campaign(field))
    }

    pub(in crate::modding) fn snapshot(&self) -> CampaignSnapshot {
        use CampaignSnapshot as S;
        match self {
            Self::Generator(v, loadout) => {
                S::Generator((**v).clone().map(Box::new), (**loadout).clone())
            }
            Self::GeneratorSeed(v) => S::GeneratorSeed(**v),
            Self::GeneratorHeight(v) => S::GeneratorHeight(**v),
            Self::Data(v) => S::Data((**v).clone().map(Box::new)),
            Self::Presets(v) => S::Presets((**v).clone()),
            Self::Music(v) => S::Music((**v).clone()),
            Self::Unlockables(v) => S::Unlockables((**v).clone()),
            Self::Unlockable(v) => S::Unlockable((**v).clone()),
            Self::OptionalUnlockable(v) => S::OptionalUnlockable((**v).clone()),
            Self::Replacements(v) => S::Replacements((**v).clone()),
            Self::Replacement(v, key) => S::Replacement(v.get(key).cloned()),
            Self::Sector(v, _) => S::Sector(**v),
            Self::Shields(v) => S::Shields((**v).clone()),
            Self::Shield(v) => S::Shield(**v),
            Self::Stats(v) => S::Stats((**v).clone()),
            Self::Stat(v, key) => S::Stat(v.get(key).cloned().map(Box::new)),
            Self::Cooldowns(v) => S::Cooldowns((**v).clone()),
            Self::Cooldown(v, key) => S::Cooldown(v.get(key).copied()),
        }
    }

    pub(in crate::modding) fn restore(self, previous: CampaignSnapshot) -> Result<(), String> {
        use CampaignSnapshot as S;
        match (self, previous) {
            (Self::Generator(v, loadout), S::Generator(p, original)) => {
                *v = p.map(|g| *g);
                *loadout = original;
            }
            (Self::GeneratorSeed(mut v), S::GeneratorSeed(p)) => *v = p,
            (Self::GeneratorHeight(mut v), S::GeneratorHeight(p)) => *v = p,
            (Self::Data(v), S::Data(p)) => *v = p.map(|v| *v),
            (Self::Presets(v), S::Presets(p)) => *v = p,
            (Self::Music(v), S::Music(p)) => *v = p,
            (Self::Unlockables(v), S::Unlockables(p)) => *v = p,
            (Self::Unlockable(v), S::Unlockable(p)) => *v = p,
            (Self::OptionalUnlockable(v), S::OptionalUnlockable(p)) => *v = p,
            (Self::Replacements(v), S::Replacements(p)) => *v = p,
            (Self::Replacement(v, key), S::Replacement(p)) => put(v, key, p),
            (Self::Sector(v, _), S::Sector(p)) => *v = p,
            (Self::Shields(v), S::Shields(p)) => *v = p,
            (Self::Shield(v), S::Shield(p)) => *v = p,
            (Self::Stats(v), S::Stats(p)) => *v = p,
            (Self::Stat(v, key), S::Stat(p)) => put(v, key, p.map(|v| *v)),
            (Self::Cooldowns(v), S::Cooldowns(p)) => *v = p,
            (Self::Cooldown(v, key), S::Cooldown(p)) => put(v, key, p),
            _ => return Err("Reset record does not match the campaign field".into()),
        }
        Ok(())
    }

    pub(in crate::modding) fn assign(
        self,
        value: &Jval,
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        let remove = matches!(value, Jval::String(v) if v == "-");
        match self {
            Self::Generator(v, loadout) => {
                *v = parse_planet_generator(value)?;
                *loadout = None;
            }
            Self::GeneratorSeed(mut v) => *v = integer(value)?,
            Self::GeneratorHeight(mut v) => *v = declared_float(value)?,
            Self::Data(v) => {
                *v = serde_json::from_value(value.clone().into_serde())
                    .map_err(|e| format!("Planet.data: {e}"))?;
            }
            Self::Presets(v) => {
                let Jval::Object(entries) = value else {
                    return Err("PlanetData.presets must be a map".into());
                };
                *v = entries
                    .iter()
                    .map(|(k, v)| Ok((k.clone(), integer(v)?)))
                    .collect::<Result<_, String>>()?;
            }
            Self::Music(v) => *v = parse_music_names(value.clone())?,
            Self::Unlockables(v) => *v = unlockables(array(value)?, registry)?,
            Self::Unlockable(v) => *v = unlockable_value(&string(value)?, registry)?,
            Self::OptionalUnlockable(v) => {
                *v = match value {
                    Jval::Null => None,
                    _ => Some(unlockable_value(&string(value)?, registry)?),
                }
            }
            Self::Replacements(v) => read_replacements(v, value, registry)?,
            Self::Replacement(v, key) => put(
                v,
                key,
                if remove {
                    None
                } else {
                    Some(block(value, registry)?)
                },
            ),
            Self::Sector(v, true) if matches!(value, Jval::Null) => *v = None,
            Self::Shields(v) if array(value)?.is_empty() => v.clear(),
            Self::Sector(..) | Self::Shields(_) | Self::Shield(_) => {
                // ContentParser uses its own Arc Json, not JsonIO's save-only
                // "planet-id" deserializer. Existing sectors are edited in place.
                return Err("Cannot create a Sector from this value".into());
            }
            Self::Stats(v) => *v = item_map(value, registry, read_stat)?,
            Self::Stat(v, key) => put(
                v,
                key,
                if remove {
                    None
                } else {
                    Some(read_stat(value)?)
                },
            ),
            Self::Cooldowns(v) => *v = item_map(value, registry, declared_float)?,
            Self::Cooldown(v, key) => put(
                v,
                key,
                if remove {
                    None
                } else {
                    Some(declared_float(value)?)
                },
            ),
        }
        Ok(())
    }

    pub(in crate::modding) fn append(
        self,
        values: &[Jval],
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        match self {
            Self::Music(Some(v)) => {
                let names = values.iter().map(string).collect::<Result<Vec<_>, _>>()?;
                v.extend(names);
            }
            Self::Unlockables(v) => v.extend(unlockables(values, registry)?),
            Self::Shields(_) if values.is_empty() => {}
            Self::Shields(_) => return Err("Cannot create a Sector from this value".into()),
            _ => return Err("Campaign field is not an assigned sequence".into()),
        }
        Ok(())
    }
}
