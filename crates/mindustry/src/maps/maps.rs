// Source: core/src/mindustry/maps/Maps.java
use std::io::{self, Read, Write};
use crate::{content::{Blocks, ContentRegistry}, core::World, io::data::{Reads, Writes}};
use super::{Map, filters::{Filter, FilterKind, OreFilter, ScatterFilter}};

pub const DEFAULT_MAP_NAMES: [&str; 18] = ["maze", "fortress", "labyrinth", "islands", "tendrils", "caldera", "wasteland", "shattered", "fork", "triad", "mudFlats", "moltenLake", "archipelago", "debrisField", "domain", "veins", "glacier", "passage"];
pub const PVP_MAPS: [&str; 3] = ["veins", "glacier", "passage"];

pub fn read_filters(serialized: &str, world: &World, registry: &ContentRegistry) -> Result<Vec<Filter>, String> {
    if serialized.is_empty() {
        let mut filters = Vec::new();
        for block in &world.blocks {
            if block.is_floor() && block.in_editor {
                if let Some(decoration) = world.floors[&block.id].decoration {
                    if decoration != Blocks::AIR {
                        let mut filter = ScatterFilter::new(Blocks::AIR);
                        filter.floor_onto = block.id;
                        filter.block = decoration;
                        filters.push(Filter::new(FilterKind::Scatter(filter)));
                    }
                }
            }
        }
        add_default_ores(&mut filters, world);
        Ok(filters)
    } else {
        let value = crate::io::json_reader::parse(serialized).map_err(|error| error.to_string())?;
        value.as_array().ok_or("Generation filters must be an array")?.iter().map(|value| Filter::from_json(value, registry)).collect()
    }
}

pub fn add_default_ores(filters: &mut Vec<Filter>, world: &World) {
    for block in &world.blocks {
        if block.is_overlay() && world.floors[&block.id].ore_default {
            let floor = &world.floors[&block.id];
            let mut filter = OreFilter::new(Blocks::ORE_COPPER, Blocks::AIR);
            filter.threshold = floor.ore_threshold;
            filter.scale = floor.ore_scale;
            filter.ore = block.id;
            filters.push(Filter::new(FilterKind::Ore(filter)));
        }
    }
}

pub fn write_filters(filters: &[Filter], registry: &ContentRegistry) -> Result<String, String> {
    let values = filters.iter().map(|filter| filter.to_json(registry)).collect::<Result<Vec<_>, _>>()?;
    serde_json::to_string(&serde_json::Value::Array(values)).map_err(|error| error.to_string())
}

pub fn write_cache(map: &Map, output: &mut impl Write) -> io::Result<()> {
    let mut output = Writes::new(output);
    output.write_u8(0)?;
    output.write_i32(map.spawns)?;
    output.write_u8(map.teams.len() as u8)?;
    for team in &map.teams { output.write_u8(*team as u8)?; }
    Ok(())
}

pub fn read_cache(map: &mut Map, input: &mut impl Read) -> io::Result<()> {
    let mut input = Reads::new(input);
    let _version = input.read_u8()?;
    map.spawns = input.read_i32()?;
    let teams = input.read_i8()?;
    for _ in 0..teams { map.teams.insert(input.read_u8()? as i32); }
    Ok(())
}
