// Source: core/src/mindustry/mod/DataBundleLoader.java
use super::{data::BundleAsset, data_asset_cache::DataAssetCache};
use crate::ui::Bundle;
use std::{collections::BTreeMap, fs};

#[derive(Default)]
pub struct DataBundleLoader {
    originals: BTreeMap<usize, BTreeMap<String, String>>,
}
impl DataBundleLoader {
    pub fn load(
        &mut self,
        root: &mut Bundle,
        assets: &[&BundleAsset],
        cache: &DataAssetCache,
    ) -> Result<(), String> {
        let mut depth = 0;
        let mut current = Some(root);
        while let Some(bundle) = current {
            let file_name = if bundle.locale().is_empty() {
                "bundle".to_owned()
            } else {
                format!("bundle_{}", bundle.locale())
            };
            for asset in assets
                .iter()
                .copied()
                .filter(|asset| asset.base.name == file_name)
            {
                let Some(path) = asset.base.cache_file(cache) else {
                    continue;
                };
                self.originals
                    .entry(depth)
                    .or_insert_with(|| bundle.entries().clone());
                let result = fs::read(&path)
                    .map_err(|error| error.to_string())
                    .and_then(|bytes| bundle.overlay(&String::from_utf8_lossy(&bytes)));
                if let Err(error) = result {
                    crate::arc::util::log::error!("Error loading bundles '{}': {error}", path.display());
                }
            }
            depth += 1;
            current = bundle.parent_mut();
        }
        Ok(())
    }
    pub fn unload(&mut self, root: &mut Bundle) {
        let mut depth = 0;
        let mut current = Some(root);
        while let Some(bundle) = current {
            if let Some(entries) = self.originals.remove(&depth) {
                bundle.restore_entries(entries);
            }
            depth += 1;
            current = bundle.parent_mut();
        }
        assert!(
            self.originals.is_empty(),
            "The installed bundle parent chain must remain alive until patch unload"
        );
    }
}
