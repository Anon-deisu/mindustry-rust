// Source: core/src/mindustry/mod/data/PatchAsset.java
use super::{DataAsset, DataAssetType};
use crate::io::{
    data::{Reads, Writes},
    json_io::pretty_print,
    json_reader::{Jval, normalize_hjson},
};
use std::{
    fmt, fs,
    io::{self, Read, Write},
    path::Path,
};

#[derive(Debug, Clone)]
pub struct PatchAsset {
    pub base: DataAsset,
    pub patch: String,
    pub json: Jval,
    pub error: bool,
    pub warnings: Vec<String>,
}

impl fmt::Display for PatchAsset {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.json {
            // At two columns every nonempty, nonnumeric container wraps,
            // exactly as in JsonIO's zero-column minimal formatter.
            object @ Jval::Object(_) => formatter.write_str(&pretty_print(object)),
            _ => formatter.write_str(&self.patch),
        }
    }
}

impl Default for PatchAsset {
    fn default() -> Self {
        Self {
            base: DataAsset::new(DataAssetType::Patch),
            patch: String::new(),
            json: Jval::String("error".into()),
            error: false,
            warnings: Vec::new(),
        }
    }
}

impl PatchAsset {
    /// The client supplies its UUID-v4 generator, replacing the Java static RNG.
    pub fn new(patch: String, random_uuid: impl FnOnce() -> String) -> Self {
        let mut asset = Self {
            patch,
            ..Self::default()
        };
        asset
            .base
            .set_path(&format!("patch-{}.json", random_uuid()));
        asset
    }
    pub fn data(&self) -> &[u8] {
        self.patch.as_bytes()
    }
    pub fn read_from_file(&mut self, path: &str, file: &Path) -> io::Result<()> {
        self.base.set_path(path);
        self.patch = String::from_utf8_lossy(&fs::read(file)?).into_owned();
        Ok(())
    }
    pub fn read_override(&mut self, path: &str, file: &Path) -> io::Result<()> {
        self.base.set_path(path);
        self.patch = normalize_hjson(&String::from_utf8_lossy(&fs::read(file)?))
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        Ok(())
    }
    pub fn read(&mut self, reader: &mut Reads<impl Read>) -> io::Result<()> {
        let length = usize::try_from(reader.read_i32()?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        self.patch = String::from_utf8_lossy(&reader.read_bytes(length)?).into_owned();
        Ok(())
    }
    pub fn write(&self, writer: &mut Writes<impl Write>) -> io::Result<()> {
        writer.write_i32(self.patch.len() as i32)?;
        writer.write_all(self.patch.as_bytes())
    }
}
