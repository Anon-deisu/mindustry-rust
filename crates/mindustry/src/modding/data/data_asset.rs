// Source: core/src/mindustry/mod/data/DataAsset.java
use super::DataAssetType;
use crate::io::data::{Reads, Writes};
use crate::modding::data_asset_cache::DataAssetCache;
use std::{
    cmp::Ordering,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone)]
pub struct DataAsset {
    // DataManager moves and sorts assets. JS references identify the asset,
    // not its path or its former position in the ordered list.
    pub(crate) identity: std::sync::Arc<()>,
    pub path: String,
    pub name: String,
    pub byte_hash: Option<[u8; 32]>,
    pub string_hash: Option<String>,
    pub asset_type: DataAssetType,
    override_cache_file: Option<PathBuf>,
}

impl DataAsset {
    pub fn new(asset_type: DataAssetType) -> Self {
        Self {
            identity: std::sync::Arc::new(()),
            path: String::new(),
            name: String::new(),
            byte_hash: None,
            string_hash: None,
            asset_type,
            override_cache_file: None,
        }
    }
    pub fn update_data(&mut self, data: &[u8], cache: &mut DataAssetCache) -> io::Result<()> {
        self.set_hash(cache.add(data)?);
        Ok(())
    }
    pub fn set_hash(&mut self, hash: [u8; 32]) {
        self.string_hash = Some(DataAssetCache::encode_hash(&hash));
        self.byte_hash = Some(hash);
    }
    pub fn set_path(&mut self, path: &str) {
        self.path = path.replace('\\', "/");
        let file_name = self.path.rsplit('/').next().unwrap();
        self.name = match file_name.rfind('.') {
            Some(index) => file_name[..index].into(),
            None => file_name.into(),
        };
    }
    pub fn full_path(&self) -> String {
        format!("{}/{}", self.asset_type.folder(), self.path)
    }
    pub fn is_always_embedded(&self) -> bool {
        self.asset_type.embedded()
    }
    pub fn is_cached(&self, cache: &DataAssetCache) -> bool {
        self.override_cache_file.is_some()
            || self
                .string_hash
                .as_deref()
                .is_some_and(|hash| cache.has(hash))
    }
    pub fn cache_file(&self, cache: &DataAssetCache) -> Option<PathBuf> {
        self.override_cache_file
            .clone()
            .or_else(|| self.string_hash.as_deref().and_then(|hash| cache.get(hash)))
    }
    pub fn cache_file_required(&self, cache: &DataAssetCache) -> io::Result<PathBuf> {
        self.cache_file(cache).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("Cache file for asset {} not found!", self.path),
            )
        })
    }
    pub fn read_from_file(
        &mut self,
        path: &str,
        file: &Path,
        cache: &mut DataAssetCache,
    ) -> io::Result<()> {
        if self.is_always_embedded() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "Always-embedded assets need custom implementations for reading.",
            ));
        }
        self.set_path(path);
        self.update_data(&fs::read(file)?, cache)
    }
    pub fn read_override(
        &mut self,
        path: &str,
        file: PathBuf,
        cache: &mut DataAssetCache,
    ) -> io::Result<()> {
        self.set_path(path);
        self.set_hash(DataAssetCache::hash(&fs::read(&file)?));
        self.override_cache_file = Some(file.clone());
        cache.add_override(self.string_hash.clone().unwrap(), file);
        Ok(())
    }
    /// `false` is the upstream empty-asset condition; the caller can report its path.
    pub fn read(
        &mut self,
        reader: &mut Reads<impl Read>,
        cache: &mut DataAssetCache,
    ) -> io::Result<bool> {
        let length = reader.read_i32()?;
        if length == 0 {
            return Ok(false);
        }
        self.update_data(&Self::read_bytes(reader, length)?, cache)?;
        Ok(true)
    }
    /// Grow the buffer as chunks arrive rather than allocating the declared size up front.
    pub fn read_bytes(reader: &mut Reads<impl Read>, length: i32) -> io::Result<Vec<u8>> {
        const CHUNK: usize = 1 << 20;
        let length = usize::try_from(length).map_err(|_| {
            io::Error::new(io::ErrorKind::InvalidData, format!("Invalid data length: {length}"))
        })?;
        let mut data = Vec::new();
        while data.len() < length {
            let start = data.len();
            data.resize((start + CHUNK).min(length), 0);
            reader.read_exact(&mut data[start..])?;
        }
        Ok(data)
    }
    /// Missing files are encoded as a zero-sized asset, matching the save format.
    pub fn write(
        &self,
        writer: &mut Writes<impl Write>,
        cache: &DataAssetCache,
    ) -> io::Result<bool> {
        let bytes = match self.cache_file(cache).map(fs::read) {
            Some(Ok(bytes)) => bytes,
            None | Some(Err(_)) => {
                writer.write_i32(0)?;
                return Ok(false);
            }
        };
        writer.write_i32(bytes.len() as i32)?;
        writer.write_all(&bytes)?;
        Ok(true)
    }
    pub fn valid_path(path: &str) -> bool {
        !path.contains([':', '\0'])
            && path
                .split(['/', '\\'])
                .all(|part| !matches!(part, "" | "." | ".."))
    }
    pub fn compare_to(&self, other: &Self) -> Ordering {
        self.asset_type
            .cmp(&other.asset_type)
            .then_with(|| self.path.encode_utf16().cmp(other.path.encode_utf16()))
    }
}
