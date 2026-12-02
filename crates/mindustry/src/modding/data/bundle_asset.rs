// Source: core/src/mindustry/mod/data/BundleAsset.java
use super::{DataAsset, DataAssetType};
use crate::{modding::data_asset_cache::DataAssetCache, ui::Bundle};
use std::{fs, io};

#[derive(Debug, Clone)]
pub struct BundleAsset {
    pub base: DataAsset,
    pub cached_bundle: Option<Bundle>,
}

impl Default for BundleAsset {
    fn default() -> Self {
        Self {
            base: DataAsset::new(DataAssetType::Bundle),
            cached_bundle: None,
        }
    }
}

impl BundleAsset {
    pub fn try_load_cache(&mut self, cache: &DataAssetCache) -> io::Result<()> {
        if self.cached_bundle.is_some() {
            return Ok(());
        }
        self.cached_bundle = Some(Bundle::default());
        if let Some(file) = self.base.cache_file(cache) {
            let bytes = fs::read(file)?;
            self.cached_bundle
                .as_mut()
                .unwrap()
                .overlay(&String::from_utf8_lossy(&bytes))
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        }
        Ok(())
    }

    pub fn update_data(&mut self, bytes: &[u8], cache: &mut DataAssetCache) -> io::Result<()> {
        self.base.update_data(bytes, cache)?;
        self.cached_bundle = None;
        Ok(())
    }
}
