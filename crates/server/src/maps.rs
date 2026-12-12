// Source: core/src/mindustry/maps/Maps.java (ShuffleMode)
// Source: server/src/mindustry/server/ServerControl.java (host, maps, nextmap)
use mindustry::{
    arc::math::Rand, content::ContentRegistry, core::World, game::Gamemode,
    maps::{Map, map::MapRef},
};
use std::{collections::HashSet, fs, io, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShuffleMode {
    None,
    All,
    Custom,
    Builtin,
}
impl ShuffleMode {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "none" => Ok(Self::None),
            "all" => Ok(Self::All),
            "custom" => Ok(Self::Custom),
            "builtin" => Ok(Self::Builtin),
            _ => Err("Invalid shuffle mode.".into()),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::All => "all",
            Self::Custom => "custom",
            Self::Builtin => "builtin",
        }
    }
}

pub struct Maps {
    pub all: Vec<Map>,
    pub shuffle: ShuffleMode,
    pub next_override: Option<Map>,
    pub modded: HashSet<MapRef>,
    pub builtin_directory: PathBuf,
    pub custom_directory: PathBuf,
}
impl Maps {
    pub fn reload(
        &mut self,
        world: &World,
        registry: &ContentRegistry,
        mods: &mindustry::modding::mods::Mods,
    ) -> io::Result<Vec<String>> {
        let mut maps = Vec::new();
        let mut errors = Vec::new();
        for name in mindustry::maps::maps::DEFAULT_MAP_NAMES {
            let mut map = mindustry::io::map_io::read_map_info(
                &self.builtin_directory.join(format!("{name}.msav")),
                world,
                registry,
            )?;
            map.custom = false;
            maps.push(map);
        }
        for path in crate::runtime::files_recursive(&self.custom_directory)? {
            if path
                .extension()
                .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("msav"))
            {
                match mindustry::io::map_io::read_map_info(&path, world, registry) {
                    Ok(mut map) => {
                        map.custom = true;
                        maps.push(map);
                    }
                    Err(error) => errors.push(format!(
                        "Failed to load custom map file '{}': {error}",
                        path.display()
                    )),
                }
            }
        }
        // Mods.listFiles visits direct children only; nested sector maps stay in FileTree.
        let mut modded = HashSet::new();
        for loaded in mods.ordered_mods() {
            let directory = loaded.root.join("maps");
            if directory.is_dir() {
                for entry in fs::read_dir(&directory)? {
                    let file = entry?.path();
                    if file.is_dir() {
                        continue;
                    }
                    match mindustry::io::map_io::read_map_info(&file, world, registry) {
                        Ok(mut map) => {
                            map.custom = false;
                            modded.insert(map.reference());
                            maps.push(map);
                        }
                        Err(error) => errors.push(format!(
                            "Failed to load mod map file '{}': {error}",
                            file.display()
                        )),
                    }
                }
            }
        }
        maps.sort_by(Map::compare_to);
        self.all = maps;
        self.modded = modded;
        Ok(errors)
    }
    pub fn is_default(&self, map: &Map) -> bool {
        !map.custom && !self.modded.contains(&map.reference())
    }
    pub fn find(&self, name: &str) -> Option<&Map> {
        let name = mindustry::arc::util::strings::strip_colors(name).replace('_', " ");
        self.all.iter().find(|map| {
            map.plain_name()
                .replace('_', " ")
                .eq_ignore_ascii_case(&name)
        })
    }
    pub fn next(&mut self, mode: Gamemode, previous: &Map, random: &mut Rand) -> Option<Map> {
        if let Some(map) = self.next_override.take() {
            return Some(map);
        }
        self.shuffled(mode, previous, random)
    }
    pub fn shuffled(&self, mode: Gamemode, previous: &Map, random: &mut Rand) -> Option<Map> {
        let defaults = self.all.iter().filter(|map| self.is_default(map));
        let custom = self.all.iter().filter(|map| map.custom);
        let mut maps: Vec<_> = match self.shuffle {
            ShuffleMode::None => return None,
            ShuffleMode::All => defaults.chain(custom).collect(),
            ShuffleMode::Custom => {
                let custom: Vec<_> = custom.collect();
                if custom.is_empty() {
                    defaults.collect()
                } else {
                    custom
                }
            }
            ShuffleMode::Builtin => defaults.collect(),
        };
        // Arc Seq.shuffle consumes Mathf.random(0) for the last entry too.
        for index in (0..maps.len()).rev() {
            let other = random.random_int_max(index as i32) as usize;
            maps.swap(index, other);
        }
        let previous = previous.reference();
        maps.iter()
            .find(|map| {
                let pvp = !map.custom
                    && map
                        .file
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| mindustry::maps::maps::PVP_MAPS.contains(&name));
                (map.reference() != previous || maps.len() == 1)
                    && match mode {
                        Gamemode::Survival | Gamemode::Attack | Gamemode::Sandbox => !pvp,
                        Gamemode::Pvp => map.custom || pvp,
                        Gamemode::Editor => true,
                    }
            })
            .map(|map| (*map).clone())
    }
}
