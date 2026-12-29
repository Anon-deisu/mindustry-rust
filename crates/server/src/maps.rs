// Source: core/src/mindustry/maps/Maps.java (load, getNextMap, ShuffleMode)
// Source: server/src/mindustry/server/ServerControl.java (host, maps, nextmap)
use mindustry::{arc::math::Rand, game::Gamemode, io::map_io::create_map, maps::Map};
use std::{io, path::PathBuf};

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
        build: i32,
        mods: &mindustry::modding::mods::Mods,
    ) -> io::Result<Vec<String>> {
        let mut maps = Vec::new();
        let mut errors = Vec::new();
        for name in mindustry::maps::maps::DEFAULT_MAP_NAMES {
            maps.push(create_map(
                &self.builtin_directory.join(format!("{name}.msav")),
                false,
                build,
            )?);
        }
        for path in crate::runtime::files_recursive(&self.custom_directory)? {
            if path
                .extension()
                .is_some_and(|extension| extension.to_string_lossy().eq_ignore_ascii_case("msav"))
            {
                match create_map(&path, true, build) {
                    Ok(map) => maps.push(map),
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
                    match create_map(&file, false, build) {
                        Ok(map) => maps.push(map),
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
        let name = mindustry::arc::util::strings::strip_colors(name)
            .replace('_', " ")
            .to_lowercase();
        self.all
            .iter()
            .find(|map| map.plain_name().replace('_', " ").to_lowercase() == name)
    }
    pub fn next(&mut self, mode: Gamemode, previous: &Map, random: &mut Rand) -> Option<Map> {
        // Maps.reload replaces the catalogue, not the map retained by nextmap.
        if let Some(map) = self.next_override.take() {
            return Some(map);
        }
        self.shuffled(mode, previous, random)
    }
    pub fn shuffled(&self, mode: Gamemode, previous: &Map, random: &mut Rand) -> Option<Map> {
        let mut maps: Vec<&Map> = Vec::new();
        if matches!(self.shuffle, ShuffleMode::All | ShuffleMode::Builtin)
            || (self.shuffle == ShuffleMode::Custom && !self.all.iter().any(|map| map.custom))
        {
            maps.extend(self.all.iter().filter(|map| self.is_builtin(map)));
        }
        if matches!(self.shuffle, ShuffleMode::All | ShuffleMode::Custom) {
            maps.extend(self.all.iter().filter(|map| map.custom));
        }
        for index in (0..maps.len()).rev() {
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
                (map.reference() != previous.reference() || maps.len() == 1)
                    && match mode {
                        Gamemode::Survival | Gamemode::Attack | Gamemode::Sandbox => !pvp,
                        Gamemode::Pvp => map.custom || pvp,
                        Gamemode::Editor => true,
                    }
            })
            .map(|map| (*map).clone())
    }
}
