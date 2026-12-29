// Source: core/src/mindustry/mod/data/ImageAsset.java
use super::{DataAsset, DataAssetType};
use crate::modding::data_patcher::MAX_IMAGE_SIZE;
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
    /// Generated icons in a map's cache can exceed the editor's input limit.
    pub const MAX_DECODE_SIZE: u32 = (MAX_IMAGE_SIZE * 2) as u32;

    pub fn new(path: &str, hash: [u8; 32]) -> Self {
        let mut result = Self::default();
        result.base.set_path(path);
        result.base.set_hash(hash);
        result
    }
    pub fn is_generated(&self) -> bool {
        self.base.path.starts_with("generated/")
    }

    /// DataImagePacker uses the same IHDR fields when sizing its atlas.
    pub fn png_dimensions(data: &[u8]) -> Option<(i32, i32)> {
        if data.len() < 24 || data[..8] != *b"\x89PNG\r\n\x1a\n" || data[12..16] != *b"IHDR" {
            return None;
        }
        let width = i32::from_be_bytes(data[16..20].try_into().unwrap());
        let height = i32::from_be_bytes(data[20..24].try_into().unwrap());
        (width > 0 && height > 0).then_some((width, height))
    }

    pub fn is_png_within(data: &[u8], max: u32) -> bool {
        Self::png_dimensions(data)
            .is_some_and(|(width, height)| width as u32 <= max && height as u32 <= max)
    }
}
