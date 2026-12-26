// Source: core/src/mindustry/io/SaveIO.java
use super::{
    data::{Reads, Writes},
    save_file_reader::{read_region, read_string_map},
    type_io::array_length,
};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

pub const HEADER: [u8; 4] = *b"MSAV";
pub const CURRENT_VERSION: i32 = 13;

pub fn read_header<R: Read>(input: &mut Reads<R>) -> io::Result<()> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    if bytes != HEADER {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Incorrect header! Expecting: {HEADER:?}; Actual: {bytes:?}"),
        ));
    }
    Ok(())
}
pub fn read_version<R: Read>(input: &mut Reads<R>) -> io::Result<i32> {
    let version = input.read_i32()?;
    if !(1..=CURRENT_VERSION).contains(&version) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "Unknown save version: {version}. Are you trying to load a save from a newer version?"
            ),
        ));
    }
    Ok(version)
}
pub fn get_stream(file: &Path) -> io::Result<Reads<ZlibDecoder<File>>> {
    Ok(Reads::new(ZlibDecoder::new(File::open(file)?)))
}
pub fn get_backup_stream(file: &Path) -> io::Result<Reads<ZlibDecoder<File>>> {
    get_stream(&backup_file_for(file))
}
pub fn file_for(directory: &Path, slot: i32) -> PathBuf {
    directory.join(format!("{slot}.msav"))
}
pub fn backup_file_for(file: &Path) -> PathBuf {
    let name = file
        .file_name()
        .expect("save file has a name")
        .to_string_lossy();
    let extension = file
        .extension()
        .map_or(std::borrow::Cow::Borrowed(""), |s| s.to_string_lossy());
    file.with_file_name(format!("{name}-backup.{extension}"))
}
pub fn read_metadata<R: Read>(input: &mut Reads<R>) -> io::Result<(i32, BTreeMap<String, String>)> {
    read_header(input)?;
    let version = read_version(input)?;
    let mut tags = BTreeMap::new();
    read_region("meta", input, |input| {
        tags = read_string_map(input)?;
        Ok(())
    })?;
    Ok((version, tags))
}

pub fn get_meta<R: Read>(
    input: &mut Reads<R>,
    registry: &crate::content::ContentRegistry,
    maps: Option<&[crate::maps::Map]>,
) -> io::Result<super::SaveMeta> {
    meta_from_tags(read_meta_tags(input)?, registry, maps)
}

/// The IO-only part of SaveVersion.getMeta. Its StringMap can cross the loading
/// worker boundary without moving runtime content or objective objects.
pub(crate) fn read_meta_tags<R: Read>(
    input: &mut Reads<R>,
) -> io::Result<BTreeMap<String, String>> {
    read_header(input)?;
    read_version(input)?;
    input.read_i32()?; // SaveVersion.getMeta deliberately ignores the metadata region length.
    read_string_map(input)
}

/// Complete metadata construction on the thread that owns canonical game data.
/// Parsing Rules and mods is part of getMeta success, not merely reading tags.
pub(crate) fn meta_from_tags(
    tags: BTreeMap<String, String>,
    registry: &crate::content::ContentRegistry,
    maps: Option<&[crate::maps::Map]>,
) -> io::Result<super::SaveMeta> {
    let rules = super::json_io::read(tags.get("rules").map_or("{}", String::as_str), registry)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    let integer =
        |key| crate::arc::util::strings::parse_int(tags.get(key).map_or("", String::as_str), 0);
    let long =
        |key| crate::arc::util::strings::parse_long(tags.get(key).map_or("", String::as_str), 0);
    let version = integer("version");
    let saved = long("saved");
    let playtime = long("playtime");
    let build = integer("build");
    let wave = integer("wave");
    let name = tags.get("mapname").cloned().unwrap_or_default();
    super::SaveMeta::new(
        version, saved, playtime, build, &name, wave, rules, tags, maps,
    )
}

/// SaveIO.getMeta(Fi): the backup is a separately parsed save, not cached metadata.
pub fn get_meta_file(
    file: &Path,
    registry: &crate::content::ContentRegistry,
    maps: Option<&[crate::maps::Map]>,
) -> io::Result<super::SaveMeta> {
    // Metadata is used to decide whether a slot is loadable. Drain the
    // decompressor after parsing it so a damaged zlib trailer cannot pass as a
    // valid save and mask a usable backup.
    get_stream(file)
        .and_then(|mut input| get_meta_checked(&mut input, registry, maps))
        .or_else(|_| {
            get_backup_stream(file)
                .and_then(|mut input| get_meta_checked(&mut input, registry, maps))
        })
}

fn get_meta_checked<R: Read>(
    input: &mut Reads<R>,
    registry: &crate::content::ContentRegistry,
    maps: Option<&[crate::maps::Map]>,
) -> io::Result<super::SaveMeta> {
    let tags = read_meta_tags(input)?;
    drain_to_end(input)?;
    meta_from_tags(tags, registry, maps)
}

fn drain_to_end<R: Read>(input: &mut Reads<R>) -> io::Result<()> {
    let mut bytes = [0; 8192];
    while input.read(&mut bytes)? != 0 {}
    Ok(())
}

pub fn is_save_valid(
    file: &Path,
    registry: &crate::content::ContentRegistry,
    maps: Option<&[crate::maps::Map]>,
) -> bool {
    get_meta_file(file, registry, maps).is_ok()
}

/// Serialized regions are retained intact until their domain loaders run.
/// This is a wire document, not a substitute for a loaded game state.
#[derive(Clone, Debug)]
pub struct SaveDocument {
    pub version: i32,
    pub regions: Vec<SaveRegion>,
}
#[derive(Clone, Debug)]
pub struct SaveRegion {
    pub name: &'static str,
    pub bytes: Vec<u8>,
}
impl SaveDocument {
    pub fn region(&self, name: &str) -> Option<&[u8]> {
        self.regions
            .iter()
            .find(|region| region.name == name)
            .map(|region| region.bytes.as_slice())
    }
    pub fn metadata(&self) -> io::Result<BTreeMap<String, String>> {
        let bytes = self
            .region("meta")
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing meta region"))?;
        read_string_map(&mut Reads::new(bytes))
    }
}
pub fn region_names(version: i32) -> io::Result<&'static [&'static str]> {
    Ok(match version {
        1..=6 => &["meta", "content", "map", "entities"],
        7 => &["meta", "content", "map", "entities", "custom"],
        8..=10 => &["meta", "content", "map", "entities", "markers", "custom"],
        11 => &[
            "meta", "content", "patches", "map", "entities", "markers", "custom",
        ],
        12..=13 => &[
            "meta", "patches", "content", "map", "entities", "markers", "custom",
        ],
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unknown save version: {version}"),
            ));
        }
    })
}
pub fn read_document<R: Read>(input: &mut Reads<R>) -> io::Result<SaveDocument> {
    read_header(input)?;
    let version = read_version(input)?;
    let mut regions = Vec::new();
    for &name in region_names(version)? {
        let length = array_length(input.read_i32()?)?;
        regions.push(SaveRegion {
            name,
            bytes: input.read_bytes(length)?,
        });
    }
    // Consume the decoder to its end.  Besides rejecting bytes after the last
    // save region, this makes zlib verify its checksum; stopping exactly at the
    // final region otherwise lets a damaged trailer pass as a valid save.
    if input.has_remaining()? {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "trailing bytes after save regions",
        ));
    }
    Ok(SaveDocument { version, regions })
}
pub fn read_file(file: &Path) -> io::Result<SaveDocument> {
    read_document(&mut get_stream(file)?)
}
pub fn write_document<W: Write>(output: &mut Writes<W>, document: &SaveDocument) -> io::Result<()> {
    let names = region_names(document.version)?;
    if document.regions.len() != names.len()
        || document
            .regions
            .iter()
            .zip(names)
            .any(|(r, name)| r.name != *name)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "save regions do not match the selected format version",
        ));
    }
    output.write_all(&HEADER)?;
    output.write_i32(document.version)?;
    for region in &document.regions {
        output.write_i32(region.bytes.len() as i32)?;
        output.write_all(&region.bytes)?;
    }
    Ok(())
}
pub fn write_file(file: &Path, document: &SaveDocument) -> io::Result<()> {
    let mut output = open_output(file)?;
    write_document(&mut output, document)?;
    output.into_inner().finish()?;
    Ok(())
}

pub(crate) fn open_output(file: &Path) -> io::Result<Writes<ZlibEncoder<File>>> {
    Ok(Writes::new(ZlibEncoder::new(
        File::create(file)?,
        Compression::default(),
    )))
}
