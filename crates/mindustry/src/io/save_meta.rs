// Source: core/src/mindustry/io/SaveMeta.java
use crate::{game::Rules, maps::Map};
use std::{collections::BTreeMap, io};

#[derive(Clone, Debug)]
pub struct SaveMeta {
    pub version: i32,
    pub build: i32,
    pub timestamp: i64,
    pub time_played: i64,
    pub map: Option<Map>,
    pub wave: i32,
    pub rules: Rules,
    pub tags: BTreeMap<String, String>,
    pub mods: Vec<String>,
}
impl SaveMeta {
    pub fn new(
        version: i32,
        timestamp: i64,
        time_played: i64,
        build: i32,
        map_name: &str,
        wave: i32,
        rules: Rules,
        tags: BTreeMap<String, String>,
        maps: Option<&[Map]>,
    ) -> io::Result<Self> {
        let map = maps
            .and_then(|maps| maps.iter().find(|map| map.name() == map_name))
            .cloned();
        let mods = super::json_reader::parse(tags.get("mods").map_or("[]", String::as_str))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let mods = serde_json::from_value(mods)?;
        Ok(Self {
            version,
            build,
            timestamp,
            time_played,
            map,
            wave,
            rules,
            tags,
            mods,
        })
    }
    pub fn is_map(&self) -> bool {
        self.tags.contains_key("name")
    }
}
