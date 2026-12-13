// Source: core/src/mindustry/game/Rules.java
// Source: core/src/mindustry/io/JsonIO.java
use super::{Rules, rules_collections::RuleSet};
use crate::{
    ContentId,
    content::ContentRegistry,
    ctype::{ContentRef, ContentType, ContentValue},
    type_::{ItemStackRef, ItemStackSeqRef, SectorId, WeatherEntry},
    world::{BlockStore, meta::AttributeRegistry},
};
use serde_json::{Map, Value};
use std::collections::HashSet;

macro_rules! scalar_fields {
    ($callback:ident, $rules:ident, $object:ident) => {
        $callback!($rules, $object,
            allow_edit_rules => "allowEditRules",
            infinite_resources => "infiniteResources",
            core_build_and_config => "coreBuildAndConfig",
            teams => "teams",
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
            unit_factory_activation_delay => "unitFactoryActivationDelay",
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
            initial_wave_spacing => "initialWaveSpacing",
            win_wave => "winWave",
            unit_cap => "unitCap",
            disable_unit_cap => "disableUnitCap",
            drag_multiplier => "dragMultiplier",
            env => "env",
            ambient_music => "ambientMusic",
            dark_music => "darkMusic",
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

macro_rules! write_scalars {
    ($rules:ident, $object:ident, $($field:ident => $name:literal,)*) => {
        $( $object.insert($name.to_owned(), serde_json::to_value(&$rules.$field).map_err(|e| e.to_string())?); )*
    }
}
macro_rules! read_scalars {
    ($rules:ident, $object:ident, $($field:ident => $name:literal,)*) => {
        $( if let Some(value) = $object.get($name) { $rules.$field = serde_json::from_value(value.clone()).map_err(|e| format!("Rules.{}: {e}", $name))?; } )*
    }
}

impl Rules {
    /// Arc Json.writeFields omits scalar prototype values. In a map tag,
    /// explicitly writing them would override the selected gamemode.
    pub fn map_rules_tag(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition,
    ) -> Result<String, String> {
        let mut value = self.to_json(registry, blocks, position)?;
        let defaults = Self::default();
        let mut prototype = Map::new();
        scalar_fields!(write_scalars, defaults, prototype);
        value.as_object_mut().unwrap().retain(|key, field| {
            !(field.is_boolean() || field.is_number()) || prototype.get(key) != Some(&*field)
        });
        serde_json::to_string(&value).map_err(|e| e.to_string())
    }

    pub fn to_json(&self, registry: &ContentRegistry, blocks: &BlockStore, position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition) -> Result<Value, String> {
        self.to_json_with_attributes(registry, blocks, &registry.attributes.read().unwrap(), position)
    }
    pub fn to_json_with_attributes(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
        attributes: &AttributeRegistry,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition,
    ) -> Result<Value, String> {
        let rules = self;
        let mut object = Map::new();
        scalar_fields!(write_scalars, rules, object);
        object.insert("defaultTeam".into(), self.default_team.into());
        object.insert("waveTeam".into(), self.wave_team.into());
        object.insert(
            "planet".into(),
            name(registry, ContentType::Planet, self.planet)?.into(),
        );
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
        object.insert(
            "spawns".into(),
            if self.spawns.is_null() {
                Value::Null
            } else {
                Value::Array(self.spawns.iter().map(|spawn| spawn.to_json(registry))
                    .collect::<Result<_, _>>()?)
            },
        );
        object.insert(
            "loadout".into(),
            if self.loadout.is_null() {
                Value::Null
            } else {
                Value::Array(self.loadout.borrow().iter()
                    .map(|stack| stack.as_ref().map_or(Value::Null, ItemStackRef::to_json))
                    .collect())
            },
        );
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
            object.insert(
                field.into(),
                object_set_json(
                    values
                        .borrow()
                        .iter()
                        .map(|reference| Value::from(blocks.resolve(reference).name.as_str()))
                        .collect(),
                ),
            );
        }
        object.insert(
            "bannedUnits".into(),
            object_set_json(
                self.banned_units
                    .borrow()
                    .iter()
                    .map(|reference| Value::from(registry.unit_name(reference)))
                    .collect(),
            ),
        );
        object.insert(
            "researched".into(),
            object_set_json(
                self.researched
                    .borrow()
                    .iter()
                    .map(|value| match value {
                        ContentValue::Block(reference) => {
                            Ok(Value::from(blocks.resolve(reference).name.as_str()))
                        }
                        ContentValue::Item(reference) => Ok(Value::from(reference.declared_name())),
                        ContentValue::Liquid(reference) => Ok(Value::from(reference.declared_name())),
                        ContentValue::Status(reference) => Ok(Value::from(reference.declared_name())),
                        ContentValue::Weather(reference) => Ok(Value::from(reference.declared_name())),
                        ContentValue::TeamEntry(reference) => Ok(Value::from(reference.declared_name())),
                        ContentValue::Unit(reference) => Ok(Value::from(registry.unit_name(reference))),
                        ContentValue::Other(key) => {
                            name(registry, key.content_type, key.id).map(Value::from)
                        }
                    })
                    .collect::<Result<_, _>>()?,
            ),
        );
        object.insert(
            "objectiveFlags".into(),
            object_set_json(self.objective_flags.borrow().iter().cloned().map(Value::String).collect()),
        );
        let mut limits = Map::new();
        for (block, &limit) in self.block_limits.borrow().iter() {
            limits.insert(blocks.resolve(block).name.clone(), limit.into());
        }
        object.insert("blockLimits".into(), Value::Object(limits));
        // Attributes.write visits Attribute.all in registration order.
        let mut values = Map::new();
        for attribute in &attributes.all {
            let amount = self.attributes.get(attribute.id);
            if amount != 0.0 {
                values.insert(attribute.name.clone(), amount.into());
            }
        }
        object.insert("attributes".into(), Value::Object(values));
        object.insert("objectives".into(), self.objectives.to_json(registry, blocks, position)?);
        if let Some(background) = &self.planet_background {
            object.insert(
                "planetBackground".into(),
                planet_to_json(background, registry)?,
            );
        }
        Ok(Value::Object(object))
    }

    pub fn from_json(value: &Value, registry: &ContentRegistry, read: &crate::io::json_io::JsonReadContext<'_>) -> Result<Self, String> {
        Self::from_json_with_attributes(value, registry, &registry.attributes.read().unwrap(), read)
    }
    pub fn from_json_base(
        base: Self,
        value: &Value,
        registry: &ContentRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<Self, String> {
        Self::from_json_base_with_attributes(base, value, registry, &registry.attributes.read().unwrap(), read)
    }
    pub fn from_json_with_attributes(
        value: &Value,
        registry: &ContentRegistry,
        attributes: &AttributeRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<Self, String> {
        Self::from_json_base_with_attributes(Self::default(), value, registry, attributes, read)
    }
    pub fn from_json_base_with_attributes(
        mut rules: Self,
        value: &Value,
        registry: &ContentRegistry,
        attributes: &AttributeRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<Self, String> {
        rules.read_json_fields_with_attributes(value, registry, attributes, read)?;
        Ok(rules)
    }
    /// Json.readField differs from readFields: an unknown requested field is an
    /// error. Only the selected field is decoded; untouched runtime references
    /// remain in this same Rules allocation.
    pub(crate) fn read_named_json_field(
        &mut self,
        name: &str,
        value: &Value,
        registry: &ContentRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<(), String> {
        macro_rules! named_scalar {
            ($rules:ident, $name:ident, $($field:ident => $json:literal,)*) => {
                if matches!($name, $($json)|*) {
                    return self.read_json_field(
                        name, value, registry, &registry.attributes.read().unwrap(), read,
                    );
                }
            };
        }
        scalar_fields!(named_scalar, rules, name);
        match name {
            "defaultTeam" | "waveTeam" | "planet" | "sector" | "spawns"
            | "loadout" | "weather" | "bannedBlocks" | "revealedBlocks"
            | "bannedUnits" | "researched" | "objectiveFlags" | "blockLimits"
            | "attributes" | "planetBackground" | "objectives" => self.read_json_field(
                name, value, registry, &registry.attributes.read().unwrap(), read,
            ),
            _ => Err(format!("Unknown Rules field: {name}")),
        }
    }

    pub(crate) fn read_json_fields(
        &mut self,
        value: &Value,
        registry: &ContentRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<(), String> {
        self.read_json_fields_with_attributes(value, registry, &registry.attributes.read().unwrap(), read)
    }
    fn read_json_fields_with_attributes(
        &mut self,
        value: &Value,
        registry: &ContentRegistry,
        attributes: &AttributeRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<(), String> {
        let fields = value.as_object().ok_or("Rules must be an object")?;
        for (name, value) in fields {
            self.read_json_field(name, value, registry, attributes, read)?;
        }
        Ok(())
    }
    fn read_json_field(
        &mut self,
        name: &str,
        value: &Value,
        registry: &ContentRegistry,
        attributes: &AttributeRegistry,
    read: &crate::io::json_io::JsonReadContext<'_>,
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
            rules.spawns = if value.is_null() {
                super::SpawnGroups::null()
            } else {
                array(value, "spawns")?.iter()
                    .map(|value| super::SpawnGroup::from_json(value, registry, read.unit_internal).map(super::SpawnGroupRef::new))
                    .collect::<Result<super::SpawnGroups, _>>()?
            };
        }
        if let Some(value) = object.get("loadout") {
            rules.loadout = if value.is_null() {
                ItemStackSeqRef::null()
            } else {
                ItemStackSeqRef::from_entries(array(value, "loadout")?.iter()
                    .map(|value| if value.is_null() { Ok(None) } else {
                        ItemStackRef::from_json(value, registry).map(Some)
                    }).collect::<Result<_, String>>()?)
            };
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
                read_content_set(value, "bannedUnits", ContentType::Unit, registry)?
                    .into_iter().map(|id| registry.unit_reference(id)).collect();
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
                .collect::<Result<RuleSet<ContentValue>, String>>()?;
        }
        if let Some(value) = object.get("objectiveFlags") {
            rules.objective_flags = object_set_values(value, "objectiveFlags")?
                .map(|value| serde_json::from_value(value.clone()).map_err(|error| {
                    format!("Rules.objectiveFlags: {error}")
                }))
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
            // Attributes.read asks JsonValue.getFloat(name, 0) only for
            // registered keys. Rules never register names from a saved map.
            let mut values = crate::world::blocks::Attributes::new(attributes.all.len());
            for attribute in &attributes.all {
                let child = value.as_object().and_then(|entries| entries.iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(&attribute.name))
                    .map(|(_, value)| value));
                let amount = match child {
                    Some(Value::Number(n)) => n.as_f64().unwrap() as f32,
                    Some(Value::Bool(flag)) => if *flag { 1.0 } else { 0.0 },
                    Some(Value::String(text)) => text.trim_matches(|c: char| c <= ' ')
                        .parse::<f32>().map_err(|_| format!("Invalid float '{text}'"))?,
                    _ => 0.0,
                };
                values.set(attribute.id, amount);
            }
            rules.attributes = values;
        }
        if let Some(value) = object.get("planetBackground") {
            rules.planet_background = if value.is_null() {
                None
            } else {
                Some(planet_from_json(value, registry)?)
            };
        }
        if let Some(value) = object.get("objectives") {
            rules.objectives = super::MapObjectives::from_json(value, registry, read)?;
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
        _ => return Err(format!("Rules.{field} must be an ObjectSet object or array")),
    };
    Ok(children.and_then(Value::as_array).into_iter().flatten().chain(
        children.and_then(Value::as_object).into_iter().flat_map(|fields| fields.values()),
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
) -> Result<RuleSet<ContentRef>, String> {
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
    let weather_name = weather
        .weather
        .map(|id| name(registry, ContentType::Weather, id))
        .transpose()?;
    Ok(serde_json::json!({
        "weather": weather_name,
        "minFrequency": weather.min_frequency, "maxFrequency": weather.max_frequency,
        "minDuration": weather.min_duration, "maxDuration": weather.max_duration,
        "cooldown": weather.cooldown, "intensity": weather.intensity, "always": weather.always,
    }))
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
    serde_json::json!({ "x": vector.x, "y": vector.y, "z": vector.z })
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
    Ok(serde_json::json!({
        "camPos": vector_to_json(background.cam_pos),
        "otherCamPos": background.other_cam_pos.map(vector_to_json),
        "otherCamAlpha": background.other_cam_alpha,
        "camUp": vector_to_json(background.cam_up), "camDir": vector_to_json(background.cam_dir),
        "planet": name(registry, ContentType::Planet, background.planet)?,
        "zoom": background.zoom, "uiAlpha": background.ui_alpha,
        "drawUi": background.draw_ui, "drawSkybox": background.draw_skybox,
    }))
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
