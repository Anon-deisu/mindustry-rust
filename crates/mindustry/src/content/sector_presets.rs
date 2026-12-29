// Source: core/src/mindustry/content/SectorPresets.java
use super::{ContentRegistry, Planets};
use crate::{
    ContentId,
    ctype::ContentType,
    maps::sector_submissions::SectorSubmissions,
    type_::{Planet, SectorPreset},
};
use std::io;
#[derive(Clone, Debug)]
pub struct SectorPresets {
    pub all: Vec<SectorPreset>,
    pub submissions: SectorSubmissions,
}
impl SectorPresets {
    pub const GROUND_ZERO: ContentId = 0;
    pub const SALT_FLATS: ContentId = 1;
    pub const TESTING_GROUNDS: ContentId = 2;
    pub const FROZEN_FOREST: ContentId = 3;
    pub const BIOMASS_FACILITY: ContentId = 4;
    pub const TAINTED_WOODS: ContentId = 5;
    pub const CRATERED_BATTLEGROUND: ContentId = 6;
    pub const RUINOUS_SHORES: ContentId = 7;
    pub const PERILOUS_HARBOR: ContentId = 8;
    pub const FACILITY32M: ContentId = 9;
    pub const WINDSWEPT_ISLANDS: ContentId = 10;
    pub const STAINED_MOUNTAINS: ContentId = 11;
    pub const EXTRACTION_OUTPOST: ContentId = 12;
    pub const COASTLINE: ContentId = 13;
    pub const WEATHERED_CHANNELS: ContentId = 14;
    pub const NAVAL_FORTRESS: ContentId = 15;
    pub const FRONTIER: ContentId = 16;
    pub const FUNGAL_PASS: ContentId = 17;
    pub const INFESTED_CANYONS: ContentId = 18;
    pub const ATOLLS: ContentId = 19;
    pub const SUNKEN_PIER: ContentId = 20;
    pub const MYCELIAL_BASTION: ContentId = 21;
    pub const OVERGROWTH: ContentId = 22;
    pub const TAR_FIELDS: ContentId = 23;
    pub const IMPACT0078: ContentId = 24;
    pub const DESOLATE_RIFT: ContentId = 25;
    pub const NUCLEAR_COMPLEX: ContentId = 26;
    pub const LITTORAL_SHIPYARD: ContentId = 27;
    pub const PLANETARY_TERMINAL: ContentId = 28;
    pub const ONSET: ContentId = 78;
    pub const AEGIS: ContentId = 79;
    pub const LAKE: ContentId = 80;
    pub const INTERSECT: ContentId = 81;
    pub const ATLAS: ContentId = 82;
    pub const SPLIT: ContentId = 83;
    pub const BASIN: ContentId = 84;
    pub const MARSH: ContentId = 85;
    pub const PEAKS: ContentId = 86;
    pub const RAVINE: ContentId = 87;
    pub const CALDERA: ContentId = 88;
    pub const STRONGHOLD: ContentId = 89;
    pub const CREVICE: ContentId = 90;
    pub const SIEGE: ContentId = 91;
    pub const CROSSROADS: ContentId = 92;
    pub const KARST: ContentId = 93;
    pub const ORIGIN: ContentId = 94;
    pub fn load(
        registry: &mut ContentRegistry,
        planets: &mut [Planet],
        assets: Option<&crate::core::FileTree>,
        build: i32,
        bundle: Option<&crate::ui::Bundle>,
    ) -> io::Result<Self> {
        let mut all = Vec::new();
        let mut submissions = SectorSubmissions::default();
        {
            let id = registry
                .register(ContentType::Sector, "groundZero")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "groundZero", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 15, false, assets, build)?;
            preset.always_unlocked = true;
            preset.add_starting_items = true;
            preset.capture_wave = 10;
            preset.difficulty = 1.0;
            preset.override_launch_defaults = true;
            preset.no_lighting = true;
            preset.start_wave_time_multiplier = 3.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "saltFlats")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "saltFlats", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 101, false, assets, build)?;
            preset.difficulty = 5.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "testingGrounds")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "testingGrounds", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 3, false, assets, build)?;
            preset.difficulty = 7.0;
            preset.capture_wave = 33;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "frozenForest")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "frozenForest", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 86, false, assets, build)?;
            preset.capture_wave = 15;
            preset.difficulty = 2.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "biomassFacility")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "biomassFacility", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 81, false, assets, build)?;
            preset.capture_wave = 20;
            preset.difficulty = 3.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "taintedWoods")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "taintedWoods", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 221, false, assets, build)?;
            preset.capture_wave = 33;
            preset.difficulty = 5.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "crateredBattleground")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "crateredBattleground", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 18, false, assets, build)?;
            preset.capture_wave = 20;
            preset.difficulty = 2.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "ruinousShores")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "ruinousShores", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 213, false, assets, build)?;
            preset.capture_wave = 30;
            preset.difficulty = 3.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "perilousHarbor")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "perilousHarbor", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 47, false, assets, build)?;
            preset.difficulty = 4.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "facility32m")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "facility32m", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 64, false, assets, build)?;
            preset.capture_wave = 25;
            preset.difficulty = 4.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "windsweptIslands")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "windsweptIslands", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 246, false, assets, build)?;
            preset.capture_wave = 30;
            preset.difficulty = 4.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "stainedMountains")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "stainedMountains", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 20, false, assets, build)?;
            preset.capture_wave = 30;
            preset.difficulty = 3.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "extractionOutpost")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "extractionOutpost", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 165, false, assets, build)?;
            preset.difficulty = 5.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "coastline")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "coastline", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 108, false, assets, build)?;
            preset.capture_wave = 30;
            preset.difficulty = 5.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "weatheredChannels")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "weatheredChannels", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 39, false, assets, build)?;
            preset.capture_wave = 40;
            preset.difficulty = 9.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "navalFortress")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "navalFortress", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 216, false, assets, build)?;
            preset.difficulty = 8.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "frontier")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "frontier", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 50, false, assets, build)?;
            preset.difficulty = 4.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "fungalPass")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "fungalPass", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 21, false, assets, build)?;
            preset.difficulty = 2.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "infestedCanyons")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "infestedCanyons", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 210, false, assets, build)?;
            preset.difficulty = 4.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "atolls")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "atolls", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 1, false, assets, build)?;
            preset.difficulty = 7.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "sunkenPier")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "sunkenPier", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, -1, false, assets, build)?;
            preset.capture_wave = 50;
            preset.difficulty = 8.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "mycelialBastion")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "mycelialBastion", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 260, false, assets, build)?;
            preset.difficulty = 8.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "overgrowth")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "overgrowth", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 134, false, assets, build)?;
            preset.difficulty = 5.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "tarFields")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "tarFields", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 23, false, assets, build)?;
            preset.capture_wave = 40;
            preset.difficulty = 5.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "impact0078")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "impact0078", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 227, false, assets, build)?;
            preset.capture_wave = 45;
            preset.difficulty = 7.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "desolateRift")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "desolateRift", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 123, false, assets, build)?;
            preset.capture_wave = 18;
            preset.difficulty = 8.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "nuclearComplex")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "nuclearComplex", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 130, false, assets, build)?;
            preset.capture_wave = 50;
            preset.difficulty = 7.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "littoralShipyard")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "littoralShipyard", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 204, false, assets, build)?;
            preset.difficulty = 9.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "planetaryTerminal")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "planetaryTerminal", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::SERPULO, 93, false, assets, build)?;
            preset.difficulty = 10.0;
            preset.is_last_sector = true;
            all.push(preset);
        }
        submissions.register_sectors(registry, planets, &mut all, assets, build, bundle)?;
        {
            let id = registry
                .register(ContentType::Sector, "onset")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "onset", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 10, false, assets, build)?;
            preset.always_unlocked = true;
            preset.difficulty = 1.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "aegis")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "aegis", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 88, false, assets, build)?;
            preset.difficulty = 3.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "lake")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "lake", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 41, false, assets, build)?;
            preset.difficulty = 4.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "intersect")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "intersect", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 36, false, assets, build)?;
            preset.difficulty = 5.0;
            preset.capture_wave = 9;
            preset.attack_after_waves = true;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "atlas")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "atlas", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 14, false, assets, build)?;
            preset.difficulty = 5.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "split")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "split", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 19, false, assets, build)?;
            preset.difficulty = 2.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "basin")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "basin", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 29, false, assets, build)?;
            preset.difficulty = 6.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "marsh")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "marsh", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 25, false, assets, build)?;
            preset.difficulty = 4.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "peaks")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "peaks", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 30, false, assets, build)?;
            preset.difficulty = 3.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "ravine")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "ravine", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 39, false, assets, build)?;
            preset.difficulty = 4.0;
            preset.capture_wave = 24;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "caldera-erekir")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "caldera-erekir", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 43, false, assets, build)?;
            preset.difficulty = 4.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "stronghold")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "stronghold", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 18, false, assets, build)?;
            preset.difficulty = 7.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "crevice")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "crevice", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 3, false, assets, build)?;
            preset.difficulty = 6.0;
            preset.capture_wave = 46;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "siege")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "siege", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 58, false, assets, build)?;
            preset.difficulty = 8.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "crossroads")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "crossroads", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 37, false, assets, build)?;
            preset.difficulty = 7.0;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "karst")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "karst", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 5, false, assets, build)?;
            preset.difficulty = 9.0;
            preset.capture_wave = 10;
            all.push(preset);
        }
        {
            let id = registry
                .register(ContentType::Sector, "origin")
                .map_err(io::Error::other)?;
            let mut preset = SectorPreset::new(id, "origin", None);
            if let Some(bundle) = bundle {
                preset.load_services(bundle, None);
            }
            preset.initialize(planets, Planets::EREKIR, 12, false, assets, build)?;
            preset.difficulty = 10.0;
            preset.is_last_sector = true;
            all.push(preset);
        }
        Ok(Self { all, submissions })
    }
    fn resolve_shield_preset_ids(&mut self) -> Result<(), String> {
        let sectors: std::collections::HashMap<ContentId, crate::type_::SectorId> = self
            .all
            .iter()
            .filter_map(|preset| preset.sector.map(|sector| (preset.id, sector)))
            .collect();
        for preset in &mut self.all {
            for id in std::mem::take(&mut preset.shield_preset_ids) {
                let sector = sectors
                    .get(&id)
                    .copied()
                    .ok_or_else(|| format!("Shielded sector preset '{id}' has no assigned sector"))?;
                preset.shield_sectors.push(sector);
            }
        }
        Ok(())
    }
    pub fn init(&mut self, planets: &mut [Planet]) -> Result<(), String> {
        self.resolve_shield_preset_ids()?;
        for preset in &self.all {
            preset.init(planets);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::type_::SectorId;

    #[test]
    fn shield_sector_references_resolve_after_all_preset_assignments() {
        let mut shields = SectorPreset::new(0, "shield", None);
        shields.shield_preset_ids.push(1);
        let mut later = SectorPreset::new(1, "later", None);
        later.planet = Some(0);
        later.sector = Some(SectorId { planet: 0, id: 7 });
        let mut presets = SectorPresets {
            all: vec![shields, later],
            submissions: SectorSubmissions::default(),
        };

        presets.resolve_shield_preset_ids().unwrap();

        assert_eq!(presets.all[0].shield_sectors, vec![SectorId { planet: 0, id: 7 }]);
        assert!(presets.all[0].shield_preset_ids.is_empty());
    }
}
