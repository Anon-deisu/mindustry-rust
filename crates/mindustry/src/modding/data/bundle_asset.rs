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
    pub fn try_load_cache(&mut self, cache: &DataAssetCache) {
        if self.cached_bundle.is_some() {
            return;
        }
        let bundle = self.cached_bundle.insert(Bundle::default());
        if let Some(file) = self.base.cache_file(cache) {
            let result = fs::read(file)
                .map_err(|error| error.to_string())
                .and_then(|bytes| bundle.overlay(&String::from_utf8_lossy(&bytes)));
            if let Err(error) = result {
                crate::arc::util::log::error!("{error}");
            }
        }
    }

    pub fn update_data(&mut self, bytes: &[u8], cache: &mut DataAssetCache) -> io::Result<()> {
        self.base.update_data(bytes, cache)?;
        self.cached_bundle = None;
        Ok(())
    }
}
