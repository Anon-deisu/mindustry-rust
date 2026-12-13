// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/SaveReadState.java
use super::{
    data::{Reads, Writes},
    json_io::JsonReadContext,
    json_reader,
    save_file_reader::{read_string_map, write_string_map},
};
use crate::{
    arc::math::Vec2,
    content::{ContentRegistry, Planets},
    ctype::{ContentRef, ContentType},
    entities::{UnitWorld, comp::Player},
    game::{GameState, GameStats, Rules, Waves, team::DERELICT},
    maps::Map,
    type_::{MapLocales, SectorId},
    world::{BlockStore, meta::env},
};
use std::{
    collections::{BTreeMap, HashMap},
    io::{self, Read, Write},
    path::Path,
};

pub struct MetaWriteControl<'a> {
    pub controlled_type: Option<ContentRef>,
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
    building_position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition,
) -> io::Result<BTreeMap<String, String>> {
    let tags = build_metadata(state, registry, blocks, context, building_position)?;
    write_string_map(output, &tags)?;
    Ok(tags)
}

/// Serializes the source metadata fields. The caller of this pure builder has already run write hooks.
pub fn build_metadata(
    state: &GameState,
    registry: &ContentRegistry,
    blocks: &BlockStore,
    context: &MetaWriteContext<'_>,
    building_position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition,
) -> io::Result<BTreeMap<String, String>> {
    let mut result = context.extra_tags.cloned().unwrap_or_default();
    let position = context
        .player
        .map_or(Vec2::ZERO, |player| Vec2::new(player.x, player.y));
    let controlled = if context.headless {
        None
    } else {
        context.control.as_ref().unwrap().controlled_type.as_ref()
    };
    let controlled = match controlled {
        Some(reference) => reference.declared_name(),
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
        ("mapname", state.map.name().to_owned()),
        ("wave", state.wave.to_string()),
        ("tick", state.tick.to_string()),
        ("wavetime", state.wavetime.to_string()),
        (
            "stats",
            serde_json::to_string(&state.stats.to_json(registry, blocks).map_err(invalid)?)
                .map_err(invalid)?,
        ),
        (
            "rules",
            // MapIO.writeMap supplies the editor tags and rewrites rules from
            // the live state. Both the catalog and this tag must keep presets.
            if !context.headless && context.extra_tags.is_some() {
                state.rules.borrow().map_rules_tag(registry, blocks, building_position)
            } else {
                super::json_io::write(&*state.rules.borrow(), registry, blocks, building_position)
            }.map_err(invalid)?,
        ),
        (
            "sectorPreset",
            context.sector_preset_name.unwrap_or("").to_owned(),
        ),
        (
            "locales",
            serde_json::to_string(&state.map_locales).map_err(invalid)?,
        ),
        (
            "mods",
            serde_json::to_string(context.mods).map_err(invalid)?,
        ),
        (
            "controlGroups",
            serde_json::to_string(&groups).map_err(invalid)?,
        ),
        ("width", context.width.to_string()),
        ("height", context.height.to_string()),
        ("viewpos", position.to_string()),
        ("controlledType", controlled.to_owned()),
        (
            "nocores",
            state
                .teams
                .cores(state.rules.borrow().default_team)
                .is_empty()
                .to_string(),
        ),
        (
            "playerteam",
            context
                .player
                .map_or(state.rules.borrow().default_team, |player| player.team)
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
    pub camera_position: &'a mut Vec2,
    pub controlled_type: &'a mut Option<ContentRef>,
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
        mut apply_planet_rules: impl FnMut(SectorId, &mut Rules, &ContentRegistry, &JsonReadContext<'_>) -> io::Result<()>,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> io::Result<()> {
        let Some(text) = &self.rule_string else {
            return Ok(());
        };
        state.rules = crate::game::RulesRef::new(super::json_io::read(text, registry, read).map_err(invalid)?);
        if state.rules.borrow().spawns.is_empty() {
            state.rules.borrow_mut().spawns = waves.get(registry).map_err(invalid)?;
        }
        if let Some(sector) = context_sector {
            state.rules.borrow_mut().sector = Some(sector);
            apply_planet_rules(sector, &mut state.rules.borrow_mut(), registry, read)?;
        }
        if state.rules.borrow().planet == Planets::SERPULO && state.rules.borrow().has_env(env::SCORCHING) {
            state.rules.borrow_mut().planet = Planets::EREKIR;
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
    apply_planet_rules: impl FnMut(SectorId, &mut Rules, &ContentRegistry, &JsonReadContext<'_>) -> io::Result<()>,
    world: &mut crate::core::World, units: &mut UnitWorld,
textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>,
) -> io::Result<(BTreeMap<String, String>, PendingRules)> {
    let tags = read_string_map(input)?;
    let pending = apply_metadata(
        &tags,
        state,
        registry,
        context,
        MetaSource::Save,
        client,
        waves,
        apply_planet_rules,
        world, units, textures,
    )?;
    Ok((tags, pending))
}

pub enum MetaSource {
    Save,
    Editor,
}

pub fn apply_metadata(
    tags: &BTreeMap<String, String>,
    state: &mut GameState,
    registry: &ContentRegistry,
    context: &MetaReadContext<'_>,
    source: MetaSource,
    client: Option<MetaReadClient<'_>>,
    waves: &mut Waves,
    apply_planet_rules: impl FnMut(SectorId, &mut Rules, &ContentRegistry, &JsonReadContext<'_>) -> io::Result<()>,
    world: &mut crate::core::World, units: &mut UnitWorld,
    textures: crate::graphics::objective_marker_renderer::MarkerReadTextures<'_>,
) -> io::Result<PendingRules> {
    // SaveIO.load starts with fresh rules. The editor has already checked that
    // the patch region is empty, so its rules can be applied here even on v13.
    let (wave_spacing, defer_rules) = match source {
        MetaSource::Save => (state.rules.borrow().wave_spacing, context.version >= 13),
        MetaSource::Editor => (Rules::default().wave_spacing, false),
    };
    state.wave = integer(tags, "wave", 0);
    state.wavetime = float(tags, "wavetime", wave_spacing);
    // The source reads a float even though GameState.tick is a double.
    state.tick = f64::from(float(tags, "tick", 0.0));
    state.stats = GameStats::from_json(
        &parse_json(tags.get("stats").map_or("{}", String::as_str))?,
        registry,
    )
    .map_err(invalid)?;
    state.map_locales = MapLocales::read_json(tags.get("locales").map_or("{}", String::as_str))
        .map_err(invalid)?;
    let pending = PendingRules {
        rule_string: Some(tags.get("rules").cloned().unwrap_or_else(|| "{}".into())),
    };
    if !defer_rules {
        pending.apply(
            state,
            registry,
            waves,
            context.context_sector,
            apply_planet_rules,
            &crate::io::json_io::JsonReadContext { building: &|position| world.current_build_ref(position), marker_textures: textures, unit_internal: &|reference| units.resolve_unit_type(reference).internal },
        )?;
        units.rules = state.rules.clone();
        world.processors.rules = state.rules.clone();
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
        ).map(|id| registry.unit_reference(id));
        let team = integer(tags, "playerteam", i32::from(state.rules.borrow().default_team)) as u8;
        if !client.network_client && team != DERELICT {
            client.player.set_team(team, world, units);
        }
        let groups: Option<Vec<Option<Vec<i32>>>> = serde_json::from_value(parse_json(
            tags.get("controlGroups").map_or("null", String::as_str),
        )?)
        .map_err(invalid)?;
        if let Some(groups) = groups {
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
