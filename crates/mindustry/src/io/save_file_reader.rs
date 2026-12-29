// Source: core/src/mindustry/io/SaveFileReader.java
use super::data::{Reads, Writes};
use crate::core::Logic;
use std::collections::BTreeMap;
use std::io::{self, Read, Write};

pub const FALLBACK: &[(&str, &str)] = &[
    ("dart-mech-pad", "legacy-mech-pad"),
    ("dart-ship-pad", "legacy-mech-pad"),
    ("javelin-ship-pad", "legacy-mech-pad"),
    ("trident-ship-pad", "legacy-mech-pad"),
    ("glaive-ship-pad", "legacy-mech-pad"),
    ("alpha-mech-pad", "legacy-mech-pad"),
    ("tau-mech-pad", "legacy-mech-pad"),
    ("omega-mech-pad", "legacy-mech-pad"),
    ("delta-mech-pad", "legacy-mech-pad"),
    ("draug-factory", "legacy-unit-factory"),
    ("spirit-factory", "legacy-unit-factory"),
    ("phantom-factory", "legacy-unit-factory"),
    ("wraith-factory", "legacy-unit-factory"),
    ("ghoul-factory", "legacy-unit-factory-air"),
    ("revenant-factory", "legacy-unit-factory-air"),
    ("dagger-factory", "legacy-unit-factory"),
    ("crawler-factory", "legacy-unit-factory"),
    ("titan-factory", "legacy-unit-factory-ground"),
    ("fortress-factory", "legacy-unit-factory-ground"),
    ("mass-conveyor", "payload-conveyor"),
    ("vestige", "scepter"),
    ("turbine-generator", "steam-generator"),
    ("rocks", "stone-wall"),
    ("sporerocks", "spore-wall"),
    ("icerocks", "ice-wall"),
    ("dunerocks", "dune-wall"),
    ("sandrocks", "sand-wall"),
    ("shalerocks", "shale-wall"),
    ("snowrocks", "snow-wall"),
    ("saltrocks", "salt-wall"),
    ("dirtwall", "dirt-wall"),
    ("ignarock", "basalt"),
    ("holostone", "dacite"),
    ("holostone-wall", "dacite-wall"),
    ("rock", "boulder"),
    ("snowrock", "snow-boulder"),
    ("cliffs", "stone-wall"),
    ("craters", "crater-stone"),
    ("deepwater", "deep-water"),
    ("water", "shallow-water"),
    ("sand", "sand-floor"),
    ("slag", "molten-slag"),
    ("cryofluidmixer", "cryofluid-mixer"),
    ("block-forge", "constructor"),
    ("block-unloader", "payload-unloader"),
    ("block-loader", "payload-loader"),
    ("thermal-pump", "impulse-pump"),
    ("alloy-smelter", "surge-smelter"),
    ("steam-vent", "rhyolite-vent"),
    ("fabricator", "tank-fabricator"),
    ("basic-reconstructor", "refabricator"),
];

pub const MOD_CONTENT_NAME_MAP: &[(&str, &str)] = &[
    ("craters", "crater-stone"),
    ("deepwater", "deep-water"),
    ("water", "shallow-water"),
    ("slag", "molten-slag"),
];

pub fn map_fallback(name: &str) -> &str {
    FALLBACK
        .iter()
        .find(|(old, _)| *old == name)
        .map_or(name, |(_, new)| new)
}

pub fn write_chunk<W: Write>(
    output: &mut Writes<W>,
    runner: impl FnOnce(&mut Writes<Vec<u8>>) -> io::Result<()>,
) -> io::Result<()> {
    let mut chunk = Writes::new(Vec::new());
    runner(&mut chunk)?;
    let bytes = chunk.into_inner();
    output.write_i32(bytes.len() as i32)?;
    output.write_all(&bytes)
}

pub fn read_chunk<R: Read>(
    input: &mut Reads<R>,
    runner: impl FnOnce(&mut Reads<R>, i32) -> io::Result<()>,
) -> io::Result<i32> {
    let length = input.read_i32()?;
    if length < 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("negative chunk length: {length}"),
        ));
    }
    runner(input, length)?;
    Ok(length)
}

pub fn read_region<R: Read>(
    name: &str,
    input: &mut Reads<R>,
    runner: impl FnOnce(&mut Reads<R>) -> io::Result<()>,
) -> io::Result<()> {
    let start = input.position();
    let length = read_chunk(input, |input, _| runner(input))
        .map_err(|e| io::Error::new(e.kind(), format!("Error reading region \"{name}\": {e}")))?;
    let actual = input.position() - start - 4;
    if length as i64 != actual as i64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Error reading region \"{name}\": read length mismatch. Expected: {length}; Actual: {actual}"
            ),
        ));
    }
    Ok(())
}

pub fn write_region<W: Write>(
    name: &str,
    output: &mut Writes<W>,
    runner: impl FnOnce(&mut Writes<Vec<u8>>) -> io::Result<()>,
) -> io::Result<()> {
    write_chunk(output, runner)
        .map_err(|e| io::Error::new(e.kind(), format!("Error writing region \"{name}\": {e}")))
}

pub fn skip_chunk<R: Read>(input: &mut Reads<R>) -> io::Result<()> {
    let length = input.read_i32()?;
    skip(input, length)
}

pub fn read_legacy_short_chunk<R: Read>(
    input: &mut Reads<R>,
    runner: impl FnOnce(&mut Reads<R>, u16) -> io::Result<()>,
) -> io::Result<u16> {
    let length = input.read_u16()?;
    runner(input, length)?;
    Ok(length)
}

pub fn skip_legacy_short_chunk<R: Read>(input: &mut Reads<R>) -> io::Result<()> {
    let length = input.read_u16()?;
    skip(input, length as i32)
}

fn skip<R: Read>(input: &mut Reads<R>, length: i32) -> io::Result<()> {
    if length < 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("negative chunk length: {length}"),
        ));
    }
    let skipped = input.skip_bytes(length as usize)?;
    if length as i64 != skipped as i64 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            format!("Could not skip bytes. Expected length: {length}; Actual length: {skipped}"),
        ));
    }
    Ok(())
}

pub fn write_string_map<W: Write>(
    output: &mut Writes<W>,
    map: &BTreeMap<String, String>,
) -> io::Result<()> {
    output.write_i16(map.len() as i16)?;
    for (key, value) in map {
        output.write_utf(key)?;
        output.write_utf(value)?;
    }
    Ok(())
}

pub fn read_string_map<R: Read>(input: &mut Reads<R>) -> io::Result<BTreeMap<String, String>> {
    let length = input.read_i16()?;
    let mut map = BTreeMap::new();
    for _ in 0..length {
        map.insert(input.read_utf()?, input.read_utf()?);
    }
    Ok(map)
}

pub trait CustomChunk {
    fn write(&mut self, output: &mut dyn Write, logic: &Logic) -> io::Result<()>;
    fn read(&mut self, input: &mut dyn Read, logic: &mut Logic) -> io::Result<()>;
    fn read_with_length(
        &mut self,
        input: &mut dyn Read,
        _length: i32,
        logic: &mut Logic,
    ) -> io::Result<()> {
        self.read(input, logic)
    }
    fn should_write(&self, _logic: &Logic) -> bool {
        true
    }
    fn write_net(&self) -> bool {
        true
    }
}
