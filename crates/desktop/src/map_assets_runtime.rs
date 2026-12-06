// Source: core/src/mindustry/mod/DataManager.java
// Source: core/src/mindustry/editor/data/MapAssetsDialog.java
//! Resource publication and patch lifecycle run against the application's owners.
use crate::asset_runtime::NativeAssetRuntime;
use mindustry::{
    core::World,
    modding::{
        data::AssetSeq, data_asset_cache::DataAssetCache, data_manager::DataManager,
        data_patcher::PatchReport,
    },
};
use std::io;

impl super::Application {
    fn with_editor_asset_runtime<T>(
        &mut self,
        action: impl FnOnce(
            &mut DataManager,
            &mut World,
            &DataAssetCache,
            &mut NativeAssetRuntime<'_, '_>,
        ) -> Result<T, String>,
    ) -> io::Result<T> {
        let owner = self.logic.state.data.clone();
        let linear = self.ui.settings.settings.get_bool("linear");
        let mut runtime = NativeAssetRuntime {
            system_language: self.ui.system_locale.split('_').next().unwrap(),
            mobile: self.ui.menu.platform.mobile,
            owner: owner.clone(),
            renderer: &mut self.native.as_mut().unwrap().renderer,
            audio: crate::native_audio_host::NativeAudioAccess::new(&mut self.audio, &self.disabled_music),
            bundle: &mut self.ui.bundle,
            state: &mut self.native_assets,
            linear,
        };
        let result = action(
            &mut owner.borrow_mut(),
            &mut self.logic.world,
            &self.asset_cache,
            &mut runtime,
        );
        result.map_err(io::Error::other)
    }

    pub(super) fn reload_editor_content(&mut self) -> io::Result<PatchReport> {
        // MapAssetsDialog content edits defer array repair until its hidden callback.
        self.reload_editor_content_arrays(false)
    }

    fn reload_editor_content_arrays(&mut self, reload_arrays: bool) -> io::Result<PatchReport> {
        let report = self.with_editor_patch_context(|data, context| {
            data.reload_content_with_arrays(context, reload_arrays)
        })?;
        let added = self
            .logic
            .state
            .data
            .borrow()
            .patcher
            .added_content()
            .to_vec();
        self.load_editor_content_regions(&added)?;
        Ok(report)
    }

    pub(super) fn load_editor_assets(&mut self, assets: AssetSeq) -> io::Result<PatchReport> {
        // Java DataManager.load: unapply, unload bundles/images/audio, install
        // audio/bundles/images, then apply content. The renderer borrow ends
        // between phases so real Tile.remove callbacks and atlas operations
        // use the same owner without a duplicate world or renderer.
        self.unload_editor_assets()?;
        if assets.is_empty() {
            return Ok(PatchReport::default());
        }
        self.with_editor_asset_runtime(|data, world, cache, runtime| {
            data.load_resources(assets, world, false, cache, Some(runtime))
        })?;
        // DataManager.load applies arrays immediately, unlike the content-edit path.
        self.reload_editor_content_arrays(true)
    }

    pub(super) fn unload_editor_assets(&mut self) -> io::Result<()> {
        self.with_editor_patch_context(|data, context| data.patcher.unapply(context))?;
        self.with_editor_asset_runtime(|data, world, _cache, runtime| {
            data.unload_resources(world, false, Some(runtime))
        })
    }

    pub(super) fn reload_editor_images(&mut self) -> io::Result<()> {
        self.with_editor_asset_runtime(|data, _world, cache, runtime| {
            data.reload_images(cache, runtime)
        })
    }

    pub(super) fn reload_editor_audio(&mut self) -> io::Result<()> {
        self.with_editor_asset_runtime(|data, world, cache, runtime| {
            data.reload_audio(world, false, cache, runtime)
        })
    }

    pub(super) fn finish_editor_asset_dialog(&mut self) -> io::Result<()> {
        self.with_editor_patch_context(|data, context| data.fix_content_arrays(context))
    }
}
