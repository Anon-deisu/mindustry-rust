pub mod bundle_asset;
pub mod content_asset;
pub mod data_asset;
pub mod data_asset_type;
pub mod image_asset;
pub mod music_asset;
pub mod patch_asset;
pub mod sound_asset;

pub use bundle_asset::BundleAsset;
pub use content_asset::ContentAsset;
pub use data_asset::DataAsset;
pub use data_asset_type::DataAssetType;
pub use image_asset::ImageAsset;
pub use music_asset::MusicAsset;
pub use patch_asset::PatchAsset;
pub use sound_asset::SoundAsset;

#[derive(Debug, Clone)]
pub enum Asset {
    Patch(PatchAsset),
    Content(ContentAsset),
    Bundle(BundleAsset),
    Image(ImageAsset),
    Sound(SoundAsset),
    Music(MusicAsset),
}

impl Asset {
    pub fn base(&self) -> &DataAsset {
        match self {
            Self::Patch(asset) => &asset.base,
            Self::Content(asset) => &asset.base,
            Self::Bundle(asset) => &asset.base,
            Self::Image(asset) => &asset.base,
            Self::Sound(asset) => &asset.base,
            Self::Music(asset) => &asset.base,
        }
    }
    pub fn base_mut(&mut self) -> &mut DataAsset {
        match self {
            Self::Patch(asset) => &mut asset.base,
            Self::Content(asset) => &mut asset.base,
            Self::Bundle(asset) => &mut asset.base,
            Self::Image(asset) => &mut asset.base,
            Self::Sound(asset) => &mut asset.base,
            Self::Music(asset) => &mut asset.base,
        }
    }
    pub fn read(
        &mut self,
        reader: &mut crate::io::data::Reads<impl std::io::Read>,
        cache: &mut super::data_asset_cache::DataAssetCache,
    ) -> std::io::Result<bool> {
        match self {
            Self::Patch(asset) => {
                asset.read(reader)?;
                Ok(true)
            }
            Self::Content(asset) => {
                asset.read(reader)?;
                Ok(true)
            }
            Self::Bundle(asset) => {
                let loaded = asset.base.read(reader, cache)?;
                if loaded {
                    asset.cached_bundle = None;
                }
                Ok(loaded)
            }
            asset => asset.base_mut().read(reader, cache),
        }
    }
    pub fn write(
        &self,
        writer: &mut crate::io::data::Writes<impl std::io::Write>,
        cache: &super::data_asset_cache::DataAssetCache,
    ) -> std::io::Result<bool> {
        match self {
            Self::Patch(asset) => {
                asset.write(writer)?;
                Ok(true)
            }
            Self::Content(asset) => {
                asset.write(writer)?;
                Ok(true)
            }
            asset => asset.base().write(writer, cache),
        }
    }
    pub fn full_path(&self) -> String {
        match self {
            Self::Content(asset) => asset.full_path(),
            asset => asset.base().full_path(),
        }
    }
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Self::Content(left), Self::Content(right)) => left.compare_to(right),
            _ => self.base().compare_to(other.base()),
        }
    }
}

/// One DataAsset object. Clones retain the same subtype and mutable data body.
#[derive(Clone)]
pub struct AssetRef(std::rc::Rc<std::cell::RefCell<Asset>>);

impl AssetRef {
    pub fn new(asset: Asset) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(asset)))
    }
    pub fn borrow(&self) -> std::cell::Ref<'_, Asset> { self.0.borrow() }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, Asset> { self.0.borrow_mut() }
    pub fn base(&self) -> std::cell::Ref<'_, DataAsset> {
        std::cell::Ref::map(self.borrow(), Asset::base)
    }
    pub fn base_mut(&self) -> std::cell::RefMut<'_, DataAsset> {
        std::cell::RefMut::map(self.borrow_mut(), Asset::base_mut)
    }
    pub fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.0) as usize }
    pub fn full_path(&self) -> String { self.borrow().full_path() }
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        self.borrow().compare_to(&other.borrow())
    }
    pub fn patch(&self) -> std::cell::Ref<'_, PatchAsset> {
        std::cell::Ref::map(self.borrow(), |asset| match asset { Asset::Patch(value) => value, _ => unreachable!() })
    }
    pub fn patch_mut(&self) -> std::cell::RefMut<'_, PatchAsset> {
        std::cell::RefMut::map(self.borrow_mut(), |asset| match asset { Asset::Patch(value) => value, _ => unreachable!() })
    }
    pub fn content(&self) -> std::cell::Ref<'_, ContentAsset> {
        std::cell::Ref::map(self.borrow(), |asset| match asset { Asset::Content(value) => value, _ => unreachable!() })
    }
    pub fn content_mut(&self) -> std::cell::RefMut<'_, ContentAsset> {
        std::cell::RefMut::map(self.borrow_mut(), |asset| match asset { Asset::Content(value) => value, _ => unreachable!() })
    }
}
impl std::fmt::Debug for AssetRef {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_tuple("AssetRef").field(&self.allocation_id()).finish()
    }
}
impl From<Asset> for AssetRef { fn from(asset: Asset) -> Self { Self::new(asset) } }
impl PartialEq for AssetRef {
    fn eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &other.0) }
}
impl Eq for AssetRef {}

/// A Seq<DataAsset> has its own identity independently of its element objects.
/// DataManager.load copies these handles into its collections, never the bodies.
#[derive(Clone, Debug, Default)]
pub struct AssetSeq(std::rc::Rc<std::cell::RefCell<Vec<AssetRef>>>);
impl AssetSeq {
    pub fn new(assets: Vec<AssetRef>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(assets)))
    }
    pub fn from_assets(assets: Vec<Asset>) -> Self {
        Self::new(assets.into_iter().map(AssetRef::new).collect())
    }
    pub fn borrow(&self) -> std::cell::Ref<'_, Vec<AssetRef>> { self.0.borrow() }
    pub fn borrow_mut(&self) -> std::cell::RefMut<'_, Vec<AssetRef>> { self.0.borrow_mut() }
    pub fn allocation_id(&self) -> usize { std::rc::Rc::as_ptr(&self.0) as usize }
    pub fn is_empty(&self) -> bool { self.borrow().is_empty() }
    pub fn len(&self) -> usize { self.borrow().len() }
}
impl PartialEq for AssetSeq {
    fn eq(&self, other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &other.0) }
}
impl Eq for AssetSeq {}
