// Source: core/src/mindustry/mod/data/SoundAsset.java
use super::{DataAsset, DataAssetType};
#[derive(Debug, Clone)]
pub struct SoundAsset {
    pub base: DataAsset,
}
impl Default for SoundAsset {
    fn default() -> Self {
        Self {
            base: DataAsset::new(DataAssetType::Sound),
        }
    }
}
