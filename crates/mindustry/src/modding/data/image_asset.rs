// Source: core/src/mindustry/mod/data/ImageAsset.java
use super::{DataAsset, DataAssetType};
#[derive(Debug, Clone)]
pub struct ImageAsset {
    pub base: DataAsset,
}
impl Default for ImageAsset {
    fn default() -> Self {
        Self {
            base: DataAsset::new(DataAssetType::Image),
        }
    }
}
impl ImageAsset {
    pub fn new(path: &str, hash: [u8; 32]) -> Self {
        let mut result = Self::default();
        result.base.set_path(path);
        result.base.set_hash(hash);
        result
    }
    pub fn is_generated(&self) -> bool {
        self.base.path.starts_with("generated/")
    }
}
