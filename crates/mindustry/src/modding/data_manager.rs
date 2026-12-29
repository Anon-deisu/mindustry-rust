// Source: core/src/mindustry/mod/DataManager.java
use super::{
    data::{Asset, BundleAsset, DataAssetType, ImageAsset, MusicAsset, SoundAsset},
    data_asset_cache::DataAssetCache,
    data_patcher::{DataPatcher, PatchContext, PatchReport},
};
use crate::core::World;
use std::{
    cell::{Cell, RefCell},
    fmt,
    rc::Rc,
};

/// GameState clones the reference, as Java does; patch undo records stay unique.
pub type DataManagerHandle = Rc<RefCell<DataManager>>;

/// A retained getAssets(type) outlives the map: DataManager.unload drops the
/// category table, not the Seq instances that a script may still reference.
pub(crate) type AssetSession = Rc<RefCell<AssetView>>;

#[derive(Debug, Default)]
pub(crate) struct AssetView {
    pub detached: Option<Vec<Asset>>,
    pub removed: Vec<Asset>,
}

/// Native asset owners perform actual registration/unregistration. There are no
/// default implementations: a renderer/audio owner must supply each operation.
pub trait DataAssetRuntime {
    fn with_map_resources(
        &mut self,
        callback: &mut dyn FnMut(
            &dyn crate::graphics::draw::RegionSource,
            &mut crate::graphics::minimap_renderer::MinimapRenderer,
            crate::ui::announcements::AnnouncementText<'_>,
        ) -> std::io::Result<()>,
    ) -> std::io::Result<()>;
    fn bind_owner(&mut self, owner: DataManagerHandle);
    fn enqueue_texture(&mut self, name: String, png: Vec<u8>) -> Result<(), String>;
    fn enqueue_texture_removal(&mut self, name: String) -> Result<(), String>;
    fn load_audio(
        &mut self,
        sounds: &[&SoundAsset],
        music: &[&MusicAsset],
        cache: &DataAssetCache,
        world: &mut World,
        headless: bool,
    ) -> Result<(), String>;
    fn unload_audio(&mut self, world: &mut World, headless: bool) -> Result<(), String>;
    fn load_bundles(
        &mut self,
        bundles: &[&BundleAsset],
        cache: &DataAssetCache,
    ) -> Result<(), String>;
    fn unload_bundles(&mut self) -> Result<(), String>;
    fn load_images(&mut self, images: &[&ImageAsset], cache: &DataAssetCache)
    -> Result<(), String>;
    fn unload_images(&mut self) -> Result<(), String>;
}

/// This is the only owner of a map's assets and DataPatcher. The ordered view is
/// the asset Vec itself, not another copied registry with independent mutations.
#[derive(Default)]
pub struct DataManager {
    pub patcher: DataPatcher,
    /// Shared by patch contexts from this actual map-data session.
    pub content_array_fix: Rc<Cell<bool>>,
    pub assets: Vec<Asset>,
    pub(crate) asset_session: AssetSession,
    pub(crate) loading_session: AssetSession,
    pub warnings: Vec<String>,
    audio_loaded: bool,
    bundles_loaded: bool,
    images_loaded: bool,
    texture_stream_used: bool,
}

impl fmt::Debug for DataManager {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DataManager")
            .field("assets", &self.assets)
            .field("warnings", &self.warnings)
            .field("patches_applied", &self.patcher.is_applied())
            .field("added_content", &self.patcher.added_content())
            .field("audio_loaded", &self.audio_loaded)
            .field("bundles_loaded", &self.bundles_loaded)
            .field("images_loaded", &self.images_loaded)
            .field("texture_stream_used", &self.texture_stream_used)
            .finish()
    }
}

impl DataManager {
    pub fn add_texture(
        &mut self,
        name: String,
        png: Vec<u8>,
        headless: bool,
        runtime: Option<&mut dyn DataAssetRuntime>,
    ) -> Result<(), String> {
        if headless {
            return Ok(());
        }
        runtime
            .ok_or("Server texture installation requires the native DataAssetRuntime owner")?
            .enqueue_texture(name, png)?;
        self.images_loaded = true;
        self.texture_stream_used = true;
        Ok(())
    }

    pub fn remove_texture(
        &mut self,
        name: String,
        headless: bool,
        runtime: Option<&mut dyn DataAssetRuntime>,
    ) -> Result<(), String> {
        if headless {
            return Ok(());
        }
        runtime
            .ok_or("Server texture removal requires the native DataAssetRuntime owner")?
            .enqueue_texture_removal(name)?;
        self.images_loaded = true;
        self.texture_stream_used = true;
        Ok(())
    }
    /// SaveVersion fires DataPatchLoadEvent before calling this method. Audio
    /// precedes bundles/images, which precede content and patches.
    pub fn load(
        &mut self,
        new_assets: Vec<Asset>,
        context: &mut PatchContext<'_>,
        cache: &DataAssetCache,
        mut runtime: Option<&mut dyn DataAssetRuntime>,
    ) -> Result<PatchReport, String> {
        match runtime.as_mut() {
            Some(backend) => self.unload(context, Some(&mut **backend))?,
            None => self.unload(context, None)?,
        }
        if new_assets.is_empty() {
            return Ok(PatchReport::default());
        }
        self.load_resources(new_assets, context.world, context.headless, cache, runtime)?;
        self.reload_content(context)
    }

    /// The resource phase of DataManager.load. Callers first unapply content,
    /// unload resources, then run this phase before applying the new content.
    /// Keeping the phase explicit lets native editor callbacks borrow the same
    /// renderer for actual Tile.remove operations and atlas publication in order.
    pub fn load_resources(
        &mut self,
        new_assets: Vec<Asset>,
        world: &mut World,
        headless: bool,
        cache: &DataAssetCache,
        mut runtime: Option<&mut dyn DataAssetRuntime>,
    ) -> Result<(), String> {
        self.asset_session = std::mem::take(&mut self.loading_session);
        self.assets = new_assets;
        let sounds: Vec<_> = self
            .assets
            .iter()
            .filter_map(|asset| match asset {
                Asset::Sound(value) => Some(value),
                _ => None,
            })
            .collect();
        let music: Vec<_> = self
            .assets
            .iter()
            .filter_map(|asset| match asset {
                Asset::Music(value) => Some(value),
                _ => None,
            })
            .collect();
        if !sounds.is_empty() || !music.is_empty() {
            let backend = runtime
                .as_mut()
                .ok_or("Audio asset installation requires the native DataAssetRuntime provider")?;
            // The backend owns partial registrations too, so unload remains real
            // if an individual external asset fails to decode.
            self.audio_loaded = true;
            backend.load_audio(&sounds, &music, cache, world, headless)?;
        }
        if !headless {
            let bundles: Vec<_> = self
                .assets
                .iter()
                .filter_map(|asset| match asset {
                    Asset::Bundle(value) => Some(value),
                    _ => None,
                })
                .collect();
            if !bundles.is_empty() {
                let backend = runtime.as_mut().ok_or(
                    "Bundle asset installation requires the native DataAssetRuntime provider",
                )?;
                self.bundles_loaded = true;
                backend.load_bundles(&bundles, cache)?;
            }
            let images: Vec<_> = self
                .assets
                .iter()
                .filter_map(|asset| match asset {
                    Asset::Image(value) => Some(value),
                    _ => None,
                })
                .collect();
            if !images.is_empty() {
                let backend = runtime.as_mut().ok_or(
                    "Image asset installation requires the native DataAssetRuntime provider",
                )?;
                self.images_loaded = true;
                backend.load_images(&images, cache)?;
            }
        }
        Ok(())
    }

    /// The temporary vectors move assets out of the canonical list while the
    /// existing typed parser sorts/filter-mutates them. No asset is cloned.
    pub fn reload_content(
        &mut self,
        context: &mut PatchContext<'_>,
    ) -> Result<PatchReport, String> {
        self.reload_content_with_arrays(context, true)
    }

    pub fn reload_content_with_arrays(
        &mut self,
        context: &mut PatchContext<'_>,
        reload_arrays: bool,
    ) -> Result<PatchReport, String> {
        context.content_array_fix = self.content_array_fix.clone();
        let mut patches = Vec::new();
        let mut content = Vec::new();
        let mut external = Vec::new();
        for asset in std::mem::take(&mut self.assets) {
            match asset {
                Asset::Patch(asset) => patches.push(asset),
                Asset::Content(asset) => content.push(asset),
                asset => external.push(asset),
            }
        }
        let result =
            self.patcher
                .apply_with_reload(&mut patches, &mut content, context, reload_arrays);
        self.assets.extend(patches.into_iter().map(Asset::Patch));
        self.assets.extend(content.into_iter().map(Asset::Content));
        self.assets.extend(external);
        self.rebuild_ordered_assets();
        let report = result?;
        self.warnings = report.warnings.clone();
        Ok(report)
    }

    /// MapAssetsDialog closes by repairing the session's deferred content changes.
    pub fn fix_content_arrays(&mut self, context: &mut PatchContext<'_>) -> Result<(), String> {
        context.content_array_fix = self.content_array_fix.clone();
        super::data_patcher::fix_content_arrays(context)
    }

    pub fn unload(
        &mut self,
        context: &mut PatchContext<'_>,
        runtime: Option<&mut dyn DataAssetRuntime>,
    ) -> Result<(), String> {
        context.content_array_fix = self.content_array_fix.clone();
        self.patcher.unapply(context)?;
        self.unload_resources(context.world, context.headless, runtime)
    }

    /// Resource phase after DataPatcher.unapply has completed against the live
    /// world and current definitions. Both normal load/unload and editor routes
    /// share this same owner/flag cleanup.
    pub fn unload_resources(
        &mut self,
        world: &mut World,
        headless: bool,
        mut runtime: Option<&mut dyn DataAssetRuntime>,
    ) -> Result<(), String> {
        if self.bundles_loaded {
            runtime.as_mut().ok_or("Unloading installed bundle assets requires their native DataAssetRuntime owner")?.unload_bundles()?;
            self.bundles_loaded = false;
        }
        if self.images_loaded || self.texture_stream_used {
            runtime
                .as_mut()
                .ok_or(
                    "Unloading installed image assets requires their native DataAssetRuntime owner",
                )?
                .unload_images()?;
            self.images_loaded = false;
        }
        if self.audio_loaded {
            runtime
                .as_mut()
                .ok_or(
                    "Unloading installed audio assets requires their native DataAssetRuntime owner",
                )?
                .unload_audio(world, headless)?;
            self.audio_loaded = false;
        }
        let session = std::mem::take(&mut self.asset_session);
        if Rc::strong_count(&session) > 1 {
            session.borrow_mut().detached = Some(std::mem::take(&mut self.assets));
        } else {
            self.assets.clear();
        }
        self.warnings.clear();
        Ok(())
    }

    pub fn reload_patches(
        &mut self,
        patches: Vec<super::data::PatchAsset>,
        context: &mut PatchContext<'_>,
    ) -> Result<PatchReport, String> {
        let assets = std::mem::take(&mut self.assets);
        for asset in assets {
            match asset {
                Asset::Patch(patch) => self.retire_patch(patch),
                _ => self.assets.push(asset),
            }
        }
        self.assets.extend(patches.into_iter().map(Asset::Patch));
        self.reload_content(context)
    }

    pub fn retire_patch(&self, patch: super::data::PatchAsset) {
        if std::sync::Arc::strong_count(&patch.base.identity) > 1 {
            self.asset_session.borrow_mut().removed.push(Asset::Patch(patch));
        }
    }

    pub fn reload_images(
        &mut self,
        cache: &DataAssetCache,
        runtime: &mut dyn DataAssetRuntime,
    ) -> Result<(), String> {
        if self.images_loaded || self.texture_stream_used {
            runtime.unload_images()?;
            self.images_loaded = false;
        }
        let images: Vec<_> = self
            .assets
            .iter()
            .filter_map(|asset| match asset {
                Asset::Image(image) => Some(image),
                _ => None,
            })
            .collect();
        if !images.is_empty() {
            self.images_loaded = true;
            runtime.load_images(&images, cache)?;
        }
        self.rebuild_ordered_assets();
        Ok(())
    }

    pub fn replace_images(
        &mut self,
        images: Vec<ImageAsset>,
        cache: &DataAssetCache,
        runtime: &mut dyn DataAssetRuntime,
    ) -> Result<(), String> {
        self.assets
            .retain(|asset| !matches!(asset, Asset::Image(_)));
        self.assets.extend(images.into_iter().map(Asset::Image));
        self.reload_images(cache, runtime)
    }

    pub fn reload_audio(
        &mut self,
        world: &mut World,
        headless: bool,
        cache: &DataAssetCache,
        runtime: &mut dyn DataAssetRuntime,
    ) -> Result<(), String> {
        if self.audio_loaded {
            runtime.unload_audio(world, headless)?;
            self.audio_loaded = false;
        }
        let sounds: Vec<_> = self
            .assets
            .iter()
            .filter_map(|asset| match asset {
                Asset::Sound(sound) => Some(sound),
                _ => None,
            })
            .collect();
        let music: Vec<_> = self
            .assets
            .iter()
            .filter_map(|asset| match asset {
                Asset::Music(music) => Some(music),
                _ => None,
            })
            .collect();
        if !sounds.is_empty() || !music.is_empty() {
            self.audio_loaded = true;
            runtime.load_audio(&sounds, &music, cache, world, headless)?;
        }
        self.rebuild_ordered_assets();
        Ok(())
    }

    pub fn rebuild_ordered_assets(&mut self) {
        // Stable sort preserves source order within each asset type.
        self.assets.sort_by_key(|asset| asset.base().asset_type);
    }
    pub fn get_all_assets(&self) -> &[Asset] {
        &self.assets
    }
    pub fn get_all_external_assets(&self) -> impl Iterator<Item = &Asset> {
        self.assets
            .iter()
            .filter(|asset| !asset.base().is_always_embedded())
    }
    pub fn get_missing_assets<'a>(&'a self, cache: &DataAssetCache) -> Vec<&'a Asset> {
        self.get_all_external_assets()
            .filter(|asset| !asset.base().is_cached(cache))
            .collect()
    }
    pub fn has_external_assets(&self) -> bool {
        self.get_all_external_assets().next().is_some()
    }
    pub fn get_assets(&self, kind: DataAssetType) -> impl Iterator<Item = &Asset> {
        self.assets
            .iter()
            .filter(move |asset| asset.base().asset_type == kind)
    }
    pub fn has_asset_path(&self, kind: DataAssetType, path: &str) -> bool {
        self.get_assets(kind).any(|asset| asset.base().path == path)
    }
    pub fn has_asset_name(&self, kind: DataAssetType, name: &str) -> bool {
        self.get_assets(kind).any(|asset| asset.base().name == name)
    }
    pub fn has_asset_name_or_path(&self, kind: DataAssetType, name: &str, path: &str) -> bool {
        self.get_assets(kind)
            .any(|asset| asset.base().name == name || asset.base().path == path)
    }
    pub fn is_patched(&self, content: &super::data_patcher::PatchTarget) -> bool {
        self.patcher.is_patched(content)
    }
    pub fn clear_generated_images(&mut self) {
        self.assets
            .retain(|asset| !matches!(asset, Asset::Image(image) if image.is_generated()));
    }
}
