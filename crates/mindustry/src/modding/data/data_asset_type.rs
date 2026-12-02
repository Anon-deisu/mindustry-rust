// Source: core/src/mindustry/mod/data/DataAssetType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum DataAssetType {
    Patch,
    Content,
    Bundle,
    Image,
    Sound,
    Music,
}

impl DataAssetType {
    pub fn create(self) -> super::Asset {
        match self {
            Self::Patch => super::Asset::Patch(super::PatchAsset::default()),
            Self::Content => super::Asset::Content(super::ContentAsset::default()),
            Self::Bundle => super::Asset::Bundle(super::BundleAsset::default()),
            Self::Image => super::Asset::Image(super::ImageAsset::default()),
            Self::Sound => super::Asset::Sound(super::SoundAsset::default()),
            Self::Music => super::Asset::Music(super::MusicAsset::default()),
        }
    }
    pub const ALL: [Self; 6] = [
        Self::Patch,
        Self::Content,
        Self::Bundle,
        Self::Image,
        Self::Sound,
        Self::Music,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Patch => "patch",
            Self::Content => "content",
            Self::Bundle => "bundle",
            Self::Image => "image",
            Self::Sound => "sound",
            Self::Music => "music",
        }
    }
    pub const fn folder(self) -> &'static str {
        match self {
            Self::Patch => "patches",
            Self::Content => "content",
            Self::Bundle => "bundles",
            Self::Image => "sprites",
            Self::Sound => "sounds",
            Self::Music => "music",
        }
    }
    pub const fn extensions(self) -> &'static [&'static str] {
        match self {
            Self::Patch | Self::Content => &["json", "hjson", "json5"],
            Self::Bundle => &["properties"],
            Self::Image => &["png"],
            Self::Sound | Self::Music => &["mp3", "ogg"],
        }
    }
    pub const fn embedded(self) -> bool {
        matches!(self, Self::Patch | Self::Content)
    }
    pub fn localized(self, bundle: impl FnOnce(&str) -> String) -> String {
        bundle(&format!("asset.{}", self.name()))
    }
}
