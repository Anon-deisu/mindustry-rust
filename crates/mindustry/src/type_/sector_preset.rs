// Source: core/src/mindustry/type/SectorPreset.java
use super::{Planet, SectorId};
use crate::{
    ContentId,
    arc::graphics::Color,
    ctype::{ContentType, ModOrigin, UnlockableContent},
    game::Rules,
    graphics::{
        draw::{RegionSource, TextureRegion},
        pal::Pal,
    },
    maps::generators::FileMapGenerator,
};
use std::{io, path::Path};

#[derive(Clone, Debug)]
pub struct SectorPreset {
    pub unlockable: UnlockableContent,
    pub generator: Option<FileMapGenerator>,
    pub planet: Option<ContentId>,
    pub sector: Option<SectorId>,
    pub capture_wave: i32,
    /// ContentParser's captured Rules field consumer; None is the default winWave setter.
    pub rules_json: Option<serde_json::Value>,
    pub difficulty: f32,
    pub start_wave_time_multiplier: f32,
    pub add_starting_items: bool,
    pub no_lighting: bool,
    pub is_last_sector: bool,
    pub require_unlock: bool,
    pub show_hidden: bool,
    pub show_sector_land_info: bool,
    pub override_launch_defaults: bool,
    pub allow_launch_schematics: bool,
    pub allow_launch_loadout: bool,
    pub attack_after_waves: bool,
    pub original_position: i32,
    pub shield_sectors: Vec<SectorId>,
    pub outline: bool,
    pub outline_radius: i32,
    pub outline_color: Color,
    pub file_name: Option<String>,
}
impl SectorPreset {
    pub fn new(id: ContentId, name: impl Into<String>, file_name: Option<String>) -> Self {
        Self {
            unlockable: UnlockableContent::new(id, ContentType::Sector, name),
            generator: None,
            planet: None,
            sector: None,
            capture_wave: 0,
            rules_json: None,
            difficulty: 0.0,
            start_wave_time_multiplier: 2.0,
            add_starting_items: false,
            no_lighting: false,
            is_last_sector: false,
            require_unlock: true,
            show_hidden: false,
            show_sector_land_info: true,
            override_launch_defaults: false,
            allow_launch_schematics: false,
            allow_launch_loadout: false,
            attack_after_waves: false,
            original_position: 0,
            shield_sectors: Vec::new(),
            outline: true,
            outline_radius: 5,
            outline_color: Pal::GRAY,
            file_name,
        }
    }
    pub fn initialize(
        &mut self,
        planets: &mut [Planet],
        planet: ContentId,
        sector: i32,
        override_position: bool,
        assets: Option<&Path>,
        build: i32,
    ) -> io::Result<()> {
        self.initialize_with(planets, planet, sector, override_position, assets,
            |name, id, planet, owner| FileMapGenerator::new(name, id, planet, owner, assets, build))
    }

    /// ContentParser attaches the preset after declarations with override=true.
    pub fn initialize_from_file_tree(
        &mut self,
        planets: &mut [Planet],
        planet: ContentId,
        sector: i32,
        tree: &crate::core::FileTree,
        build: i32,
    ) -> io::Result<()> {
        self.initialize_with(planets, planet, sector, true, tree.asset_root.as_deref(),
            |name, id, planet, owner| FileMapGenerator::from_file_tree(name, id, planet, owner, tree, build))
    }

    fn initialize_with(
        &mut self,
        planets: &mut [Planet],
        planet: ContentId,
        mut sector: i32,
        override_position: bool,
        assets: Option<&Path>,
        load: impl FnOnce(&str, ContentId, &str, Option<&str>) -> io::Result<FileMapGenerator>,
    ) -> io::Result<()> {
        self.planet = Some(planet);
        let planet = &mut planets[planet as usize];
        if self.generator.is_none() {
            let map_name = self.file_name.as_deref().unwrap_or(&self.name);
            let mod_name = match &self.minfo.origin {
                Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
                _ => None,
            };
            self.generator = Some(load(map_name, self.id(), &planet.name, mod_name)?);
        }
        self.original_position = sector;
        if !override_position {
            if let Some(assets) = assets {
                planet.load_data(assets)?;
            }
            if let Some(data) = &planet.data {
                sector = data.presets.get(&self.name).copied().unwrap_or(sector);
            }
        }
        sector %= planet.sectors.len() as i32;
        let key = SectorId {
            planet: self.planet.unwrap(),
            id: if sector == -1 { 0 } else { sector },
        };
        self.sector = Some(key);
        if sector != -1 {
            planet.preset(sector, self.id());
        } else {
            eprintln!("Preset '{}' doesn't have a sector assigned.", self.name);
        }
        Ok(())
    }

    pub fn apply_rules(
        &self,
        rules: &mut Rules,
        registry: &crate::content::ContentRegistry,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) {
        if let Some(fields) = &self.rules_json {
            // The original captured consumer logs readFields errors and keeps
            // mutations already applied to the live Rules; it does not reset it.
            if let Err(error) = rules.read_json_fields(fields, registry, read) {
                eprintln!("[SectorPreset] {error}");
            }
        } else {
            rules.win_wave = self.capture_wave;
        }
    }
    pub fn init(&self, planets: &mut [Planet]) {
        for key in &self.shield_sectors {
            planets[key.planet as usize].sectors[key.id as usize].borrow_mut().shield_target = self.sector;
        }
    }
    pub fn remove_content(&self, planets: &mut [Planet]) {
        if let Some(key) = self.sector {
            let mut sector_borrow = planets[key.planet as usize].sectors[key.id as usize].borrow_mut();
            let sector = &mut *sector_borrow;
            if sector.preset == Some(self.id()) {
                sector.preset = None;
            }
        }
    }
    pub fn load_icon(&mut self, atlas: &impl RegionSource, terrain: Option<&TextureRegion>) {
        if let Some(terrain) = terrain {
            let name = format!("sector-{}", self.name);
            let icon = if atlas.has_region(&name) {
                atlas.region(&name)
            } else {
                terrain.clone()
            };
            self.ui_icon = Some(icon.clone());
            self.full_icon = Some(icon);
        }
    }
    pub fn is_hidden(&self) -> bool {
        self.description.is_none()
    }
}
impl std::ops::Deref for SectorPreset {
    type Target = UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.unlockable
    }
}
impl std::ops::DerefMut for SectorPreset {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.unlockable
    }
}
