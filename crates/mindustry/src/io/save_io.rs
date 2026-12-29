// Source: core/src/mindustry/io/SaveIO.java
// Source: core/src/mindustry/io/MapIO.java (generatePreview)
use super::{
    data::{Reads, Writes},
    save_file_reader::{read_region, read_string_map, skip_chunk},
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
    get_stream(file)
        .and_then(|mut input| get_meta(&mut input, registry, maps))
        .or_else(|error| {
            crate::arc::util::log::error!("[SaveIO] {error}");
            get_backup_stream(file).and_then(|mut input| get_meta(&mut input, registry, maps))
        })
}

pub fn is_save_valid(
    file: &Path,
    registry: &crate::content::ContentRegistry,
    maps: Option<&[crate::maps::Map]>,
) -> bool {
    // SaveIO.isSaveFileValid probes both streams without the load-time error log.
    let valid = |path: &Path| {
        get_stream(path)
            .and_then(|mut input| get_meta(&mut input, registry, maps))
            .is_ok()
    };
    valid(file) || valid(&backup_file_for(file))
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
        let mut input = Reads::new(bytes);
        let tags = read_string_map(&mut input)?;
        if input.position() as usize != bytes.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "meta region read length mismatch: {} / {}",
                    input.position(),
                    bytes.len()
                ),
            ));
        }
        Ok(tags)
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
    Ok(SaveDocument { version, regions })
}
pub fn read_file(file: &Path) -> io::Result<SaveDocument> {
    read_document(&mut get_stream(file)?)
}
/// MapIO skips the patch chunk and stops before entities, markers and custom data.
pub fn read_map_file(file: &Path) -> io::Result<SaveDocument> {
    read_map_document(&mut get_stream(file)?)
}
fn read_map_document<R: Read>(input: &mut Reads<R>) -> io::Result<SaveDocument> {
    read_header(input)?;
    let version = read_version(input)?;
    let mut regions = Vec::new();
    for &name in region_names(version)? {
        if name == "patches" {
            // Save11 places patches after the content header, Save12+ before it.
            skip_chunk(input)?;
            continue;
        }
        let length = array_length(input.read_i32()?)?;
        regions.push(SaveRegion {
            name,
            bytes: input.read_bytes(length)?,
        });
        if name == "map" {
            break;
        }
    }
    Ok(SaveDocument { version, regions })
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

#[cfg(test)]
mod tests {
    use super::{SaveDocument, SaveRegion, read_document};
    use crate::io::data::{Reads, Writes};

    #[test]
    fn metadata_region_must_be_consumed_exactly() {
        let mut document = SaveDocument {
            version: 13,
            regions: vec![SaveRegion {
                name: "meta",
                bytes: vec![0, 0],
            }],
        };
        assert!(document.metadata().unwrap().is_empty());
        document.regions[0].bytes.push(0);
        assert!(document.metadata().is_err());
    }

    #[test]
    fn document_reader_stops_after_the_declared_save_regions() {
        let mut bytes = Writes::new(Vec::new());
        bytes.write_all(&super::HEADER).unwrap();
        bytes.write_i32(13).unwrap();
        for _ in super::region_names(13).unwrap() {
            bytes.write_i32(0).unwrap();
        }
        bytes.write_i32(0x12345678).unwrap();
        let document = read_document(&mut Reads::new(bytes.into_inner().as_slice())).unwrap();
        assert_eq!(
            document.regions.len(),
            super::region_names(13).unwrap().len()
        );
    }

    #[test]
    fn map_reader_stops_before_entities_and_later_regions() {
        let mut bytes = Writes::new(Vec::new());
        bytes.write_all(&super::HEADER).unwrap();
        bytes.write_i32(13).unwrap();
        for value in [1, 2, 3, 4] {
            bytes.write_i32(1).unwrap();
            bytes.write_u8(value).unwrap();
        }
        bytes.write_i32(100).unwrap();
        let document =
            super::read_map_document(&mut Reads::new(bytes.into_inner().as_slice())).unwrap();
        assert_eq!(document.regions.last().unwrap().name, "map");
        assert!(document.region("patches").is_none());
        assert_eq!(document.region("content").unwrap(), &[3]);
        assert_eq!(document.region("map").unwrap(), &[4]);
    }
}
