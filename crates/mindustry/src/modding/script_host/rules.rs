// Source: core/src/mindustry/game/Rules.java
// RulesLoadEvent and Vars.state.rules expose the same live Rules instance.
use super::{EventObject, GameHost, HostError, HostValue, bool_value, number_value, renderer};
use crate::{TeamId, ctype::ContentType, game::{Rules, TeamRule}};

trait Scalar {
    fn read(&self) -> HostValue;
    fn write(&mut self, value: HostValue) -> Result<(), HostError>;
}
impl Scalar for bool {
    fn read(&self) -> HostValue {
        HostValue::Bool(*self)
    }
    fn write(&mut self, value: HostValue) -> Result<(), HostError> {
        *self = bool_value(value)?;
        Ok(())
    }
}
impl Scalar for i32 {
    fn read(&self) -> HostValue {
        HostValue::Number((*self).into())
    }
    fn write(&mut self, value: HostValue) -> Result<(), HostError> {
        *self = number_value(value)? as i32;
        Ok(())
    }
}
impl Scalar for f32 {
    fn read(&self) -> HostValue {
        HostValue::Number((*self).into())
    }
    fn write(&mut self, value: HostValue) -> Result<(), HostError> {
        *self = number_value(value)? as f32;
        Ok(())
    }
}
impl Scalar for TeamId {
    fn read(&self) -> HostValue {
        GameHost::team_value(*self)
    }
    fn write(&mut self, value: HostValue) -> Result<(), HostError> {
        *self = GameHost::team(value)?;
        Ok(())
    }
}
impl Scalar for Option<String> {
    fn read(&self) -> HostValue {
        self.clone().map_or(HostValue::Null, HostValue::String)
    }
    fn write(&mut self, value: HostValue) -> Result<(), HostError> {
        *self = renderer::nullable_string(value)?;
        Ok(())
    }
}

macro_rules! team_rule_access {
    ($($field:ident: $ty:ident = $default:expr => $key:literal,)*) => {
        pub(super) fn team_get(rule: &TeamRule, name: &str) -> Result<HostValue, HostError> {
            Ok(match name {
                $($key => Scalar::read(&rule.$field),)*
                _ => return Err(HostError::new(format!("Unknown TeamRule field '{name}'"))),
            })
        }
        pub(super) fn team_set(rule: &mut TeamRule, name: &str, value: HostValue) -> Result<(), HostError> {
            match name {
                $($key => Scalar::write(&mut rule.$field, value),)*
                _ => Err(HostError::new(format!("Unknown TeamRule field '{name}'"))),
            }
        }
    };
}
crate::game::rules::team_rule_fields!(team_rule_access);

macro_rules! rule_fields {
    ($($name:literal => $field:ident,)*) => {
        pub(super) fn get(rules:&Rules, name:&str) -> Result<HostValue, HostError> {
            Ok(match name {
                $($name => Scalar::read(&rules.$field),)*
                "sector" => rules.sector.map_or(HostValue::Null, EventObject::sector),
                "planet" => GameHost::content(ContentType::Planet, rules.planet),
                _ => return Err(HostError::new(format!("Unknown Rules field '{name}'"))),
            })
        }
        pub(super) fn set(rules:&mut Rules,name:&str,value:HostValue)->Result<(),HostError>{
            match name {
                $($name => Scalar::write(&mut rules.$field, value),)*
                "planet" => {
                    let HostValue::Object(planet) = value else {return Err(HostError::new("Expected Planet"));};
                    let (ContentType::Planet,id) = GameHost::parse_content(&planet)? else {return Err(HostError::new("Expected Planet"));};
                    rules.planet = id;
                    Ok(())
                }
                _ => Err(HostError::new(format!("Unknown Rules field '{name}'"))),
            }
        }
    };
}
rule_fields! {
    "allowEditRules" => allow_edit_rules,
    "infiniteResources" => infinite_resources,
    "coreBuildAndConfig" => core_build_and_config,
    "waveTimer" => wave_timer,
    "waveSending" => wave_sending,
    "waves" => waves,
    "airUseSpawns" => air_use_spawns,
    "wavesSpawnAtCores" => waves_spawn_at_cores,
    "pvp" => pvp,
    "pvpAutoPause" => pvp_auto_pause,
    "pauseDisabled" => pause_disabled,
    "waitEnemies" => wait_enemies,
    "attackMode" => attack_mode,
    "editor" => editor,
    "derelictRepair" => derelict_repair,
    "canGameOver" => can_game_over,
    "coreCapture" => core_capture,
    "reactorExplosions" => reactor_explosions,
    "possessionAllowed" => possession_allowed,
    "schematicsAllowed" => schematics_allowed,
    "damageExplosions" => damage_explosions,
    "fire" => fire,
    "randomWaveAI" => random_wave_ai,
    "unitPayloadUpdate" => unit_payload_update,
    "unitPayloadsExplode" => unit_payloads_explode,
    "unitCapVariable" => unit_cap_variable,
    "hideSpawns" => hide_spawns,
    "solarMultiplier" => solar_multiplier,
    "unitBuildSpeedMultiplier" => unit_build_speed_multiplier,
    "unitCostMultiplier" => unit_cost_multiplier,
    "unitDamageMultiplier" => unit_damage_multiplier,
    "unitHealthMultiplier" => unit_health_multiplier,
    "unitCrashDamageMultiplier" => unit_crash_damage_multiplier,
    "unitMineSpeedMultiplier" => unit_mine_speed_multiplier,
    "unitFactoryActivationDelay" => unit_factory_activation_delay,
    "ghostBlocks" => ghost_blocks,
    "showOtherTeamPings" => show_other_team_pings,
    "logicUnitControl" => logic_unit_control,
    "logicUnitBuild" => logic_unit_build,
    "logicUnitDeconstruct" => logic_unit_deconstruct,
    "worldProcessorPlayerLink" => world_processor_player_link,
    "allowEditWorldProcessors" => allow_edit_world_processors,
    "disableWorldProcessors" => disable_world_processors,
    "blockHealthMultiplier" => block_health_multiplier,
    "blockDamageMultiplier" => block_damage_multiplier,
    "buildCostMultiplier" => build_cost_multiplier,
    "buildSpeedMultiplier" => build_speed_multiplier,
    "deconstructRefundMultiplier" => deconstruct_refund_multiplier,
    "objectiveTimerMultiplier" => objective_timer_multiplier,
    "enemyCoreBuildRadius" => enemy_core_build_radius,
    "polygonCoreProtection" => polygon_core_protection,
    "placeRangeCheck" => place_range_check,
    "cleanupDeadTeams" => cleanup_dead_teams,
    "onlyDepositCore" => only_deposit_core,
    "allowCoreUnloaders" => allow_core_unloaders,
    "itemDepositCooldown" => item_deposit_cooldown,
    "coreDestroyClear" => core_destroy_clear,
    "hideBannedBlocks" => hide_banned_blocks,
    "allowEnvironmentDeconstruct" => allow_environment_deconstruct,
    "instantBuild" => instant_build,
    "blockWhitelist" => block_whitelist,
    "unitWhitelist" => unit_whitelist,
    "dropZoneRadius" => drop_zone_radius,
    "waveSpacing" => wave_spacing,
    "initialWaveSpacing" => initial_wave_spacing,
    "winWave" => win_wave,
    "unitCap" => unit_cap,
    "disableUnitCap" => disable_unit_cap,
    "dragMultiplier" => drag_multiplier,
    "env" => env,
    "alwaysPlayMusic" => always_play_music,
    "disableMusic" => disable_music,
    "musicVolume" => music_volume,
    "fog" => fog,
    "staticFog" => static_fog,
    "lighting" => lighting,
    "unitLight" => unit_light,
    "defaultTeam" => default_team,
    "waveTeam" => wave_team,
    "modeName" => mode_name,
    "mission" => mission,
    "coreIncinerates" => core_incinerates,
    "borderDarkness" => border_darkness,
    "limitMapArea" => limit_map_area,
    "limitX" => limit_x,
    "limitY" => limit_y,
    "limitWidth" => limit_width,
    "limitHeight" => limit_height,
    "disableOutsideArea" => disable_outside_area,
    "customBackgroundCallback" => custom_background_callback,
    "backgroundTexture" => background_texture,
    "backgroundSpeed" => background_speed,
    "backgroundScl" => background_scl,
    "backgroundOffsetX" => background_offset_x,
    "backgroundOffsetY" => background_offset_y,
    "allowLogicData" => allow_logic_data,
}
