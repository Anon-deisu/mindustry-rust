// Source: core/src/mindustry/type/Planet.java, SectorPreset.java and Sector.java
mod fields;

use super::patch_fields::{Field, PatchObject, unlockable_field};
use crate::{
    ctype::ContentType,
    game::{CampaignRules, SectorInfo},
    maps::{generators::PlanetGenerator, planet::ErekirPlanetGenerator},
    type_::{ItemSeq, Planet, PlanetGeneratorKind, Sector, SectorPreset, SectorRect},
};
pub(crate) use fields::{CampaignField, CampaignSnapshot};
pub(super) use fields::{read_replacements, read_unlockables};
use std::cell::RefMut;

impl PatchObject for Planet {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "position" => Field::Object(&mut self.position),
            "generator" => Field::Campaign(CampaignField::Generator(
                &mut self.generator,
                &mut self.generator_loadout,
            )),
            "data" => Field::Campaign(CampaignField::Data(&mut self.data)),
            "sectors" => Field::Object(&mut self.sectors),
            "orbitSpacing" => Field::F32(&mut self.orbit_spacing),
            "radius" => Field::F32(&mut self.radius),
            "camRadius" => Field::F32(&mut self.cam_radius),
            "minZoom" => Field::F32(&mut self.min_zoom),
            "maxZoom" => Field::F32(&mut self.max_zoom),
            "drawOrbit" => Field::Bool(&mut self.draw_orbit),
            "atmosphereRadIn" => Field::F32(&mut self.atmosphere_rad_in),
            "atmosphereRadOut" => Field::F32(&mut self.atmosphere_rad_out),
            "clipRadius" => Field::F32(&mut self.clip_radius),
            "orbitRadius" => Field::F32(&mut self.orbit_radius),
            "totalRadius" => Field::F32(&mut self.total_radius),
            "orbitTime" => Field::F32(&mut self.orbit_time),
            "rotateTime" => Field::F32(&mut self.rotate_time),
            "orbitOffset" => Field::F32(&mut self.orbit_offset),
            "sectorApproxRadius" => Field::F32(&mut self.sector_approx_radius),
            "tidalLock" => Field::Bool(&mut self.tidal_lock),
            "accessible" => Field::Bool(&mut self.accessible),
            "defaultEnv" => Field::I32(&mut self.default_env),
            "updateLighting" => Field::Bool(&mut self.update_lighting),
            "lightSrcFrom" => Field::F32(&mut self.light_src_from),
            "lightSrcTo" => Field::F32(&mut self.light_src_to),
            "lightDstFrom" => Field::F32(&mut self.light_dst_from),
            "lightDstTo" => Field::F32(&mut self.light_dst_to),
            "startSector" => Field::I32(&mut self.start_sector),
            "sectorSeed" => Field::I32(&mut self.sector_seed),
            "launchCapacityMultiplier" => Field::F32(&mut self.launch_capacity_multiplier),
            "bloom" => Field::Bool(&mut self.bloom),
            "visible" => Field::Bool(&mut self.visible),
            "hasAtmosphere" => Field::Bool(&mut self.has_atmosphere),
            "allowLaunchSchematics" => Field::Bool(&mut self.allow_launch_schematics),
            "allowLaunchLoadout" => Field::Bool(&mut self.allow_launch_loadout),
            "allowSectorInvasion" => Field::Bool(&mut self.allow_sector_invasion),
            "allowLegacyLaunchPads" => Field::Bool(&mut self.allow_legacy_launch_pads),
            "clearSectorOnLose" => Field::Bool(&mut self.clear_sector_on_lose),
            "enemyBuildSpeedMultiplier" => Field::F32(&mut self.enemy_build_speed_multiplier),
            "enemyFactoryActivationDelay" => Field::F32(&mut self.enemy_factory_activation_delay),
            "enemyInfiniteItems" => Field::Bool(&mut self.enemy_infinite_items),
            "enemyCoreSpawnReplace" => Field::Bool(&mut self.enemy_core_spawn_replace),
            "prebuildBase" => Field::Bool(&mut self.prebuild_base),
            "allowWaves" => Field::Bool(&mut self.allow_waves),
            "allowLaunchToNumbered" => Field::Bool(&mut self.allow_launch_to_numbered),
            "allowCampaignRules" => Field::Bool(&mut self.allow_campaign_rules),
            "alwaysPlayMusic" => Field::Bool(&mut self.always_play_music),
            "allowSelfSectorLaunch" => Field::Bool(&mut self.allow_self_sector_launch),
            "autoAssignPlanet" => Field::Bool(&mut self.auto_assign_planet),
            "showRtsAIRule" => Field::Bool(&mut self.show_rts_ai_rule),
            "loadPlanetData" => Field::Bool(&mut self.load_planet_data),
            "defaultAttributes" => Field::Attributes(&mut self.default_attributes),
            "landCloudColor" => Field::Color(&mut self.land_cloud_color),
            "lightColor" => Field::Color(&mut self.light_color),
            "atmosphereColor" => Field::Color(&mut self.atmosphere_color),
            "iconColor" => Field::Color(&mut self.icon_color),
            "icon" => Field::Text(&mut self.icon),
            "launchMusic" => Field::Text(&mut self.launch_music),
            "ambientMusic" => Field::Campaign(CampaignField::Music(&mut self.ambient_music)),
            "darkMusic" => Field::Campaign(CampaignField::Music(&mut self.dark_music)),
            "defaultCore" => Field::Block(&mut self.default_core),
            "parent" => Field::OptionalContent(&mut self.parent, ContentType::Planet),
            "solarSystem" => Field::Content(&mut self.solar_system, ContentType::Planet),
            "children" => Field::ContentVec(&mut self.children, ContentType::Planet),
            "statParent" => Field::OptionalContent(&mut self.stat_parent, ContentType::Planet),
            "launchCandidates" => {
                Field::ContentVec(&mut self.launch_candidates, ContentType::Planet)
            }
            "unlockedOnLand" => {
                Field::Campaign(CampaignField::Unlockables(&mut self.unlocked_on_land))
            }
            "sectorCaptureReplacements" => Field::Campaign(CampaignField::Replacements(
                &mut self.sector_capture_replacements,
            )),
            "updateGroup" => Field::ContentSet(&mut self.update_group, ContentType::Planet),
            "campaignRules" => Field::Object(&mut self.campaign_rules),
            "campaignRuleDefaults" => Field::Object(&mut self.campaign_rule_defaults),
            "mesh" | "cloudMesh" | "gridMesh" | "grid" | "techTree" => {
                return Err(format!("Unmapped Planet field '{name}'"));
            }
            "meshLoader" | "cloudMeshLoader" | "gridMeshLoader" | "ruleSetter" => {
                return Err(format!("Planet callback '{name}' cannot be edited"));
            }
            _ => return unlockable_field(&mut self.unlockable, name),
        })
    }
}

impl PatchObject for SectorPreset {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "planet" => Field::OptionalContent(&mut self.planet, ContentType::Planet),
            "sector" => Field::Campaign(CampaignField::Sector(&mut self.sector, false)),
            "shieldSectors" => Field::Campaign(CampaignField::Shields(&mut self.shield_sectors)),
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
            "fileName" => return Err("Field 'fileName' cannot be edited (private)".into()),
            "rules" => return Err("Sector rule callbacks cannot be edited".into()),
            "generator" => return Err("Unmapped SectorPreset field 'generator'".into()),
            _ => return unlockable_field(&mut self.unlockable, name),
        })
    }
}

impl PatchObject for Sector {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "planet" => Field::Content(&mut self.key.planet, ContentType::Planet),
            "id" => Field::I32(&mut self.key.id),
            "rect" => Field::Object(&mut self.rect),
            "plane" => Field::Object(&mut self.plane),
            "tile" => Field::Object(&mut self.tile),
            "preset" => Field::OptionalContent(&mut self.preset, ContentType::Sector),
            "shieldTarget" => Field::Campaign(CampaignField::Sector(&mut self.shield_target, true)),
            "info" => Field::Object(&mut self.info),
            "threat" => Field::F32(&mut self.threat),
            "generateEnemyBase" => Field::Bool(&mut self.generate_enemy_base),
            "save" => return Err("Unmapped Sector field 'save'".into()),
            _ => return Err(format!("Unknown Sector field '{name}'")),
        })
    }
}

impl PatchObject for SectorRect {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "center" => Field::Object(&mut self.center),
            "top" => Field::Object(&mut self.top),
            "right" => Field::Object(&mut self.right),
            "result" => Field::Object(&mut self.result),
            "radius" => Field::F32(&mut self.radius),
            "rotation" => Field::F32(&mut self.rotation),
            _ => return Err(format!("Unknown SectorRect field '{name}'")),
        })
    }
}

impl PatchObject for crate::arc::math::geom::Plane {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "normal" => Field::Object(&mut self.normal),
            "d" => Field::F32(&mut self.d),
            _ => return Err(format!("Unknown Plane field '{name}'")),
        })
    }
}

impl PatchObject for crate::graphics::g3d::planet_grid::Ptile {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "id" => Field::Usize(&mut self.id),
            "edgeCount" => Field::Usize(&mut self.edge_count),
            "tiles" | "corners" | "edges" => return Err(format!("Unmapped Ptile field '{name}'")),
            "v" => Field::Object(&mut self.v),
            _ => return Err(format!("Unknown Ptile field '{name}'")),
        })
    }
}

impl PatchObject for ItemSeq {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        match name {
            "total" => Ok(Field::I32(&mut self.total)),
            "values" => Err("Field 'values' cannot be edited (protected)".into()),
            _ => Err(format!("Unknown ItemSeq field '{name}'")),
        }
    }
}

impl PatchObject for SectorInfo {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        use CampaignField as C;
        Ok(match name {
            "production" => Field::Campaign(C::Stats(&mut self.production)),
            "rawProduction" => Field::Campaign(C::Stats(&mut self.raw_production)),
            "export" => Field::Campaign(C::Stats(&mut self.export)),
            "imports" => Field::Campaign(C::Stats(&mut self.imports)),
            "items" => Field::Object(&mut self.items),
            "bestCoreType" => Field::Block(&mut self.best_core_type),
            "storageCapacity" => Field::I32(&mut self.storage_capacity),
            "hasCore" => Field::Bool(&mut self.has_core),
            "lastPresetName" => Field::OptionalText(&mut self.last_preset_name),
            "lastWidth" => Field::I32(&mut self.last_width),
            "lastHeight" => Field::I32(&mut self.last_height),
            "wasCaptured" => Field::Bool(&mut self.was_captured),
            "origin" => Field::Campaign(C::Sector(&mut self.origin, true)),
            "destination" => Field::Campaign(C::Sector(&mut self.destination, true)),
            "resources" => Field::Campaign(C::Unlockables(&mut self.resources)),
            "waves" => Field::Bool(&mut self.waves),
            "attack" => Field::Bool(&mut self.attack),
            "hasSpawns" => Field::Bool(&mut self.has_spawns),
            "attempts" => Field::I32(&mut self.attempts),
            "wave" => Field::I32(&mut self.wave),
            "winWave" => Field::I32(&mut self.win_wave),
            "waveSpacing" => Field::F32(&mut self.wave_spacing),
            "spawnPosition" => Field::I32(&mut self.spawn_position),
            "minutesCaptured" => Field::F32(&mut self.minutes_captured),
            "lightCoverage" => Field::F32(&mut self.light_coverage),
            "name" => Field::OptionalText(&mut self.name),
            "icon" => Field::OptionalText(&mut self.icon),
            "contentIcon" => Field::Campaign(C::OptionalUnlockable(&mut self.content_icon)),
            "waveVersion" => Field::I32(&mut self.wave_version),
            "shown" => Field::Bool(&mut self.shown),
            "importCooldownTimers" => {
                Field::Campaign(C::Cooldowns(&mut self.import_cooldown_timers))
            }
            _ => return Err(format!("Unknown SectorInfo field '{name}'")),
        })
    }
}

fn generator_seed<'a>(
    base: RefMut<'a, PlanetGenerator>,
    name: &str,
) -> Result<Field<'a>, String> {
    let seed = match name {
        "baseSeed" => RefMut::map(base, |generator| &mut generator.base_seed),
        "seed" => RefMut::map(base, |generator| &mut generator.seed),
        "rand" | "sector" => return Err(format!("Field '{name}' cannot be edited (non-public)")),
        _ => return Err(format!("Unknown PlanetGenerator field '{name}'")),
    };
    Ok(Field::Campaign(CampaignField::GeneratorSeed(seed)))
}

impl PatchObject for PlanetGeneratorKind {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        if name == "defaultLoadout" {
            return Err(format!("Unmapped PlanetGenerator field '{name}'"));
        }
        let Self::Asteroid {
            base_seed,
            min,
            max,
            octaves,
            foct,
            rad_min,
            rad_max,
            persistence,
            scale,
            mag,
            thresh,
            fmag,
            fscl,
            fper,
            stone_chance,
            thorium_scl,
            copper_scale,
            lead_scale,
            graphite_scale,
            beryllium_scale,
            carbon_chance,
            ice_chance,
            beryl_chance,
            ferric_chance,
            ..
        } = self
        else {
            let base = match self {
                Self::Serpulo(g) => RefMut::map(g.borrow_mut(), |g| &mut g.base),
                Self::Tantros(g) => RefMut::map(g.borrow_mut(), |g| &mut g.base),
                Self::Erekir(g) => {
                    let height: fn(&mut ErekirPlanetGenerator) -> &mut f32 = match name {
                        "heightScl" => |g| &mut g.height_scl,
                        "octaves" => |g| &mut g.octaves,
                        "persistence" => |g| &mut g.persistence,
                        "heightPow" => |g| &mut g.height_pow,
                        "heightMult" => |g| &mut g.height_mult,
                        _ => return generator_seed(RefMut::map(g.borrow_mut(), |g| &mut g.base), name),
                    };
                    return Ok(Field::Campaign(CampaignField::GeneratorHeight(
                        RefMut::map(g.borrow_mut(), height),
                    )));
                }
                Self::Asteroid { .. } => unreachable!(),
            };
            return generator_seed(base, name);
        };
        Ok(match name {
            "baseSeed" => Field::I32(base_seed),
            "min" => Field::I32(min),
            "max" => Field::I32(max),
            "octaves" => Field::I32(octaves),
            "foct" => Field::I32(foct),
            "radMin" => Field::F32(rad_min),
            "radMax" => Field::F32(rad_max),
            "persistence" => Field::F32(persistence),
            "scale" => Field::F32(scale),
            "mag" => Field::F32(mag),
            "thresh" => Field::F32(thresh),
            "fmag" => Field::F32(fmag),
            "fscl" => Field::F32(fscl),
            "fper" => Field::F32(fper),
            "stoneChance" => Field::F32(stone_chance),
            "thoriumScl" => Field::F32(thorium_scl),
            "copperScale" => Field::F32(copper_scale),
            "leadScale" => Field::F32(lead_scale),
            "graphiteScale" => Field::F32(graphite_scale),
            "berylliumScale" => Field::F32(beryllium_scale),
            "carbonChance" => Field::F32(carbon_chance),
            "iceChance" => Field::F32(ice_chance),
            "berylChance" => Field::F32(beryl_chance),
            "ferricChance" => Field::F32(ferric_chance),
            // The subclass's package-private seed hides PlanetGenerator.seed.
            "seed" | "rand" | "sector" => {
                return Err(format!("Field '{name}' cannot be edited (non-public)"));
            }
            _ => return Err(format!("Unknown AsteroidGenerator field '{name}'")),
        })
    }
}

impl PatchObject for Vec<Sector> {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        let index = name
            .parse::<usize>()
            .map_err(|_| format!("Invalid number for array access: '{name}'"))?;
        let length = self.len();
        self.get_mut(index)
            .map(|sector| Field::Object(sector))
            .ok_or_else(|| format!("Number outside of array bounds: '{name}' (length is {length})"))
    }
}

impl PatchObject for crate::arc::math::Vec3 {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "x" => Field::F32(&mut self.x),
            "y" => Field::F32(&mut self.y),
            "z" => Field::F32(&mut self.z),
            _ => return Err(format!("Unknown Vec3 field '{name}'")),
        })
    }
}

impl PatchObject for CampaignRules {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "difficulty" => Field::Difficulty(&mut self.difficulty),
            "fog" => Field::Bool(&mut self.fog),
            "hideSpawns" => Field::Bool(&mut self.hide_spawns),
            "sectorInvasion" => Field::Bool(&mut self.sector_invasion),
            "randomWaveAI" => Field::Bool(&mut self.random_wave_ai),
            "legacyLaunchPads" => Field::Bool(&mut self.legacy_launch_pads),
            "rtsAI" => Field::Bool(&mut self.rts_ai),
            "clearSectorOnLose" => Field::Bool(&mut self.clear_sector_on_lose),
            "pauseDisabled" => Field::Bool(&mut self.pause_disabled),
            _ => return Err(format!("Unknown CampaignRules field '{name}'")),
        })
    }
}
