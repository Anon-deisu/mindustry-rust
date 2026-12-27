// Source: core/src/mindustry/maps/Maps.java (ShuffleMode)
// Source: server/src/mindustry/server/ServerControl.java (host, maps, nextmap)
use mindustry::{
    arc::math::Rand, content::ContentRegistry, core::World, game::Gamemode, maps::Map,
};
use std::{
    io,
    path::{Path, PathBuf},
};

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
    pub next_override: Option<PathBuf>,
    pub builtin_directory: PathBuf,
    pub custom_directory: PathBuf,
}
impl Maps {
    /// Java's `Maps.defaultMaps()` excludes maps supplied by mods.  A mod map
    /// is loaded with `custom == false`, so the path is the only provenance
    /// retained by the Rust `Map` value.
    pub fn is_builtin(&self, map: &Map) -> bool {
        map.file.starts_with(&self.builtin_directory)
    }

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
        for loaded in mods.ordered_mods() {
            let directory = loaded.root.join("maps");
            if directory.is_dir() {
                for file in crate::runtime::files_recursive(&directory)? {
                    match mindustry::io::map_io::read_map_info(&file, world, registry) {
                        Ok(mut map) => {
                            map.custom = false;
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
        Ok(errors)
    }
    pub fn find(&self, name: &str) -> Option<&Map> {
        let name = mindustry::arc::util::strings::strip_colors(name).replace('_', " ");
        self.all.iter().find(|map| {
            map.plain_name()
                .replace('_', " ")
                .eq_ignore_ascii_case(&name)
        })
    }
    pub fn next(&mut self, mode: Gamemode, previous: &Path, random: &mut Rand) -> Option<Map> {
        if let Some(path) = self.next_override.take() {
            return self.all.iter().find(|map| map.file == path).cloned();
        }
        self.shuffled(mode, previous, random)
    }
    pub fn shuffled(&self, mode: Gamemode, previous: &Path, random: &mut Rand) -> Option<Map> {
        let custom = self.all.iter().any(|map| map.custom);
        let mut maps: Vec<_> = self
            .all
            .iter()
            .filter(|map| match self.shuffle {
                ShuffleMode::None => false,
                ShuffleMode::All => map.custom || self.is_builtin(map),
                ShuffleMode::Custom => {
                    if custom {
                        map.custom
                    } else {
                        self.is_builtin(map)
                    }
                }
                ShuffleMode::Builtin => self.is_builtin(map),
            })
            .collect();
        for index in (1..maps.len()).rev() {
            let other = random.next_int_bound((index + 1) as i32) as usize;
            maps.swap(index, other);
        }
        maps.iter()
            .find(|map| {
                let pvp = !map.custom
                    && self.is_builtin(map)
                    && map
                        .file
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .is_some_and(|name| mindustry::maps::maps::PVP_MAPS.contains(&name));
                (map.file != previous || maps.len() == 1)
                    && match mode {
                        Gamemode::Survival | Gamemode::Attack | Gamemode::Sandbox => !pvp,
                        Gamemode::Pvp => map.custom || pvp,
                        Gamemode::Editor => true,
                    }
            })
            .map(|map| (*map).clone())
    }
}
