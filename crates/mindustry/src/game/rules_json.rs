// Source: core/src/mindustry/game/Rules.java
// Source: core/src/mindustry/io/JsonIO.java
use super::Rules;
use crate::{
    ContentId,
    content::ContentRegistry,
    ctype::{ContentRef, ContentType, ContentValue},
    type_::{ItemStack, SectorId, WeatherEntry},
    world::{BlockStore, meta::AttributeRegistry},
};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

macro_rules! scalar_fields {
    ($callback:ident, $rules:ident, $object:ident $(, $prototype:ident)?) => {
        $callback!($rules, $object, $($prototype,)?
            allow_edit_rules => "allowEditRules",
            infinite_resources => "infiniteResources",
            core_build_and_config => "coreBuildAndConfig",
            teams => "teams" [identity],
            wave_timer => "waveTimer",
            wave_sending => "waveSending",
            waves => "waves",
            air_use_spawns => "airUseSpawns",
            waves_spawn_at_cores => "wavesSpawnAtCores",
            pvp => "pvp",
            pvp_auto_pause => "pvpAutoPause",
            pause_disabled => "pauseDisabled",
            wait_enemies => "waitEnemies",
            attack_mode => "attackMode",
            editor => "editor",
            derelict_repair => "derelictRepair",
            can_game_over => "canGameOver",
            core_capture => "coreCapture",
            reactor_explosions => "reactorExplosions",
            possession_allowed => "possessionAllowed",
            schematics_allowed => "schematicsAllowed",
            damage_explosions => "damageExplosions",
            fire => "fire",
            random_wave_ai => "randomWaveAI",
            unit_payload_update => "unitPayloadUpdate",
            unit_payloads_explode => "unitPayloadsExplode",
            unit_cap_variable => "unitCapVariable",
            hide_spawns => "hideSpawns",
            solar_multiplier => "solarMultiplier",
            unit_build_speed_multiplier => "unitBuildSpeedMultiplier",
            unit_cost_multiplier => "unitCostMultiplier",
            unit_damage_multiplier => "unitDamageMultiplier",
            unit_health_multiplier => "unitHealthMultiplier",
            unit_crash_damage_multiplier => "unitCrashDamageMultiplier",
            unit_mine_speed_multiplier => "unitMineSpeedMultiplier",
            unit_factory_activation_delay => "unitFactoryActivationDelay" [float],
            ghost_blocks => "ghostBlocks",
            show_other_team_pings => "showOtherTeamPings",
            logic_unit_control => "logicUnitControl",
            logic_unit_build => "logicUnitBuild",
            logic_unit_deconstruct => "logicUnitDeconstruct",
            world_processor_player_link => "worldProcessorPlayerLink",
            allow_edit_world_processors => "allowEditWorldProcessors",
            disable_world_processors => "disableWorldProcessors",
            block_health_multiplier => "blockHealthMultiplier",
            block_damage_multiplier => "blockDamageMultiplier",
            build_cost_multiplier => "buildCostMultiplier",
            build_speed_multiplier => "buildSpeedMultiplier",
            deconstruct_refund_multiplier => "deconstructRefundMultiplier",
            objective_timer_multiplier => "objectiveTimerMultiplier",
            enemy_core_build_radius => "enemyCoreBuildRadius",
            polygon_core_protection => "polygonCoreProtection",
            place_range_check => "placeRangeCheck",
            cleanup_dead_teams => "cleanupDeadTeams",
            only_deposit_core => "onlyDepositCore",
            allow_core_unloaders => "allowCoreUnloaders",
            item_deposit_cooldown => "itemDepositCooldown",
            core_destroy_clear => "coreDestroyClear",
            hide_banned_blocks => "hideBannedBlocks",
            allow_environment_deconstruct => "allowEnvironmentDeconstruct",
            instant_build => "instantBuild",
            block_whitelist => "blockWhitelist",
            unit_whitelist => "unitWhitelist",
            drop_zone_radius => "dropZoneRadius",
            wave_spacing => "waveSpacing",
            initial_wave_spacing => "initialWaveSpacing" [float],
            win_wave => "winWave",
            unit_cap => "unitCap",
            disable_unit_cap => "disableUnitCap",
            drag_multiplier => "dragMultiplier",
            env => "env",
            ambient_music => "ambientMusic" [optional],
            dark_music => "darkMusic" [optional],
            always_play_music => "alwaysPlayMusic",
            disable_music => "disableMusic",
            music_volume => "musicVolume",
            fog => "fog",
            static_fog => "staticFog",
            static_color => "staticColor",
            dynamic_color => "dynamicColor",
            lighting => "lighting",
            ambient_light => "ambientLight",
            unit_light => "unitLight",
            cloud_color => "cloudColor",
            mode_name => "modeName",
            mission => "mission",
            core_incinerates => "coreIncinerates",
            border_darkness => "borderDarkness",
            limit_map_area => "limitMapArea",
            limit_x => "limitX",
            limit_y => "limitY",
            limit_width => "limitWidth",
            limit_height => "limitHeight",
            disable_outside_area => "disableOutsideArea",
            tags => "tags",
            custom_background_callback => "customBackgroundCallback",
            background_texture => "backgroundTexture",
            background_speed => "backgroundSpeed",
            background_scl => "backgroundScl",
            background_offset_x => "backgroundOffsetX",
            background_offset_y => "backgroundOffsetY",
            allow_logic_data => "allowLogicData",
        );
    }
}

// Arc Json.writeFields compares fields to a fresh, no-argument prototype.
// An omitted field inherits the mode or map value in JsonIO.read(base, ...).
// Float.equals distinguishes signed zero, relevant for a zero prototype.
macro_rules! differs {
    ($rules:ident, $prototype:ident, $field:ident [identity]) => { true };
    ($rules:ident, $prototype:ident, $field:ident [optional]) => { $rules.$field.is_some() };
    ($rules:ident, $prototype:ident, $field:ident [float]) => {
        $rules.$field.to_bits() != $prototype.$field.to_bits()
    };
    ($rules:ident, $prototype:ident, $field:ident) => {
        $rules.$field != $prototype.$field
    };
}

macro_rules! write_scalars {
    ($rules:ident, $object:ident, $prototype:ident, $($field:ident => $name:literal $([$kind:ident])?,)*) => {
        $(
            if differs!($rules, $prototype, $field $([$kind])?) {
                $object.insert($name.to_owned(), serde_json::to_value(&$rules.$field).map_err(|e| e.to_string())?);
            }
        )*
    }
}
macro_rules! read_scalars {
    ($rules:ident, $object:ident, $($field:ident => $name:literal $([$kind:ident])?,)*) => {
        $( if let Some(value) = $object.get($name) { $rules.$field = serde_json::from_value(value.clone()).map_err(|e| format!("Rules.{}: {e}", $name))?; } )*
    }
}

impl Rules {
    pub fn to_json(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<Value, String> {
        // JsonIO uses the process-wide Attribute.all table.  The Rust
        // registry owns that same table so mod declared attributes must be
        // included when rules are persisted.
        let attributes = registry.attributes();
        self.to_json_with_attributes(registry, blocks, &attributes)
    }
    pub fn to_json_with_attributes(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        attributes: &AttributeRegistry,
    ) -> Result<Value, String> {
        let rules = self;
        let prototype = Self::default();
        let mut object = Map::new();
        scalar_fields!(write_scalars, rules, object, prototype);
        write_scalars!(rules, object, prototype,
            default_team => "defaultTeam",
            wave_team => "waveTeam",
        );
        if self.planet != prototype.planet {
            object.insert(
                "planet".into(),
                name(registry, ContentType::Planet, self.planet)?.into(),
            );
        }
        // JsonIO's Sector serializer expects a planet-index string, not null.
        if let Some(sector) = self.sector {
            object.insert(
                "sector".into(),
                format!(
                    "{}-{}",
                    name(registry, ContentType::Planet, sector.planet)?,
                    sector.id
                )
                .into(),
            );
        }
        if !self.spawns.is_empty() {
            object.insert(
                "spawns".into(),
                Value::Array(
                    self.spawns
                        .iter()
                        .map(|spawn| spawn.to_json(registry))
                        .collect::<Result<_, _>>()?,
                ),
            );
        }
        if self.loadout != prototype.loadout {
            object.insert(
                "loadout".into(),
                Value::Array(
                    self.loadout
                        .iter()
                        .map(|stack| stack.to_json(registry))
                        .collect::<Result<_, _>>()?,
                ),
            );
        }
        if !self.weather.is_empty() {
            object.insert(
                "weather".into(),
                Value::Array(
                    self.weather
                        .iter()
                        .map(|weather| weather_to_json(weather, registry))
                        .collect::<Result<_, _>>()?,
                ),
            );
        }
        for (field, values) in [
            ("bannedBlocks", &self.banned_blocks),
            ("revealedBlocks", &self.revealed_blocks),
        ] {
            if values.is_empty() {
                continue;
            }
            object.insert(
                field.into(),
                object_set_json(
                    values
                        .iter()
                        .map(|reference| Value::from(blocks.resolve(reference).name.as_str()))
                        .collect(),
                ),
            );
        }
        if !self.banned_units.is_empty() {
            object.insert(
                "bannedUnits".into(),
                object_set_json(
                    self.banned_units
                        .iter()
                        .map(|&id| name(registry, ContentType::Unit, id).map(Value::from))
                        .collect::<Result<_, _>>()?,
                ),
            );
        }
        if !self.researched.is_empty() {
            object.insert(
                "researched".into(),
                object_set_json(
                    self.researched
                        .iter()
                        .map(|value| match value {
                            ContentValue::Block(reference) => {
                                Ok(Value::from(blocks.resolve(reference).name.as_str()))
                            }
                            ContentValue::Other(key) => {
                                name(registry, key.content_type, key.id).map(Value::from)
                            }
                        })
                        .collect::<Result<_, _>>()?,
                ),
            );
        }
        if !self.objective_flags.is_empty() {
            object.insert(
                "objectiveFlags".into(),
                object_set_json(
                    self.objective_flags
                        .iter()
                        .cloned()
                        .map(Value::String)
                        .collect(),
                ),
            );
        }
        if !self.block_limits.is_empty() {
            let mut limits = Map::new();
            for (block, &limit) in &self.block_limits {
                limits.insert(blocks.resolve(block).name.clone(), limit.into());
            }
            object.insert("blockLimits".into(), Value::Object(limits));
        }
        // TeamRules, Attributes and MapObjectives use identity equality in Java;
        // all three are written even when empty.
        let names: Vec<&str> = attributes
            .all
            .iter()
            .map(|attribute| attribute.name.as_str())
            .collect();
        object.insert(
            "attributes".into(),
            serde_json::to_value(self.attributes.clone().write_values(&names))
                .map_err(|e| e.to_string())?,
        );
        object.insert(
            "objectives".into(),
            self.objectives.to_json(registry, blocks)?,
        );
        if let Some(background) = &self.planet_background {
            object.insert("planetBackground".into(), planet_to_json(background, registry)?);
        }
        Ok(Value::Object(object))
    }

    pub fn from_json(value: &Value, registry: &ContentRegistry) -> Result<Self, String> {
        let attributes = registry.attributes();
        Self::from_json_with_attributes(value, registry, &attributes)
    }
    pub fn from_json_base(
        base: Self,
        value: &Value,
        registry: &ContentRegistry,
    ) -> Result<Self, String> {
        let attributes = registry.attributes();
        Self::from_json_base_with_attributes(base, value, registry, &attributes)
    }
    pub fn from_json_with_attributes(
        value: &Value,
        registry: &ContentRegistry,
        attributes: &AttributeRegistry,
    ) -> Result<Self, String> {
        Self::from_json_base_with_attributes(Self::default(), value, registry, attributes)
    }
    pub fn from_json_base_with_attributes(
        mut rules: Self,
        value: &Value,
        registry: &ContentRegistry,
        attributes: &AttributeRegistry,
    ) -> Result<Self, String> {
        rules.read_json_fields_with_attributes(value, registry, attributes)?;
        Ok(rules)
    }
    pub(crate) fn read_json_fields(
        &mut self,
        value: &Value,
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        let attributes = registry.attributes();
        self.read_json_fields_with_attributes(value, registry, &attributes)
    }
    fn read_json_fields_with_attributes(
        &mut self,
        value: &Value,
        registry: &ContentRegistry,
        attributes: &AttributeRegistry,
    ) -> Result<(), String> {
        let fields = value.as_object().ok_or("Rules must be an object")?;
        for (name, value) in fields {
            self.read_json_field(name, value, registry, attributes)?;
        }
        Ok(())
    }
    fn read_json_field(
        &mut self,
        name: &str,
        value: &Value,
        registry: &ContentRegistry,
        attributes: &AttributeRegistry,
    ) -> Result<(), String> {
        let rules = self;
        let object = RuleJsonField { name, value };
        scalar_fields!(read_scalars, rules, object);
        if let Some(value) = object.get("defaultTeam") {
            rules.default_team =
                serde_json::from_value::<i32>(value.clone()).map_err(|e| e.to_string())? as u8;
        }
        if let Some(value) = object.get("waveTeam") {
            rules.wave_team =
                serde_json::from_value::<i32>(value.clone()).map_err(|e| e.to_string())? as u8;
        }
        if let Some(value) = object.get("planet") {
            if value.is_null() {
                rules.planet = crate::content::Planets::SERPULO;
            } else {
                let planet_name = value
                    .as_str()
                    .ok_or("Rules.planet must be a content name")?;
                rules.planet = registry
                    .id(ContentType::Planet, planet_name)
                    .or_else(|| registry.id(ContentType::Planet, "serpulo"))
                    .ok_or("Planet registry has no serpulo")?;
            }
        }
        if let Some(value) = object.get("sector") {
            rules.sector = if value.is_null() {
                None
            } else {
                let value = value
                    .as_str()
                    .ok_or("Rules.sector must be a planet-sector string")?;
                let (planet_name, index) = value
                    .rsplit_once('-')
                    .ok_or("Rules.sector must contain a planet and index")?;
                Some(SectorId {
                    planet: registry
                        .id(ContentType::Planet, planet_name)
                        .ok_or_else(|| format!("Unknown planet {planet_name}"))?,
                    id: index.parse::<i32>().map_err(|e| e.to_string())?,
                })
            };
        }
        if let Some(value) = object.get("spawns") {
            rules.spawns = array(value, "spawns")?
                .iter()
                .map(|value| super::SpawnGroup::from_json(value, registry))
                .collect::<Result<_, _>>()?;
        }
        if let Some(value) = object.get("loadout") {
            rules.loadout = array(value, "loadout")?
                .iter()
                .map(|value| ItemStack::from_json(value, registry))
                .collect::<Result<_, _>>()?;
        }
        if let Some(value) = object.get("weather") {
            rules.weather = array(value, "weather")?
                .iter()
                .map(|value| weather_from_json(value, registry))
                .collect::<Result<_, _>>()?;
        }
        for (field, values) in [
            ("bannedBlocks", &mut rules.banned_blocks),
            ("revealedBlocks", &mut rules.revealed_blocks),
        ] {
            if let Some(value) = object.get(field) {
                *values = read_block_set(value, field, registry)?;
            }
        }
        if let Some(value) = object.get("bannedUnits") {
            rules.banned_units =
                read_content_set(value, "bannedUnits", ContentType::Unit, registry)?;
        }
        if let Some(value) = object.get("researched") {
            rules.researched = object_set_values(value, "researched")?
                .map(|value| {
                    let value = value
                        .as_str()
                        .ok_or("Rules.researched entries must be content names")?;
                    registry
                        .by_name_value(value)
                        .ok_or_else(|| format!("Unknown research content {value}"))
                })
                .collect::<Result<HashSet<ContentValue>, String>>()?;
        }
        if let Some(value) = object.get("objectiveFlags") {
            rules.objective_flags = object_set_values(value, "objectiveFlags")?
                .map(|value| {
                    serde_json::from_value(value.clone())
                        .map_err(|error| format!("Rules.objectiveFlags: {error}"))
                })
                .collect::<Result<_, _>>()?;
        }
        if let Some(value) = object.get("blockLimits") {
            let entries = value
                .as_object()
                .ok_or("Rules.blockLimits must be an object")?;
            rules.block_limits = entries
                .iter()
                .map(|(block, value)| {
                    Ok((
                        registry.block_reference(read_block_id(registry, block)),
                        serde_json::from_value(value.clone()).map_err(|e| e.to_string())?,
                    ))
                })
                .collect::<Result<_, String>>()?;
        }
        if let Some(value) = object.get("attributes") {
            let values: BTreeMap<String, f32> =
                serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
            let names: Vec<&str> = attributes
                .all
                .iter()
                .map(|attribute| attribute.name.as_str())
                .collect();
            rules.attributes.read_values(&names, &values);
        }
        if let Some(value) = object.get("planetBackground") {
            rules.planet_background = if value.is_null() {
                None
            } else {
                Some(planet_from_json(value, registry)?)
            };
        }
        if let Some(value) = object.get("objectives") {
            rules.objectives = super::MapObjectives::from_json(value, registry)?;
        }
        Ok(())
    }
}

// A borrowed single-field view keeps readFields order without copying JSON or
// serializing any untouched runtime fields through the current registry.
struct RuleJsonField<'a> {
    name: &'a str,
    value: &'a Value,
}
impl<'a> RuleJsonField<'a> {
    fn get(&self, name: &str) -> Option<&'a Value> {
        (self.name == name).then_some(self.value)
    }
}

fn name(registry: &ContentRegistry, kind: ContentType, id: ContentId) -> Result<&str, String> {
    registry
        .name(kind, id)
        .ok_or_else(|| format!("Unknown {kind} ID {id}"))
}
fn array<'a>(value: &'a Value, field: &str) -> Result<&'a Vec<Value>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("Rules.{field} must be an array"))
}
// Arc Json.writeValue(ObjectSet) writes an object with a values child array.
fn object_set_json(values: Vec<Value>) -> Value {
    let mut object = Map::new();
    object.insert("values".into(), Value::Array(values));
    Value::Object(object)
}

// Json.readValue(ObjectSet) also accepts a bare array. The object branch uses
// JsonValue.getChild("values"): iterate its children, including object members;
// an absent/scalar values member has no children. A bare scalar is not a set.
fn object_set_values<'a>(
    value: &'a Value,
    field: &str,
) -> Result<impl Iterator<Item = &'a Value>, String> {
    let children = match value {
        Value::Array(_) => Some(value),
        Value::Object(fields) => fields.get("values"),
        _ => {
            return Err(format!(
                "Rules.{field} must be an ObjectSet object or array"
            ));
        }
    };
    Ok(children
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .chain(
            children
                .and_then(Value::as_object)
                .into_iter()
                .flat_map(|fields| fields.values()),
        ))
}

fn read_content_set(
    value: &Value,
    field: &str,
    kind: ContentType,
    registry: &ContentRegistry,
) -> Result<HashSet<ContentId>, String> {
    object_set_values(value, field)?
        .map(|value| {
            let name = value
                .as_str()
                .ok_or_else(|| format!("Rules.{field} entries must be content names"))?;
            Ok(registry.id(kind, name).unwrap_or(0))
        })
        .collect()
}
fn read_block_set(
    value: &Value,
    field: &str,
    registry: &ContentRegistry,
) -> Result<HashSet<ContentRef>, String> {
    object_set_values(value, field)?
        .map(|value| {
            let name = value
                .as_str()
                .ok_or_else(|| format!("Rules.{field} entries must be content names"))?;
            Ok(registry.block_reference(read_block_id(registry, name)))
        })
        .collect()
}
fn read_block_id(registry: &ContentRegistry, name: &str) -> ContentId {
    registry
        .id(ContentType::Block, name)
        .or_else(|| {
            registry.id(
                ContentType::Block,
                crate::io::save_file_reader::map_fallback(name),
            )
        })
        .unwrap_or(0)
}
fn weather_to_json(weather: &WeatherEntry, registry: &ContentRegistry) -> Result<Value, String> {
    let prototype = WeatherEntry::default();
    let mut object = Map::new();
    if weather.weather != prototype.weather {
        let weather_name = weather
            .weather
            .map(|id| name(registry, ContentType::Weather, id))
            .transpose()?;
        object.insert("weather".into(), weather_name.into());
    }
    write_scalars!(weather, object, prototype,
        min_frequency => "minFrequency" [float],
        max_frequency => "maxFrequency" [float],
        min_duration => "minDuration" [float],
        max_duration => "maxDuration" [float],
        cooldown => "cooldown" [float],
        intensity => "intensity",
        always => "always",
    );
    Ok(Value::Object(object))
}
fn weather_from_json(value: &Value, registry: &ContentRegistry) -> Result<WeatherEntry, String> {
    let object = value.as_object().ok_or("Weather entry must be an object")?;
    let mut weather = WeatherEntry::default();
    if let Some(value) = object.get("weather") {
        weather.weather = if value.is_null() {
            None
        } else {
            let name = value.as_str().ok_or("Weather must be a content name")?;
            registry.id(ContentType::Weather, name)
        };
    }
    read_scalars!(weather, object, min_frequency => "minFrequency", max_frequency => "maxFrequency", min_duration => "minDuration", max_duration => "maxDuration", cooldown => "cooldown", intensity => "intensity", always => "always",);
    Ok(weather)
}

fn vector_to_json(vector: crate::arc::math::Vec3) -> Value {
    let mut object = Map::new();
    for (key, value) in [("x", vector.x), ("y", vector.y), ("z", vector.z)] {
        if value.to_bits() != 0 {
            object.insert(key.into(), value.into());
        }
    }
    Value::Object(object)
}
fn vector_from_json(value: &Value) -> Result<crate::arc::math::Vec3, String> {
    let object = value.as_object().ok_or("Vec3 must be an object")?;
    let mut vector = crate::arc::math::Vec3::default();
    read_scalars!(vector, object, x => "x", y => "y", z => "z",);
    Ok(vector)
}
fn planet_to_json(
    background: &crate::graphics::g3d::PlanetParams,
    registry: &ContentRegistry,
) -> Result<Value, String> {
    let prototype = crate::graphics::g3d::PlanetParams::default();
    let mut object = Map::new();
    if background.cam_pos != prototype.cam_pos {
        object.insert("camPos".into(), vector_to_json(background.cam_pos));
    }
    if let Some(other) = background.other_cam_pos {
        object.insert("otherCamPos".into(), vector_to_json(other));
    }
    write_scalars!(background, object, prototype,
        other_cam_alpha => "otherCamAlpha" [float],
    );
    if background.cam_up != prototype.cam_up {
        object.insert("camUp".into(), vector_to_json(background.cam_up));
    }
    if background.cam_dir != prototype.cam_dir {
        object.insert("camDir".into(), vector_to_json(background.cam_dir));
    }
    if background.planet != prototype.planet {
        object.insert(
            "planet".into(),
            name(registry, ContentType::Planet, background.planet)?.into(),
        );
    }
    write_scalars!(background, object, prototype,
        zoom => "zoom",
        ui_alpha => "uiAlpha",
        draw_ui => "drawUi",
        draw_skybox => "drawSkybox",
    );
    Ok(Value::Object(object))
}
fn planet_from_json(
    value: &Value,
    registry: &ContentRegistry,
) -> Result<crate::graphics::g3d::PlanetParams, String> {
    let object = value.as_object().ok_or("PlanetParams must be an object")?;
    let mut background = crate::graphics::g3d::PlanetParams::default();
    read_scalars!(background, object, other_cam_alpha => "otherCamAlpha", zoom => "zoom", ui_alpha => "uiAlpha", draw_ui => "drawUi", draw_skybox => "drawSkybox",);
    if let Some(value) = object.get("camPos") {
        background.cam_pos = vector_from_json(value)?;
    }
    if let Some(value) = object.get("camUp") {
        background.cam_up = vector_from_json(value)?;
    }
    if let Some(value) = object.get("camDir") {
        background.cam_dir = vector_from_json(value)?;
    }
    if let Some(value) = object.get("otherCamPos") {
        background.other_cam_pos = if value.is_null() {
            None
        } else {
            Some(vector_from_json(value)?)
        };
    }
    if let Some(value) = object.get("planet") {
        let name = value
            .as_str()
            .ok_or("PlanetParams.planet must be a content name")?;
        background.planet = registry
            .id(ContentType::Planet, name)
            .or_else(|| registry.id(ContentType::Planet, "serpulo"))
            .ok_or("Planet registry has no serpulo")?;
    }
    Ok(background)
}
