// Source: core/src/mindustry/mod/data/MusicAsset.java
use super::{DataAsset, DataAssetType};
#[derive(Debug, Clone)]
pub struct MusicAsset {
    pub base: DataAsset,
}
impl Default for MusicAsset {
    fn default() -> Self {
        Self {
            base: DataAsset::new(DataAssetType::Music),
        }
    }
}
