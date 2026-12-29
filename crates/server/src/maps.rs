// Source: core/src/mindustry/maps/Maps.java (load, getNextMap, ShuffleMode)
// Source: server/src/mindustry/server/ServerControl.java (host, maps, nextmap)
pub use mindustry::maps::maps::ShuffleMode;
use mindustry::{
    arc::{
        math::Rand,
        util::strings::{equals_ignore_case, strip_colors},
    },
    game::Gamemode,
    maps::{Map, maps::MapRotation},
};
use std::{io, path::PathBuf};

pub struct Maps {
    pub all: Vec<Map>,
    pub rotation: MapRotation,
    pub builtin_directory: PathBuf,
    pub custom_directory: PathBuf,
}
impl Maps {
    pub fn is_builtin(&self, map: &Map) -> bool {
        map.is_default()
    }

    pub fn reload(
        &mut self,
        build: i32,
        mods: &mindustry::modding::mods::Mods,
    ) -> io::Result<Vec<String>> {
        let mut errors = Vec::new();
        self.all = mindustry::maps::maps::load(
            &self.builtin_directory,
            &self.custom_directory,
            &[],
            mods,
            build,
            |message| errors.push(format!("[E] {message}")),
        )?;
        Ok(errors)
    }
    pub fn find(&self, name: &str) -> Option<&Map> {
        let name = strip_colors(name).replace('_', " ");
        self.all
            .iter()
            .find(|map| equals_ignore_case(&map.plain_name().replace('_', " "), &name))
    }
    pub fn next(&mut self, mode: Gamemode, previous: &Map, random: &mut Rand) -> Option<Map> {
        self.rotation.next(mode, Some(previous), &self.all, random)
    }
    pub fn shuffled(&self, mode: Gamemode, previous: &Map, random: &mut Rand) -> Option<Map> {
        // The host command requests a direct shuffle, not getNextMap.
        self.rotation
            .shuffle
            .next(mode, Some(previous), &self.all, random)
    }
}
