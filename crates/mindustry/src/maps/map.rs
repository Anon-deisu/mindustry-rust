// Source: core/src/mindustry/maps/Map.java
use crate::{
    arc::util::strings::strip_colors,
    content::{ContentRegistry, Planets},
    game::{Gamemode, Rules, Waves},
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

/// Map metadata retained independently of the decoded world tiles.
#[derive(Clone, Debug)]
pub struct Map {
    pub custom: bool,
    pub tags: HashMap<String, String>,
    pub file: PathBuf,
    pub version: i32,
    pub workshop: bool,
    pub width: i32,
    pub height: i32,
    pub build: i32,
    pub teams: BTreeSet<i32>,
    pub spawns: i32,
    identity: Arc<MapIdentity>,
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

    pub fn name(&self) -> &str {
        self.tag("name", "unknown")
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
    pub fn steam_title(&self) -> &str {
        self.name()
    }
    pub fn steam_description(&self) -> &str {
        self.description()
    }
    pub fn steam_tag(&self) -> &'static str {
        "map"
    }

    pub fn apply_rules(
        &self,
        mode: Gamemode,
        registry: &ContentRegistry,
        waves: &mut Waves,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<Rules, String> {
        let mut base = Rules::default();
        mode.apply(&mut base);
        self.rules_with_base(base, registry, waves, read)
    }

    pub fn play_rules(
        &self,
        mode: Gamemode,
        current: &crate::game::RulesRef,
        registry: &ContentRegistry,
        waves: &mut Waves,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<Rules, String> {
        self.rules_with_base(mode.map_preset(current), registry, waves, read)
    }

    pub fn rules(&self, registry: &ContentRegistry, waves: &mut Waves, read: &crate::io::json_io::JsonReadContext<'_>) -> Result<Rules, String> {
        self.rules_with_base(Rules::default(), registry, waves, read)
    }

    pub fn rules_with_base(
        &self,
        base: Rules,
        registry: &ContentRegistry,
        waves: &mut Waves,
        read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<Rules, String> {
        let result: Result<Rules, String> = (|| {
            let serialized = self.tags.get("rules").map(String::as_str).unwrap_or("{}");
            let value = crate::io::json_io::parse_fields(serialized)?;
            let mut rules = Rules::from_json_base(base, &value, registry, read)?;
            // Map.rules promotes Serpulo before resolving an explicit null planet.
            if rules.planet == Planets::SERPULO && rules.has_env(env::SCORCHING)
                && !value.get("planet").is_some_and(serde_json::Value::is_null)
            {
                rules.planet = Planets::EREKIR;
            }
            if rules.spawns.is_empty() {
                rules.spawns = waves.get(registry)?;
            }
            Ok(rules)
        })();

        match result {
            Ok(rules) => Ok(rules),
            Err(error) => {
                // Map.rules catches every failure and returns a fresh Rules instance.
                eprintln!("[Map.rules] {error}");
                Ok(Rules::default())
            }
        }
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
