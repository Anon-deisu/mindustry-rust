// Source: core/src/mindustry/mod/data/ContentAsset.java
use super::{DataAsset, DataAssetType};
use crate::{
    ctype::ContentType,
    io::data::{Reads, Writes},
    modding::{data_asset_cache::DataAssetCache, data_patcher::PatchTarget},
};
use std::{
    cmp::Ordering,
    fs,
    io::{self, Read, Write},
    path::Path,
};

#[derive(Debug, Clone)]
pub struct ContentAsset {
    pub base: DataAsset,
    pub content_type: ContentType,
    pub data: String,
    pub warnings: Vec<String>,
    pub content: Option<PatchTarget>,
    pub errored: bool,
}

impl Default for ContentAsset {
    fn default() -> Self {
        Self {
            base: DataAsset::new(DataAssetType::Content),
            content_type: ContentType::Unit,
            data: String::new(),
            warnings: Vec::new(),
            content: None,
            errored: false,
        }
    }
}
impl ContentAsset {
    pub const LOADABLE_CONTENT: [ContentType; 6] = [
        ContentType::Item,
        ContentType::Block,
        ContentType::Liquid,
        ContentType::Status,
        ContentType::Unit,
        ContentType::Weather,
    ];
    pub fn new(path: &str, content_type: ContentType, data: String) -> Self {
        let mut asset = Self {
            content_type,
            data,
            ..Self::default()
        };
        asset.base.set_path(path);
        asset
    }
    pub fn hash_data(&self) -> String {
        format!(
            "{}_{}",
            self.content_type.name(),
            DataAssetCache::encode_hash(&DataAssetCache::hash(self.data.as_bytes()))
        )
    }
    pub fn read_override(
        &mut self,
        path: &str,
        file: &Path,
        content_type: ContentType,
    ) -> io::Result<()> {
        self.content_type = content_type;
        self.base.set_path(path);
        self.data = String::from_utf8_lossy(&fs::read(file)?).into_owned();
        Ok(())
    }
    pub fn full_path(&self) -> String {
        format!(
            "{}/{}/{}",
            self.base.asset_type.folder(),
            self.content_type.folder_name(),
            self.base.path
        )
    }
    pub fn data(&self) -> &[u8] {
        self.data.as_bytes()
    }
    pub fn read(&mut self, reader: &mut Reads<impl Read>) -> io::Result<()> {
        let ordinal = reader.read_i16()?;
        self.content_type = ContentType::ALL[ordinal as usize];
        let length = usize::try_from(reader.read_i32()?)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        self.data = String::from_utf8_lossy(&reader.read_bytes(length)?).into_owned();
        Ok(())
    }
    pub fn write(&self, writer: &mut Writes<impl Write>) -> io::Result<()> {
        writer.write_i16(self.content_type as i16)?;
        writer.write_i32(self.data.len() as i32)?;
        writer.write_all(self.data.as_bytes())
    }
    pub fn compare_to(&self, other: &Self) -> Ordering {
        self.content_type
            .cmp(&other.content_type)
            .then_with(|| self.base.compare_to(&other.base))
    }
}
