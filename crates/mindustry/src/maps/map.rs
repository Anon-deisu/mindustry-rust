// Source: core/src/mindustry/maps/Map.java
use crate::{
    arc::util::strings::{equals_ignore_case, strip_colors},
    content::{ContentRegistry, Planets},
    game::{Gamemode, Rules, Waves},
    ui::Bundle,
    world::meta::env,
};
use std::{
    cmp::Ordering,
    collections::{BTreeSet, HashMap},
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Debug)]
struct MapIdentity {
    file: PathBuf,
}

/// A retained original Map object identity and its final file. Reusing a file
/// path for a later import does not make the replacement the same Map object.
#[derive(Clone, Debug)]
pub struct MapRef {
    identity: Arc<MapIdentity>,
}

impl MapRef {
    pub fn file(&self) -> &Path {
        &self.identity.file
    }

    pub fn object_id(&self) -> usize {
        Arc::as_ptr(&self.identity) as usize
    }
}

impl PartialEq for MapRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.identity, &other.identity)
    }
}
impl Eq for MapRef {}
impl Hash for MapRef {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.object_id().hash(state);
    }
}

/// The enabled mod that supplied a map, separate from the map author's tags.
#[derive(Clone, Debug)]
pub struct MapMod {
    pub name: String,
    pub display_name: String,
}

/// Map metadata retained independently of the decoded world tiles.
#[derive(Clone, Debug)]
pub struct Map {
    pub custom: bool,
    pub tags: HashMap<String, String>,
    pub file: PathBuf,
    pub version: i32,
    pub workshop: bool,
    pub source_mod: Option<MapMod>,
    pub width: i32,
    pub height: i32,
    pub build: i32,
    pub teams: BTreeSet<i32>,
    pub spawns: i32,
    identity: Arc<MapIdentity>,
}

/// Map.tag resolves empty metadata against the current bundle at read time.
#[derive(Clone, Copy)]
pub struct MapLabels<'a> {
    map: &'a Map,
    unknown: &'a str,
}

impl<'a> MapLabels<'a> {
    pub fn name(self) -> &'a str {
        self.map.tag("name", self.unknown)
    }
    pub fn author(self) -> &'a str {
        self.map.tag("author", self.unknown)
    }
    pub fn description(self) -> &'a str {
        self.map.tag("description", self.unknown)
    }
    pub fn plain_name(self) -> String {
        strip_colors(self.name())
    }
    pub fn plain_author(self) -> String {
        strip_colors(self.author())
    }
    pub fn plain_description(self) -> String {
        strip_colors(self.description())
    }
}

impl Map {
    pub fn new(
        file: PathBuf,
        width: i32,
        height: i32,
        tags: HashMap<String, String>,
        custom: bool,
        version: i32,
        build: i32,
    ) -> Self {
        let identity = Arc::new(MapIdentity { file: file.clone() });
        Self {
            custom,
            tags,
            file,
            version,
            workshop: false,
            source_mod: None,
            width,
            height,
            build,
            teams: BTreeSet::new(),
            spawns: 0,
            identity,
        }
    }

    pub fn reference(&self) -> MapRef {
        MapRef {
            identity: Arc::clone(&self.identity),
        }
    }

    pub fn empty() -> Self {
        Self::from_tags(HashMap::new(), Path::new(""))
    }

    pub fn from_tags(tags: HashMap<String, String>, custom_map_directory: &Path) -> Self {
        let file =
            custom_map_directory.join(tags.get("name").map(String::as_str).unwrap_or("unknown"));
        Self::new(file, 0, 0, tags, true, -1, -1)
    }

    pub fn has_tag(&self, name: &str) -> bool {
        self.tags.get(name).is_some_and(|value| {
            !value
                .trim_matches(|character| character <= '\u{20}')
                .is_empty()
        })
    }

    pub fn tag<'a>(&'a self, name: &str, unknown_localized: &'a str) -> &'a str {
        if self.has_tag(name) {
            &self.tags[name]
        } else {
            unknown_localized
        }
    }

    pub fn localized<'a>(&'a self, bundle: &'a Bundle) -> MapLabels<'a> {
        MapLabels {
            map: self,
            unknown: bundle.get("unknown").unwrap_or("unknown"),
        }
    }

    pub fn name(&self) -> &str {
        self.tag("name", "unknown")
    }
    pub fn name_equals_ignore_case(&self, name: &str) -> bool {
        equals_ignore_case(self.name(), name)
    }
    pub fn author(&self) -> &str {
        self.tag("author", "unknown")
    }
    pub fn description(&self) -> &str {
        self.tag("description", "unknown")
    }
    pub fn plain_name(&self) -> String {
        strip_colors(self.name())
    }
    pub fn plain_author(&self) -> String {
        strip_colors(self.author())
    }
    pub fn plain_description(&self) -> String {
        strip_colors(self.description())
    }
    pub fn steam_id(&self) -> Option<&str> {
        self.tags.get("steamid").map(String::as_str)
    }
    pub fn is_default(&self) -> bool {
        !self.custom && self.source_mod.is_none()
    }
    pub fn steam_title(&self) -> &str {
        self.name()
    }
    pub fn steam_description(&self) -> &str {
        self.description()
    }
    pub fn steam_tag(&self) -> &'static str {
        "map"
    }
    pub fn create_steam_folder(
        &self,
        id: &str,
        temporary_directory: &Path,
    ) -> std::io::Result<PathBuf> {
        let folder = temporary_directory.join(format!("map_{id}"));
        std::fs::create_dir_all(&folder)?;
        std::fs::copy(&self.file, folder.join("map.msav"))?;
        Ok(folder)
    }
    pub fn create_steam_preview(&self, preview_directory: &Path) -> PathBuf {
        // Map.createSteamPreview tests Fi.extEquals(".png"); Fi.extension()
        // omits the dot, so even a workshop upload uses the map filename.
        let name = self.file.file_stem().unwrap().to_string_lossy();
        preview_directory.join(format!("{name}_v2.png"))
    }

    pub fn apply_rules(
        &self,
        mode: Gamemode,
        registry: &ContentRegistry,
        waves: &mut Waves,
        live_teams: &mut crate::game::TeamRules,
    ) -> Result<Rules, String> {
        let base = mode.map_defaults(live_teams);
        self.rules_with_base(base, registry, waves)
    }

    pub fn rules(&self, registry: &ContentRegistry, waves: &mut Waves) -> Result<Rules, String> {
        self.rules_with_base(Rules::default(), registry, waves)
    }

    pub fn rules_with_base(
        &self,
        base: Rules,
        registry: &ContentRegistry,
        waves: &mut Waves,
    ) -> Result<Rules, String> {
        let serialized = self.tags.get("rules").map(String::as_str).unwrap_or("{}");
        // Map.rules catches every decode/content error and returns a fresh
        // default Rules instance. Keep the caller's mode base only on success.
        let decoded = (|| {
            let value = crate::io::json_reader::parse(&serialized.replace("io.anuke.", ""))
                .map_err(|error| error.to_string())?;
            let mut rules = Rules::from_json_base(base, &value, registry)?;
            // JsonIO reads an explicit null planet as null. Map.rules assigns
            // serpulo for that case only *after* checking the scorching flag.
            if !value.get("planet").is_some_and(serde_json::Value::is_null)
                && rules.planet == Planets::SERPULO
                && rules.has_env(env::SCORCHING)
            {
                rules.planet = Planets::EREKIR;
            }
            if rules.spawns.is_empty() {
                rules.spawns = waves.get(registry)?.to_vec();
            }
            Ok::<_, String>(rules)
        })();
        Ok(decoded.unwrap_or_else(|error| {
            crate::arc::util::log::error!("[Map] {error}");
            Rules::default()
        }))
    }

    pub fn filters(
        &self,
        world: &crate::core::World,
        registry: &ContentRegistry,
    ) -> Result<Vec<super::filters::Filter>, String> {
        let build = self
            .tags
            .get("build")
            .and_then(|value| value.parse::<i32>().ok())
            .unwrap_or(-1);
        let serialized = self
            .tags
            .get("genfilters")
            .map(String::as_str)
            .unwrap_or("");
        if build < 83 && build != -1 && serialized.is_empty() {
            return Ok(Vec::new());
        }
        super::maps::read_filters(serialized, world, registry)
    }

    pub fn apply_filters(
        &self,
        world: &mut crate::core::World,
        combat: &mut crate::entities::CombatWorld,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        registry: &ContentRegistry,
        default_team: crate::TeamId,
        wave_team: crate::TeamId,
        mut run_logic: impl FnMut(
            &super::filters::LogicFilter,
            &mut crate::core::World,
            &mut crate::entities::CombatWorld,
            &mut crate::entities::UnitCombatAccess<'_>,
            &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        ) -> Result<(), String>,
    ) -> Result<(), String> {
        for mut filter in self.filters(world, registry)? {
            filter.randomize(&mut world.rng);
            filter.apply(
                world,
                combat,
                access,
                frame,
                default_team,
                wave_team,
                &mut run_logic,
            )?;
        }
        Ok(())
    }

    pub fn high_score_key(&self) -> String {
        format!(
            "hiscore{}{}",
            self.file
                .file_stem()
                .expect("Map file has no name")
                .to_string_lossy(),
            self.steam_id().unwrap_or("")
        )
    }

    pub fn preview_file(&self, preview_directory: &Path) -> PathBuf {
        let name = if self.workshop {
            self.file
                .parent()
                .and_then(Path::file_name)
                .expect("Workshop map has no parent")
        } else {
            self.file.file_stem().expect("Map file has no name")
        };
        preview_directory.join(format!("{}_v2.png", name.to_string_lossy()))
    }

    pub fn cache_file(&self, preview_directory: &Path) -> PathBuf {
        if self.workshop {
            let name = self
                .file
                .parent()
                .and_then(Path::file_name)
                .expect("Workshop map has no parent");
            preview_directory.join(format!("{}-workshop-cache.dat", name.to_string_lossy()))
        } else {
            let name = self.file.file_stem().expect("Map file has no name");
            preview_directory.join(format!("{}-cache_v2.dat", name.to_string_lossy()))
        }
    }

    pub fn extra_tags(&self) -> Vec<&'static str> {
        vec![if Gamemode::Attack.valid(self.spawns, self.teams.len()) {
            "attack"
        } else {
            "survival"
        }]
    }

    pub fn compare_to(&self, other: &Self) -> Ordering {
        other
            .workshop
            .cmp(&self.workshop)
            .then_with(|| other.custom.cmp(&self.custom))
            .then_with(|| {
                Gamemode::Pvp
                    .valid(self.spawns, self.teams.len())
                    .cmp(&Gamemode::Pvp.valid(other.spawns, other.teams.len()))
            })
            .then_with(|| {
                self.plain_name()
                    .encode_utf16()
                    .cmp(other.plain_name().encode_utf16())
            })
    }
}
