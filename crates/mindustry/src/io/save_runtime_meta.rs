// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/SaveReadState.java
// Source: Arc/arc-core/src/arc/struct/StringMap.java (of)
use super::{
    data::{Reads, Writes},
    json_io, json_reader,
    save_file_reader::{read_string_map, write_string_map},
};
use crate::{
    ContentId,
    arc::{
        math::Vec2,
        util::floating_decimal::{double_to_java_string, float_to_java_string},
    },
    content::{ContentRegistry, Planets},
    ctype::ContentType,
    entities::{UnitWorld, comp::Player},
    game::{GameState, GameStats, Rules, Waves, team::DERELICT},
    maps::Map,
    type_::SectorId,
    world::{BlockStore, meta::env},
};
use std::{
    collections::{BTreeMap, HashMap},
    io::{self, Read, Write},
    path::Path,
};

pub struct MetaWriteControl<'a> {
    pub controlled_type: Option<ContentId>,
    pub control_groups: &'a [Option<Vec<i32>>],
}
pub struct MetaWriteContext<'a> {
    pub now_ms: i64,
    pub playtime: i64,
    pub build: i32,
    pub width: i32,
    pub height: i32,
    pub headless: bool,
    pub sector_preset_name: Option<&'a str>,
    pub mods: &'a [String],
    pub player: Option<&'a Player>,
    pub control: Option<MetaWriteControl<'a>>,
    pub has_external_assets: bool,
    pub extra_tags: Option<&'a BTreeMap<String, String>>,
}

/// Required application-side mutations which precede SaveVersion.writeMeta.
pub trait MetaWriteHooks {
    /// Reads Control.saves after synchronous save-write listeners have completed.
    fn save_playtime(&self) -> i64;
    /// SectorInfo.prepare, saveInfo, and the generator's beforeSaveWrite run here.
    fn prepare_campaign(
        &mut self,
        logic: &mut crate::core::Logic,
        registry: &ContentRegistry,
    ) -> io::Result<()>;
    /// Every TechTree node persists finished requirements before metadata is serialized.
    fn flush_tech_nodes(
        &mut self,
        logic: &mut crate::core::Logic,
        registry: &ContentRegistry,
    ) -> io::Result<()>;
}

pub fn write_metadata<W: Write>(
    output: &mut Writes<W>,
    state: &mut GameState,
    registry: &ContentRegistry,
    blocks: &BlockStore,
    context: &MetaWriteContext<'_>,
) -> io::Result<BTreeMap<String, String>> {
    let tags = build_metadata(state, registry, blocks, context)?;
    write_string_map(output, &tags)?;
    Ok(tags)
}

/// Serializes the source metadata fields. The caller of this pure builder has already run write hooks.
pub fn build_metadata(
    state: &GameState,
    registry: &ContentRegistry,
    blocks: &BlockStore,
    context: &MetaWriteContext<'_>,
) -> io::Result<BTreeMap<String, String>> {
    let mut result = context.extra_tags.cloned().unwrap_or_default();
    let position = context
        .player
        .map_or(Vec2::ZERO, |player| Vec2::new(player.x, player.y));
    let controlled = if context.headless {
        None
    } else {
        context.control.as_ref().unwrap().controlled_type
    };
    let controlled = match controlled {
        Some(id) => registry
            .name(ContentType::Unit, id)
            .ok_or_else(|| invalid(format!("Controlled unit type {id} is not registered")))?,
        None => "null",
    };
    let groups = if context.headless {
        None
    } else {
        context
            .control
            .as_ref()
            .map(|control| control.control_groups)
    };
    for (key, value) in [
        ("saved", context.now_ms.to_string()),
        (
            "playtime",
            if context.headless {
                0
            } else {
                context.playtime
            }
            .to_string(),
        ),
        ("build", context.build.to_string()),
        (
            "mapname",
            result
                .get("name")
                .cloned()
                .unwrap_or_else(|| state.map.name().to_owned()),
        ),
        ("wave", state.wave.to_string()),
        ("tick", double_to_java_string(state.tick)),
        ("wavetime", float_to_java_string(state.wavetime)),
        (
            "stats",
            json_io::write_value(&state.stats.to_json(registry, blocks).map_err(invalid)?),
        ),
        (
            "rules",
            json_io::write(&state.rules, registry, blocks).map_err(invalid)?,
        ),
        (
            "sectorPreset",
            context.sector_preset_name.unwrap_or("").to_owned(),
        ),
        (
            "locales",
            json_io::write_value(&serde_json::to_value(&state.map_locales)?),
        ),
        (
            "mods",
            json_io::write_value(&serde_json::to_value(context.mods)?),
        ),
        (
            "controlGroups",
            json_io::write_value(&serde_json::to_value(groups)?),
        ),
        ("width", context.width.to_string()),
        ("height", context.height.to_string()),
        ("viewpos", position.to_string()),
        ("controlledType", controlled.to_owned()),
        (
            "nocores",
            state
                .teams
                .cores(state.rules.default_team)
                .is_empty()
                .to_string(),
        ),
        (
            "playerteam",
            context
                .player
                .map_or(state.rules.default_team, |player| player.team)
                .to_string(),
        ),
        ("hasExternalAssets", context.has_external_assets.to_string()),
    ] {
        result.insert(key.into(), value);
    }
    Ok(result)
}

pub struct MetaReadClient<'a> {
    pub player: &'a mut Player,
    pub world: &'a mut crate::core::World,
    pub units: &'a mut UnitWorld,
    pub camera_position: &'a mut Vec2,
    pub controlled_type: &'a mut Option<ContentId>,
    pub control_groups: &'a mut Vec<Option<Vec<i32>>>,
    pub network_client: bool,
}
pub struct MetaReadContext<'a> {
    pub version: i32,
    pub maps: &'a [Map],
    pub custom_map_directory: &'a Path,
    pub context_sector: Option<SectorId>,
}
#[derive(Clone, Debug)]
pub struct PendingRules {
    pub rule_string: Option<String>,
}
impl PendingRules {
    pub fn apply(
        &self,
        state: &mut GameState,
        registry: &ContentRegistry,
        waves: &mut Waves,
        context_sector: Option<SectorId>,
        mut apply_planet_rules: impl FnMut(SectorId, &mut Rules) -> io::Result<()>,
    ) -> io::Result<()> {
        let Some(text) = &self.rule_string else {
            return Ok(());
        };
        state.rules = super::json_io::read(text, registry).map_err(invalid)?;
        if state.rules.spawns.is_empty() {
            state.rules.spawns = waves.get(registry).map_err(invalid)?.to_vec();
        }
        if let Some(sector) = context_sector {
            state.rules.sector = Some(sector);
            apply_planet_rules(sector, &mut state.rules)?;
        }
        if state.rules.planet == Planets::SERPULO && state.rules.has_env(env::SCORCHING) {
            state.rules.planet = Planets::EREKIR;
        }
        Ok(())
    }
}

/// v13 intentionally defers PendingRules.apply until after the data-patches region.
pub fn read_metadata<R: Read>(
    input: &mut Reads<R>,
    state: &mut GameState,
    registry: &ContentRegistry,
    context: &MetaReadContext<'_>,
    client: Option<MetaReadClient<'_>>,
    waves: &mut Waves,
    apply_planet_rules: impl FnMut(SectorId, &mut Rules) -> io::Result<()>,
) -> io::Result<(BTreeMap<String, String>, PendingRules)> {
    let tags = read_string_map(input)?;
    let pending = apply_metadata(
        &tags,
        state,
        registry,
        context,
        client,
        waves,
        apply_planet_rules,
    )?;
    Ok((tags, pending))
}
pub fn apply_metadata(
    tags: &BTreeMap<String, String>,
    state: &mut GameState,
    registry: &ContentRegistry,
    context: &MetaReadContext<'_>,
    client: Option<MetaReadClient<'_>>,
    waves: &mut Waves,
    apply_planet_rules: impl FnMut(SectorId, &mut Rules) -> io::Result<()>,
) -> io::Result<PendingRules> {
    state.wave = integer(tags, "wave", 0);
    state.wavetime = float(tags, "wavetime", state.rules.wave_spacing);
    // The source reads a float even though GameState.tick is a double.
    state.tick = f64::from(float(tags, "tick", 0.0));
    state.stats = GameStats::from_json(
        &parse_json(tags.get("stats").map_or("{}", String::as_str))?,
        registry,
    )
    .map_err(invalid)?;
    state.map_locales = json_io::read_strings(tags.get("locales").map_or("{}", String::as_str))
        .map_err(invalid)?;
    let pending = PendingRules {
        rule_string: Some(tags.get("rules").cloned().unwrap_or_else(|| "{}".into())),
    };
    if context.version < 13 {
        pending.apply(
            state,
            registry,
            waves,
            context.context_sector,
            apply_planet_rules,
        )?;
    }
    if let Some(client) = client {
        // Vec2.tryFromString resets to zero on malformed or missing input in the fixed Arc source.
        let position = tags
            .get("viewpos")
            .and_then(|text| text.parse::<Vec2>().ok())
            .unwrap_or(Vec2::ZERO);
        *client.camera_position = position;
        client.player.x = position.x;
        client.player.y = position.y;
        *client.controlled_type = registry.id(
            ContentType::Unit,
            tags.get("controlledType").map_or("<none>", String::as_str),
        );
        let team = integer(tags, "playerteam", i32::from(state.rules.default_team)) as u8;
        if !client.network_client && team != DERELICT {
            client.player.set_team(team, client.world, client.units);
        }
        if let Some(groups) = read_control_groups(tags.get("controlGroups").map_or("null", String::as_str))? {
            if groups.len() == client.control_groups.len() {
                *client.control_groups = groups;
            }
        }
    }
    let name = tags.get("mapname").map_or("\\\\\\", String::as_str);
    state.map = match context.maps.iter().find(|map| map.name() == name) {
        Some(map) => map.clone(),
        None => Map::from_tags(
            HashMap::from([
                (
                    "name".into(),
                    tags.get("mapname")
                        .cloned()
                        .unwrap_or_else(|| "Unknown".into()),
                ),
                ("width".into(), "1".into()),
                ("height".into(), "1".into()),
            ]),
            context.custom_map_directory,
        ),
    };
    Ok(pending)
}
/// Arc Json.readValue(IntSeq[].class) preserves null slots and feeds each
/// IntSeq child through JsonValue.asInt, including object-form sequences.
fn read_control_groups(text: &str) -> io::Result<Option<Vec<Option<Vec<i32>>>>> {
    use super::json_reader::Jval;
    let groups = match json_reader::parse_document(&text.replace("io.anuke.", "")).map_err(invalid)? {
        Jval::Null => return Ok(None),
        Jval::Array(groups) => groups,
        _ => return Err(invalid("controlGroups must be an array")),
    };
    let integer = |child: Jval| {
        super::json_value::as_int(&child.into_serde(), "controlGroups").map_err(invalid)
    };
    let mut result = Vec::with_capacity(groups.len());
    for group in groups {
        result.push(match group {
            Jval::Null => None,
            Jval::Array(children) => Some(
                children.into_iter().map(integer).collect::<io::Result<_>>()?
            ),
            Jval::Object(children) => Some(
                children.into_iter().map(|(_, value)| integer(value)).collect::<io::Result<_>>()?
            ),
            _ => return Err(invalid("cannot convert control group to IntSeq")),
        });
    }
    Ok(Some(result))
}
fn parse_json(text: &str) -> io::Result<serde_json::Value> {
    json_reader::parse(&text.replace("io.anuke.", "")).map_err(invalid)
}
fn integer(tags: &BTreeMap<String, String>, key: &str, default: i32) -> i32 {
    crate::arc::util::strings::parse_int(tags.get(key).map_or("", String::as_str), default)
}
fn float(tags: &BTreeMap<String, String>, key: &str, default: f32) -> f32 {
    crate::arc::util::strings::parse_float(tags.get(key).map_or("", String::as_str), default)
}
fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
