// Source: core/src/mindustry/type/Planet.java, SectorPreset.java and Sector.java
use super::patch_fields::{Field, PatchObject, unlockable_field};
use crate::{
    ctype::ContentType,
    game::CampaignRules,
    type_::{Planet, Sector, SectorPreset},
};

impl PatchObject for Planet {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "position" => Field::Object(&mut self.position),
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
            "defaultCore" => Field::Block(&mut self.default_core),
            "parent" => Field::OptionalContent(&mut self.parent, ContentType::Planet),
            "solarSystem" => Field::Content(&mut self.solar_system, ContentType::Planet),
            "children" => Field::ContentVec(&mut self.children, ContentType::Planet),
            "statParent" => Field::OptionalContent(&mut self.stat_parent, ContentType::Planet),
            "launchCandidates" => {
                Field::ContentVec(&mut self.launch_candidates, ContentType::Planet)
            }
            "updateGroup" => Field::ContentSet(&mut self.update_group, ContentType::Planet),
            "campaignRules" => Field::Object(&mut self.campaign_rules),
            "campaignRuleDefaults" => Field::Object(&mut self.campaign_rule_defaults),
            _ => return unlockable_field(&mut self.unlockable, name),
        })
    }
}

impl PatchObject for SectorPreset {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "planet" => Field::OptionalContent(&mut self.planet, ContentType::Planet),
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
            _ => return unlockable_field(&mut self.unlockable, name),
        })
    }
}

impl PatchObject for Sector {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "preset" => Field::OptionalContent(&mut self.preset, ContentType::Sector),
            "threat" => Field::F32(&mut self.threat),
            "generateEnemyBase" => Field::Bool(&mut self.generate_enemy_base),
            _ => return Err(format!("Unknown Sector field '{name}'")),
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
