// Source: core/src/mindustry/type/Planet.java
use super::{Sector, SectorId, SectorPreset};
use crate::{
    ContentId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec3},
        settings::Settings,
    },
    content::ContentRegistry,
    ctype::{ContentRef, ContentType, ContentValue, UnlockableContent},
    game::{CampaignRules, CampaignStats, GameState, Rules},
    graphics::g3d::planet_grid::PlanetGrid,
    maps::planet::{ErekirPlanetGenerator, SerpuloPlanetGenerator, TantrosPlanetGenerator},
    world::{BlockStore, blocks::Attributes, meta::env},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    io,
    path::Path,
    rc::Rc,
    sync::{Arc,},
};

/// Rules callbacks are installed by built-in content and by mod declarations.
/// The Arc keeps the callback cloneable with the owning Planet while allowing
/// parsed rules to capture their validated content/registry snapshot.
#[derive(Clone)]
pub struct RuleSetter(
    pub Arc<dyn Fn(&mut Rules, &ContentRegistry) -> Result<(), String>>,
);
impl std::fmt::Debug for RuleSetter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RuleSetter(..)")
    }
}
impl std::ops::Deref for RuleSetter {
    type Target = dyn Fn(&mut Rules, &ContentRegistry) -> Result<(), String>;
    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

/// Patches, mesh snapshots and sector generation all use the instance assigned
/// by Planets.load. The runtime can hold its handle while borrowing the planet.
#[derive(Clone, Debug)]
pub enum PlanetGeneratorKind {
    Serpulo(Rc<RefCell<SerpuloPlanetGenerator>>),
    Erekir(Rc<RefCell<ErekirPlanetGenerator>>),
    Tantros(Rc<RefCell<TantrosPlanetGenerator>>),
    Asteroid {
        base_seed: i32,
        seed: i32,
        min: i32,
        max: i32,
        octaves: i32,
        foct: i32,
        rad_min: f32,
        rad_max: f32,
        persistence: f32,
        scale: f32,
        mag: f32,
        thresh: f32,
        fmag: f32,
        fscl: f32,
        fper: f32,
        stone_chance: f32,
        thorium_scl: f32,
        copper_scale: f32,
        lead_scale: f32,
        graphite_scale: f32,
        beryllium_scale: f32,
        carbon_chance: f32,
        ice_chance: f32,
        beryl_chance: f32,
        ferric_chance: f32,
    },
}

#[derive(Clone, Debug)]
pub enum PlanetMeshSpec {
    Sphere {
        divisions: i32,
    },
    /// ContentParser uses Shaders.unlit, unlike the default unlitWhite sphere.
    UnlitSphere {
        divisions: i32,
    },
    Hex {
        divisions: i32,
    },
    Sun {
        divisions: i32,
        octaves: f64,
        persistence: f64,
        scale: f64,
        power: f64,
        mag: f64,
        color_scale: f32,
        colors: Vec<Color>,
    },
    Asteroid {
        seed: i32,
        pieces: i32,
        scale: f32,
        tint_threshold: f32,
        base: ContentRef,
        tint: ContentRef,
    },
    /// A mod supplied NoiseMesh.  Keeping the complete source parameters lets
    /// the renderer build the same mesh after content loading, rather than
    /// reducing the declaration to a generic sphere.
    Noise {
        seed: i32,
        divisions: i32,
        radius: f32,
        octaves: i32,
        persistence: f32,
        scale: f32,
        mag: f32,
        base: Color,
        tint: Color,
        color_octaves: i32,
        color_persistence: f32,
        color_scale: f32,
        color_threshold: f32,
    },
    Sky(CloudMeshSpec),
    /// MultiMesh is represented as source factories so it remains immutable
    /// across the asynchronous planet mesh snapshot boundary.
    Multi(Vec<PlanetMeshSpec>),
    Mat {
        mesh: Box<PlanetMeshSpec>,
        transform: [f32; 16],
    },
}
#[derive(Clone, Debug)]
pub struct CloudMeshSpec {
    pub seed: i32,
    pub speed: f32,
    pub radius: f32,
    pub divisions: i32,
    pub color: Color,
    pub octaves: i32,
    pub persistence: f32,
    pub scale: f32,
    pub threshold: f32,
    pub transform: [f32; 16],
}

#[derive(Clone, Debug)]
pub enum PlanetCloudSpec {
    Sky(CloudMeshSpec),
    Mesh {
        factory: Box<PlanetMeshSpec>,
        transform: [f32; 16],
    },
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PlanetData {
    pub presets: HashMap<String, i32>,
    pub attack_sectors: Vec<i32>,
}

#[derive(Clone, Debug)]
pub struct Planet {
    pub unlockable: UnlockableContent,
    pub position: Vec3,
    pub grid: Option<Arc<PlanetGrid>>,
    pub generator: Option<PlanetGeneratorKind>,
    /// BasicGenerator.defaultLoadout when overridden by a content declaration.
    pub generator_loadout: Option<crate::game::SchematicHandle>,
    pub mesh_loader: PlanetMeshSpec,
    pub cloud_mesh_loader: Vec<PlanetCloudSpec>,
    pub sectors: Vec<Sector>,
    pub orbit_spacing: f32,
    pub radius: f32,
    pub cam_radius: f32,
    pub min_zoom: f32,
    pub max_zoom: f32,
    pub draw_orbit: bool,
    pub atmosphere_rad_in: f32,
    pub atmosphere_rad_out: f32,
    pub clip_radius: f32,
    pub orbit_radius: f32,
    pub total_radius: f32,
    pub orbit_time: f32,
    pub rotate_time: f32,
    pub orbit_offset: f32,
    pub sector_approx_radius: f32,
    pub tidal_lock: bool,
    pub accessible: bool,
    pub default_env: i32,
    pub update_lighting: bool,
    pub light_src_from: f32,
    pub light_src_to: f32,
    pub light_dst_from: f32,
    pub light_dst_to: f32,
    pub start_sector: i32,
    pub sector_seed: i32,
    pub launch_capacity_multiplier: f32,
    pub bloom: bool,
    pub visible: bool,
    pub has_atmosphere: bool,
    pub allow_launch_schematics: bool,
    pub allow_launch_loadout: bool,
    pub allow_sector_invasion: bool,
    pub allow_legacy_launch_pads: bool,
    pub clear_sector_on_lose: bool,
    pub enemy_build_speed_multiplier: f32,
    pub enemy_factory_activation_delay: f32,
    pub enemy_infinite_items: bool,
    pub enemy_core_spawn_replace: bool,
    pub prebuild_base: bool,
    pub allow_waves: bool,
    pub allow_launch_to_numbered: bool,
    pub allow_campaign_rules: bool,
    pub always_play_music: bool,
    pub allow_self_sector_launch: bool,
    pub auto_assign_planet: bool,
    pub show_rts_ai_rule: bool,
    pub load_planet_data: bool,
    pub default_attributes: Attributes,
    pub land_cloud_color: Color,
    pub light_color: Color,
    pub atmosphere_color: Color,
    pub icon_color: Color,
    pub icon: String,
    pub launch_music: String,
    pub ambient_music: Option<Vec<String>>,
    pub dark_music: Option<Vec<String>>,
    pub default_core: ContentRef,
    pub parent: Option<ContentId>,
    pub solar_system: ContentId,
    pub children: Vec<ContentId>,
    pub tech_tree: Option<usize>,
    pub launch_candidates: Vec<ContentId>,
    pub unlocked_on_land: Vec<ContentValue>,
    pub stat_parent: Option<ContentId>,
    pub update_group: HashSet<ContentId>,
    pub campaign_rules: CampaignRules,
    pub campaign_rule_defaults: CampaignRules,
    pub rule_setter: RuleSetter,
    pub sector_capture_replacements: HashMap<ContentRef, ContentRef>,
    pub data: Option<PlanetData>,
    pub campaign_stats: CampaignStats,
}
impl Planet {
    /// Adds source constructor parent links immediately, before the caller applies initializer fields.
    pub fn new(
        id: ContentId,
        name: impl Into<String>,
        parent: Option<ContentId>,
        radius: f32,
        existing: &mut [Planet],
        default_core: ContentRef,
    ) -> Self {
        let orbit_radius = parent.map_or(0.0, |parent| {
            let parent = &existing[parent as usize];
            parent.total_radius + parent.orbit_spacing + radius
        });
        let solar_system = parent.map_or(id, |parent| existing[parent as usize].solar_system);
        if let Some(parent) = parent {
            let index = parent as usize;
            let mut total = existing[index].radius;
            for &child in &existing[index].children {
                let child = &existing[child as usize];
                total = total.max(child.orbit_radius + child.total_radius);
            }
            existing[index].children.push(id);
            existing[index].total_radius = total.max(orbit_radius + radius);
        }
        let unlockable = UnlockableContent::new(id, ContentType::Planet, name);
        let mut planet = Self {
            unlockable,
            position: Vec3::ZERO,
            grid: None,
            generator: None,
            generator_loadout: None,
            mesh_loader: PlanetMeshSpec::Sphere { divisions: 2 },
            cloud_mesh_loader: Vec::new(),
            sectors: Vec::new(),
            orbit_spacing: 12.0,
            radius: 0.0,
            cam_radius: 0.0,
            min_zoom: 0.5,
            max_zoom: 2.0,
            draw_orbit: true,
            atmosphere_rad_in: 0.0,
            atmosphere_rad_out: 0.3,
            clip_radius: -1.0,
            orbit_radius: 0.0,
            total_radius: 0.0,
            orbit_time: 0.0,
            rotate_time: 24.0 * 60.0,
            orbit_offset: 0.0,
            sector_approx_radius: 0.0,
            tidal_lock: false,
            accessible: true,
            default_env: env::TERRESTRIAL
                | env::SPORES
                | env::GROUND_OIL
                | env::GROUND_WATER
                | env::OXYGEN,
            update_lighting: true,
            light_src_from: 0.0,
            light_src_to: 0.8,
            light_dst_from: 0.2,
            light_dst_to: 1.0,
            start_sector: 0,
            sector_seed: -1,
            launch_capacity_multiplier: 0.25,
            bloom: false,
            visible: true,
            has_atmosphere: true,
            allow_launch_schematics: false,
            allow_launch_loadout: false,
            allow_sector_invasion: false,
            allow_legacy_launch_pads: false,
            clear_sector_on_lose: false,
            enemy_build_speed_multiplier: 1.0,
            enemy_factory_activation_delay: 0.0,
            enemy_infinite_items: true,
            enemy_core_spawn_replace: false,
            prebuild_base: true,
            allow_waves: false,
            allow_launch_to_numbered: true,
            allow_campaign_rules: false,
            always_play_music: false,
            allow_self_sector_launch: false,
            auto_assign_planet: true,
            show_rts_ai_rule: false,
            load_planet_data: false,
            default_attributes: Attributes::default(),
            land_cloud_color: Color::new(1.0, 1.0, 1.0, 0.5),
            light_color: Color::WHITE,
            atmosphere_color: Color::rgb(0.3, 0.7, 1.0),
            icon_color: Color::WHITE,
            icon: "planet".into(),
            launch_music: "launch".into(),
            ambient_music: None,
            dark_music: None,
            default_core,
            parent,
            solar_system,
            children: Vec::new(),
            tech_tree: None,
            launch_candidates: Vec::new(),
            unlocked_on_land: Vec::new(),
            stat_parent: None,
            update_group: HashSet::new(),
            campaign_rules: CampaignRules::default(),
            campaign_rule_defaults: CampaignRules::default(),
            rule_setter: RuleSetter(Arc::new(|_, _| Ok(()))),
            sector_capture_replacements: HashMap::new(),
            data: None,
            campaign_stats: CampaignStats::default(),
        };
        planet.radius = radius;
        planet.total_radius = radius;
        planet.orbit_radius = orbit_radius;
        planet.orbit_offset = Mathf::random_seed_max(id as i64 + 1, 360.0);
        planet.orbit_time = orbit_radius.powf(1.5) * 1000.0;
        planet.allow_campaign_rules = planet.is_vanilla();
        planet
    }
    pub fn set_sector_grid(
        &mut self,
        sector_size: usize,
        item_count: usize,
        core_shard: ContentRef,
    ) {
        if sector_size > 0 {
            let grid = PlanetGrid::create(sector_size);
            self.sectors = grid
                .tiles
                .iter()
                .cloned()
                .map(|tile| {
                    Sector::new(
                        self.id,
                        self.radius,
                        tile,
                        &grid,
                        item_count,
                        core_shard.clone(),
                    )
                })
                .collect();
            let first = &self.sectors[0].tile;
            self.sector_approx_radius = first.v.dst(grid.corners[first.corners[0]].v);
            self.grid = Some(grid);
        }
    }
    pub fn get_start_sector(&self) -> Option<&Sector> {
        if self.sectors.is_empty() {
            None
        } else {
            Some(&self.sectors[self.start_sector as usize])
        }
    }
    pub fn get_last_sector(&self, settings: &Settings) -> Option<&Sector> {
        if self.sectors.is_empty() {
            return None;
        }
        let index = settings
            .get_int_or(&format!("{}-last-sector", self.name), self.start_sector)
            .min(self.sectors.len() as i32 - 1);
        Some(&self.sectors[index as usize])
    }
    pub fn set_last_sector(&self, sector: SectorId, settings: &mut Settings) {
        settings.put(
            format!("{}-last-sector", self.name),
            crate::arc::settings::SettingValue::Int(sector.id),
        );
    }
    pub fn has_grid(&self) -> bool {
        self.grid.is_some() && self.generator.is_some() && !self.sectors.is_empty()
    }
    pub fn is_landable(&self) -> bool {
        !self.sectors.is_empty()
    }
    /// Source PlanetGenerator.getSectorSize, including the concrete generators' overrides.
    pub fn sector_size(&self, sector: &Sector) -> i32 {
        let Some(generator) = &self.generator else {
            return 1;
        };
        let scale = match generator {
            PlanetGeneratorKind::Serpulo(_) => 3200.0,
            PlanetGeneratorKind::Erekir(_) => 2000.0 * 1.07 * 6.0 / 5.0,
            PlanetGeneratorKind::Tantros(_) => 2000.0,
            PlanetGeneratorKind::Asteroid { .. } => return 500,
        };
        let size = (sector.rect.radius * scale) as i32;
        if size % 2 == 0 { size } else { size + 1 }
    }
    pub fn get_sector(&self, id: i32) -> &Sector {
        &self.sectors[id as usize]
    }
    pub fn get_sector_mut(&mut self, id: i32) -> &mut Sector {
        &mut self.sectors[id as usize]
    }
    pub fn preset(&mut self, index: i32, preset: ContentId) {
        self.sectors[index as usize].preset = Some(preset);
    }
    pub fn get_orbit_angle(&self, seconds: f32) -> f32 {
        (self.orbit_offset + seconds / (self.orbit_time / 360.0)) % 360.0
    }
    pub fn rotation(&self, seconds: f32) -> f32 {
        if self.tidal_lock {
            -self.get_orbit_angle(seconds) + 90.0
        } else {
            (Mathf::random_seed_max(self.id as i64 + 1, 360.0)
                + seconds / (self.rotate_time / 360.0))
                % 360.0
        }
    }
    pub fn get_rotation(&self, seconds: f32) -> f32 {
        self.rotation(seconds)
    }
    pub fn add_parent_offset(&self, position: &mut Vec3, seconds: f32) {
        if self.parent.is_none() || Mathf::zero(self.orbit_radius) {
            return;
        }
        let angle = self.get_orbit_angle(seconds);
        position.add_xyz(
            Angles::trnsx(angle, self.orbit_radius),
            0.0,
            Angles::trnsy(angle, self.orbit_radius),
        );
    }
    pub fn get_world_position(&self, planets: &[Planet], seconds: f32) -> Vec3 {
        let mut result = Vec3::ZERO;
        let mut current = Some(self.id);
        while let Some(id) = current {
            planets[id as usize].add_parent_offset(&mut result, seconds);
            current = planets[id as usize].parent;
        }
        result
    }
    pub fn get_light_normal(&self, solar_position: Vec3) -> Vec3 {
        let mut result = solar_position;
        result.sub(self.position).nor();
        result
    }
    pub fn update_total_radius(&mut self, planets: &[Planet]) {
        self.total_radius = self.radius;
        for &id in &self.children {
            let child = &planets[id as usize];
            self.total_radius = self
                .total_radius
                .max(child.orbit_radius + child.total_radius);
        }
    }
    pub fn apply_rules_with_registry(
        &self,
        rules: &mut Rules,
        custom_game: bool,
        is_game: bool,
        registry: &ContentRegistry,
        reset_controllers: impl FnMut(TeamId),
    ) -> Result<(), String> {
        self.apply_custom_rules_with_registry(rules, registry)?;
        if !custom_game {
            self.campaign_rules
                .apply(self.show_rts_ai_rule, rules, is_game, reset_controllers);
        }
        Ok(())
    }
    /// The source's customGame branch does not apply campaign rules or reset controllers.
    pub fn apply_custom_rules_with_registry(
        &self,
        rules: &mut Rules,
        registry: &ContentRegistry,
    ) -> Result<(), String> {
        (self.rule_setter)(rules, registry)?;
        rules.attributes.clear();
        rules.attributes.add(&self.default_attributes);
        rules.env = self.default_env;
        rules.planet = self.id;
        Ok(())
    }
    pub fn apply_default_rules(&self, rules: &mut CampaignRules) {
        *rules = self.campaign_rule_defaults.clone();
    }
    pub fn save_rules(&self, settings: &mut Settings) -> io::Result<()> {
        settings.put_json(
            &format!("{}-campaign-rules", self.name),
            &self.campaign_rules,
        )
    }
    pub fn load_rules(&mut self, settings: &Settings) {
        self.campaign_rules = settings.get_json(&format!("{}-campaign-rules", self.name), || {
            self.campaign_rules.clone()
        });
    }
    pub fn stats<'a>(&'a self, planets: &'a [Planet]) -> &'a CampaignStats {
        self.stat_parent.map_or(&self.campaign_stats, |id| {
            &planets[id as usize].campaign_stats
        })
    }
    pub fn load_stats(
        &mut self,
        settings: &Settings,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        if self.stat_parent.is_none() {
            self.campaign_stats = settings.get_json_with(
                &format!("{}-campaign-stats", self.name),
                |value| CampaignStats::from_json(&value, registry),
                CampaignStats::default,
            );
        }
        Ok(())
    }
    /// Planet.init before technology-root resolution and automatic database/planet association.
    pub fn initialize_rules_and_stats(
        &mut self,
        settings: &Settings,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        self.campaign_rules = self.campaign_rule_defaults.clone();
        self.load_rules(settings);
        self.load_stats(settings, registry)?;
        Ok(())
    }
    /// Planet.init after the shared TechTree owner has resolved this planet's root.
    pub fn initialize_sector_progression(
        &mut self,
        settings: &Settings,
        registry: &ContentRegistry,
        state: &GameState,
        presets: &[SectorPreset],
    ) -> io::Result<()> {
        let name = self.name.clone();
        for sector in &mut self.sectors {
            sector.load_info(&name, settings, registry)?;
        }
        // All four built-in generator classes inherit PlanetGenerator.generateSector's empty hook.
        if self.generator.is_some() {
            self.update_base_coverage(state, presets);
        }
        self.clip_radius = self
            .clip_radius
            .max(self.radius + self.atmosphere_rad_out + 0.5);
        Ok(())
    }
    /// Reloads persistence independently of the technology graph. Full content initialization uses
    /// the two stages above with TechTree::initialize_planet between them.
    pub fn initialize_progression(
        &mut self,
        settings: &Settings,
        registry: &ContentRegistry,
        state: &GameState,
        presets: &[SectorPreset],
    ) -> io::Result<()> {
        self.initialize_rules_and_stats(settings, registry)?;
        self.initialize_sector_progression(settings, registry, state, presets)
    }
    pub fn save_stats(
        &self,
        planets: &[Planet],
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> io::Result<()> {
        if let Some(parent) = self.stat_parent.filter(|&id| id != self.id) {
            planets[parent as usize].save_stats(planets, settings, registry, blocks)
        } else {
            let value = self
                .campaign_stats
                .to_json(registry, blocks)
                .map_err(io::Error::other)?;
            settings.put_json(&format!("{}-campaign-stats", self.name), &value)
        }
    }
    pub fn clear_stats(
        id: ContentId,
        planets: &mut [Planet],
        settings: &mut Settings,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> io::Result<()> {
        if let Some(parent) = planets[id as usize]
            .stat_parent
            .filter(|&parent| parent != id)
        {
            Self::clear_stats(parent, planets, settings, registry, blocks)
        } else {
            planets[id as usize].campaign_stats = CampaignStats::default();
            planets[id as usize].save_stats(planets, settings, registry, blocks)
        }
    }
    pub fn update_base_coverage(&mut self, state: &GameState, presets: &[SectorPreset]) {
        for id in 0..self.sectors.len() {
            let sector = &self.sectors[id];
            let mut sum = 1.0f32;
            for other in sector.near() {
                if self.sectors[other.id as usize].generate_enemy_base {
                    sum += 0.9;
                }
            }
            let preset = sector.preset.map(|id| &presets[id as usize]);
            if sector.has_enemy_base(state, preset) {
                sum += 0.88;
            }
            let threat = match preset {
                None => (sum / 5.0).min(1.2).max(0.3),
                Some(preset) if !preset.require_unlock && preset.difficulty == 0.0 => {
                    (sum / 5.0).min(1.2).max(0.3)
                }
                Some(preset) => Mathf::clamp(preset.difficulty / 10.0),
            };
            self.sectors[id].threat = threat;
        }
    }
    pub fn load_data(
        &mut self,
        assets: &Path,
        file_tree: Option<&crate::core::FileTree>,
    ) -> io::Result<Option<&PlanetData>> {
        if self.load_planet_data && self.data.is_none() {
            let file = format!("planets/{}.json", self.name);
            let path = file_tree.map_or_else(|| assets.join(&file), |tree| tree.get(&file));
            if path.exists() {
                let value = crate::io::json_reader::parse(&std::fs::read_to_string(path)?)
                    .map_err(io::Error::other)?;
                let data: PlanetData = serde_json::from_value(value).map_err(io::Error::other)?;
                for &id in &data.attack_sectors {
                    if id >= 0 && (id as usize) < self.sectors.len() {
                        self.sectors[id as usize].generate_enemy_base = true;
                    }
                }
                self.data = Some(data);
            }
        }
        Ok(self.data.as_ref())
    }
    pub fn is_hidden(&self) -> bool {
        true
    }
}
impl std::ops::Deref for Planet {
    type Target = UnlockableContent;
    fn deref(&self) -> &Self::Target {
        &self.unlockable
    }
}
impl std::ops::DerefMut for Planet {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.unlockable
    }
}
