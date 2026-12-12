// Source: core/src/mindustry/editor/data/MapAssetsDialog.java
// Source: core/src/mindustry/editor/data/MapPatchesView.java
// Source: core/src/mindustry/editor/data/MapContentView.java
// Source: core/src/mindustry/editor/data/MapImagesView.java
// Source: core/src/mindustry/editor/data/MapBundlesView.java
//! Native chooser/clipboard operations over the original map DataManager.
use mindustry::{
    ctype::ContentType,
    editor::{
        map_assets_dialog::{MapAssetImport, MapAssetKey, MapAssetsCommand},
        map_assets_io::{self, AssetImportReport, FileImport, ImageImportCodec},
    },
    graphics::{draw::RegionSource, unit_icons::RgbaImage},
    modding::{
        data::{Asset, AssetRef, AssetSeq, ContentAsset, DataAsset, DataAssetType},
        data_patcher::PatchReport,
    },
    ui::file_chooser::FileChooser,
};
use std::{error::Error, fs, io, path::PathBuf};

pub enum MapAssetsFileRequest {
    Import(MapAssetImport),
    Export(MapAssetKey),
    ImportZip { images_only: bool },
    ExportZip { images_only: bool },
}
#[derive(Debug)]
struct PatchImportError {
    title: String,
    cause: Box<dyn Error>,
}
impl std::fmt::Display for PatchImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}\n[lightgray]({})", self.title, self.cause)
    }
}
impl Error for PatchImportError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.cause.as_ref())
    }
}
struct NativeImageImportCodec;
impl ImageImportCodec for NativeImageImportCodec {
    fn decode(&mut self, bytes: &[u8]) -> io::Result<RgbaImage> {
        let image = image::load_from_memory(bytes)
            .map_err(io::Error::other)?
            .into_rgba8();
        Ok(RgbaImage {
            width: image.width(),
            height: image.height(),
            pixels: image.into_raw(),
        })
    }
    fn encode_png(&mut self, image: &RgbaImage) -> io::Result<Vec<u8>> {
        use image::ImageEncoder;
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(
                &image.pixels,
                image.width,
                image.height,
                image::ExtendedColorType::Rgba8,
            )
            .map_err(io::Error::other)?;
        Ok(bytes)
    }
}
fn matches(reference: &AssetRef, key: &MapAssetKey) -> bool {
    let asset = reference.borrow();
    asset.base().asset_type == key.kind
        && asset.base().path == key.path
        && match &*asset {
            Asset::Content(content) => Some(content.content_type) == key.content_type,
            _ => key.content_type.is_none(),
        }
}
fn take_patches(data: &mut mindustry::modding::data_manager::DataManager) -> Vec<AssetRef> {
    let mut patches = Vec::new();
    for asset in std::mem::take(&mut data.assets) {
        if asset.base().asset_type == DataAssetType::Patch {
            patches.push(asset);
        } else {
            data.assets.push(asset);
        }
    }
    patches
}
impl super::Application {
    pub(super) fn show_editor_assets(&mut self) -> Result<(), Box<dyn Error>> {
        self.ui.editor.assets.show(self.logic.state.data.clone());
        self.ui.editor.menu_shown = false;
        self.refresh_editor_assets()?;
        Ok(())
    }
    pub(super) fn refresh_editor_assets(&mut self) -> io::Result<()> {
        self.ui
            .editor
            .assets
            .refresh_cache_views(&self.asset_cache)?;
        self.ui.editor.assets.set_content_names(
            ContentType::ALL
                .into_iter()
                .flat_map(|kind| self.content.names(kind).iter().cloned())
                .collect(),
        );
        let mut icons = Vec::new();
        let data = self.logic.state.data.borrow();
        for asset in &data.assets {
            if let Asset::Content(asset) = &*asset.borrow() {
                if let Some(target) = &asset.content {
                    let key = target.key();
                    let content = self.editor_asset_content(target);
                    let renderer = &self.native.as_ref().unwrap().renderer;
                    if let Some(region) = content
                        .ui_icon
                        .as_ref()
                        .filter(|region| renderer.is_found(region))
                        .or_else(|| {
                            content
                                .full_icon
                                .as_ref()
                                .filter(|region| renderer.is_found(region))
                        })
                    {
                        icons.push((key, region.clone()));
                    }
                }
            }
        }
        drop(data);
        self.ui.editor.assets.set_content_icons(icons);
        self.map_render_dirty = true;
        Ok(())
    }
    fn report_editor_patch(&mut self, report: PatchReport) {
        for warning in &report.warnings {
            eprintln!("[MapAssets] {warning}");
        }
        if !report.unimplemented.is_empty() {
            self.ui.show_error_message(report.unimplemented.join("\n"));
        }
    }
    fn editor_assets_changed(&mut self) -> io::Result<()> {
        self.ui.editor.saved = false;
        self.refresh_editor_assets()
    }
    pub(super) fn map_assets_command(
        &mut self,
        command: MapAssetsCommand,
    ) -> Result<(), Box<dyn Error>> {
        match command {
            MapAssetsCommand::Closed => {
                self.stop_editor_audio();
                self.finish_editor_asset_dialog()?;
                // The editor palette reads canonical World.blocks each layout.
                self.map_render_dirty = true;
            }
            MapAssetsCommand::Rebuild => self.refresh_editor_assets()?,
            MapAssetsCommand::BrokenBundle => self.ui.show_info("@asset.broken"),
            MapAssetsCommand::SelectType(kind) => {
                self.stop_editor_audio();
                if kind == DataAssetType::Content {
                    let report = self.reload_editor_content()?;
                    self.report_editor_patch(report);
                    self.regenerate_editor_content_sprites(false)?;
                }
                self.refresh_editor_assets()?;
            }
            MapAssetsCommand::ImportFiles(request) => {
                let extensions: &[&str] = match request.kind {
                    DataAssetType::Patch | DataAssetType::Content => &["json", "hjson", "json5"],
                    DataAssetType::Bundle => &["properties", "txt"],
                    DataAssetType::Image => &["png", "jpeg", "jpg"],
                    DataAssetType::Sound | DataAssetType::Music => &["ogg", "mp3"],
                };
                let chooser = FileChooser::open(extensions.iter().copied());
                let chooser = if request.replace.is_some()
                    || matches!(request.kind, DataAssetType::Patch | DataAssetType::Content)
                {
                    chooser.submit(&self.ui.bundle)?
                } else {
                    chooser.submit_multi(&self.ui.bundle)?
                };
                self.queue_native_ui_file(
                    chooser,
                    crate::ui_actions::NativeUiFileRequest::MapAssets(
                        MapAssetsFileRequest::Import(request),
                    ),
                )?;
            }
            MapAssetsCommand::ImportClipboard(request) => {
                let text = self.clipboard_text()?;
                // Only Add Content keeps its form open when clipboard text disappears.
                if text.is_some() || request.content_name.is_none() {
                    self.ui.editor.assets.hide_text_import(&request);
                }
                if let Some(text) = text {
                    self.import_editor_asset_text(request, text)?;
                }
            }
            MapAssetsCommand::Copy(key) => {
                let text = {
                    let data = self.logic.state.data.borrow();
                    map_assets_io::asset_text(
                        data.assets
                            .iter()
                            .find(|asset| matches(asset, &key))
                            .unwrap(),
                        &self.asset_cache,
                    )?
                };
                self.copy_text(&text)?;
                self.ui.show_info_fade("@copied");
            }
            MapAssetsCommand::Export(key) => {
                let (name, extension) = {
                    let data = self.logic.state.data.borrow();
                    let asset = data
                        .assets
                        .iter()
                        .find(|asset| matches(asset, &key))
                        .unwrap();
                    let extension = match key.kind {
                        DataAssetType::Patch | DataAssetType::Content => "json".to_owned(),
                        DataAssetType::Bundle => "properties".to_owned(),
                        DataAssetType::Image => "png".to_owned(),
                        DataAssetType::Sound | DataAssetType::Music => {
                            asset.base().path.rsplit('.').next().unwrap().to_owned()
                        }
                    };
                    (asset.base().name.clone(), extension)
                };
                let request = FileChooser::export_request(&name, &extension, &self.ui.bundle)?;
                self.queue_native_ui_file(
                    request,
                    crate::ui_actions::NativeUiFileRequest::MapAssets(
                        MapAssetsFileRequest::Export(key),
                    ),
                )?;
            }
            MapAssetsCommand::Remove(key) => self.remove_editor_asset(key)?,
            MapAssetsCommand::RenameImage { asset, path } => {
                self.rename_editor_image(asset, path)?
            }
            MapAssetsCommand::ImportZip { images_only } => {
                let request = FileChooser::open(["zip"]).submit(&self.ui.bundle)?;
                self.queue_native_ui_file(
                    request,
                    crate::ui_actions::NativeUiFileRequest::MapAssets(
                        MapAssetsFileRequest::ImportZip { images_only },
                    ),
                )?;
            }
            MapAssetsCommand::ExportZip { images_only } => {
                let request = FileChooser::export_request(
                    if images_only { "images" } else { "assets" },
                    "zip",
                    &self.ui.bundle,
                )?;
                self.queue_native_ui_file(
                    request,
                    crate::ui_actions::NativeUiFileRequest::MapAssets(
                        MapAssetsFileRequest::ExportZip { images_only },
                    ),
                )?;
            }
            MapAssetsCommand::Clear { images_only } => {
                self.stop_editor_audio();
                if images_only {
                    self.logic
                        .state
                        .data
                        .borrow_mut()
                        .assets
                        .retain(|asset| !matches!(&*asset.borrow(), Asset::Image(_)));
                    self.reload_editor_images()?;
                } else {
                    self.unload_editor_assets()?;
                }
                self.editor_assets_changed()?;
            }
            MapAssetsCommand::PlayAudio(key) => self.editor_audio_play(&key)?,
            MapAssetsCommand::SeekAudio { asset, seconds } => {
                self.seek_editor_audio(&asset, seconds)?
            }
            MapAssetsCommand::StopAudio => self.stop_editor_audio(),
            MapAssetsCommand::Inspect(key) => self.inspect_editor_asset(key)?,
            MapAssetsCommand::Guide | MapAssetsCommand::Text(_) => {
                unreachable!("native UI dispatcher handles platform/text commands")
            }
        }
        Ok(())
    }
    fn patch_import_error(&self, error: impl Error + 'static) -> PatchImportError {
        PatchImportError {
            title: self.ui.bundle.resolve("@patch.importerror").to_owned(),
            cause: Box::new(error),
        }
    }
    pub(super) fn show_native_ui_error(&mut self, error: &(dyn Error + 'static)) {
        if let Some(patch) = error.downcast_ref::<PatchImportError>() {
            self.ui.show_exception(&patch.title, patch.cause.as_ref());
        } else {
            self.ui.show_error_message(error.to_string());
        }
    }
    fn import_editor_asset_text(
        &mut self,
        request: MapAssetImport,
        text: String,
    ) -> Result<(), Box<dyn Error>> {
        match request.kind {
            DataAssetType::Patch => {
                let patch = AssetRef::new(Asset::Patch(
                    map_assets_io::parse_patch(text)
                        .map_err(|error| self.patch_import_error(error))?,
                ));
                let mut patches = take_patches(&mut self.logic.state.data.borrow_mut());
                let new_path = patch.base().path.clone();
                let previous = if let Some(key) = &request.replace {
                    let index = patches
                        .iter()
                        .position(|patch| patch.base().path == key.path)
                        .unwrap();
                    Some(std::mem::replace(&mut patches[index], patch))
                } else {
                    patches.push(patch);
                    None
                };
                match self.reload_editor_data_patches(patches) {
                    Ok(report) => self.report_editor_patch(report),
                    Err(error) => {
                        // MapPatchesView restores its previous patch list if an
                        // import throws; keep the actual previous asset body.
                        let mut data = self.logic.state.data.borrow_mut();
                        let mut patches = take_patches(&mut data);
                        let index = patches
                            .iter()
                            .position(|patch| patch.base().path == new_path)
                            .unwrap();
                        if let Some(previous) = previous {
                            patches[index] = previous;
                        } else {
                            patches.remove(index);
                        }
                        data.assets.extend(patches);
                        data.rebuild_ordered_assets();
                        return Err(self.patch_import_error(error).into());
                    }
                }
            }
            DataAssetType::Content => {
                {
                    let mut data = self.logic.state.data.borrow_mut();
                    if let Some(key) = &request.replace {
                        data.assets.iter().find(|asset| matches(asset, key))
                            .unwrap().content_mut().data = text;
                    } else {
                        data.assets.push(AssetRef::new(Asset::Content(ContentAsset::new(
                            &format!("{}.json", request.content_name.as_ref().unwrap()),
                            request.content_type.unwrap(),
                            text,
                        ))));
                    }
                }
                let report = self.reload_editor_content()?;
                self.report_editor_patch(report);
                self.regenerate_editor_content_sprites(false)?;
            }
            DataAssetType::Bundle => {
                let key = request.replace.as_ref().unwrap();
                let mut data = self.logic.state.data.borrow_mut();
                let mut body = data.assets.iter().find(|asset| matches(asset, key))
                    .unwrap().borrow_mut();
                let Asset::Bundle(asset) = &mut *body else {
                    unreachable!()
                };
                asset.update_data(text.as_bytes(), &mut self.asset_cache)?;
            }
            _ => unreachable!("only text assets expose clipboard replacement"),
        }
        self.editor_assets_changed()?;
        Ok(())
    }
    fn remove_editor_asset(&mut self, key: MapAssetKey) -> io::Result<()> {
        if key.kind == DataAssetType::Patch {
            let mut patches = take_patches(&mut self.logic.state.data.borrow_mut());
            patches.remove(
                patches
                    .iter()
                    .position(|patch| patch.base().path == key.path)
                    .unwrap(),
            );
            let report = self.reload_editor_data_patches(patches)?;
            self.report_editor_patch(report);
        } else {
            let asset = {
                let mut data = self.logic.state.data.borrow_mut();
                let index = data
                    .assets
                    .iter()
                    .position(|asset| matches(asset, &key))
                    .unwrap();
                data.assets.remove(index)
            };
            match key.kind {
                DataAssetType::Content => {
                    let report = self.reload_editor_content()?;
                    self.report_editor_patch(report);
                }
                DataAssetType::Image => self
                    .native
                    .as_mut()
                    .unwrap()
                    .renderer
                    .map_asset_remove_region(&format!("dp-{}", asset.base().name)),
                DataAssetType::Sound | DataAssetType::Music => {
                    self.stop_editor_audio();
                    self.reload_editor_audio()?;
                }
                DataAssetType::Bundle => (),
                DataAssetType::Patch => unreachable!(),
            }
        }
        self.editor_assets_changed()
    }
    fn rename_editor_image(&mut self, key: MapAssetKey, mut path: String) -> io::Result<()> {
        if !path.ends_with(".png") {
            path.push_str(".png");
        }
        if !DataAsset::valid_path(&path) {
            self.ui.show_error_message("@asset.path.invalid");
            return Ok(());
        }
        let mut renamed = DataAsset::new(DataAssetType::Image);
        renamed.set_path(&path);
        let no_extension = renamed.path.rsplit_once('.').unwrap().0;
        let mut data = self.logic.state.data.borrow_mut();
        let index = data
            .assets
            .iter()
            .position(|asset| matches(asset, &key))
            .unwrap();
        if let Some(other) = data
            .assets
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .map(|(_, a)| a)
            .find(|asset| {
                matches!(&*asset.borrow(), Asset::Image(image) if !image.is_generated())
                    && (asset.base().path.eq_ignore_ascii_case(no_extension)
                        || asset.base().name.eq_ignore_ascii_case(&renamed.name))
            })
        {
            let text = self.ui.bundle.format(
                "asset.image.exists",
                &[&format!("{} ({})", other.base().name, other.base().path)],
            );
            drop(data);
            self.ui.show_error_message(text);
            return Ok(());
        }
        let mut image = data.assets[index].base_mut();
        self.native
            .as_mut()
            .unwrap()
            .renderer
            .map_asset_rename_region(
                &format!("dp-{}", image.name),
                &format!("dp-{}", renamed.name),
            );
        image.set_path(&renamed.path);
        drop(image);
        drop(data);
        self.editor_assets_changed()
    }
    pub(super) fn complete_map_assets_file(
        &mut self,
        request: MapAssetsFileRequest,
        files: Vec<PathBuf>,
    ) -> Result<(), Box<dyn Error>> {
        match request {
            MapAssetsFileRequest::Import(request) => {
                if request.replace.is_some()
                    || matches!(request.kind, DataAssetType::Patch | DataAssetType::Content)
                {
                    self.ui.editor.assets.hide_text_import(&request);
                    self.import_editor_asset_text(
                        request,
                        String::from_utf8_lossy(&fs::read(&files[0])?).into_owned(),
                    )?;
                } else {
                    if request.kind == DataAssetType::Image {
                        self.logic.state.data.borrow_mut().clear_generated_images();
                    }
                    let kind = match request.kind {
                        DataAssetType::Image => FileImport::Images,
                        DataAssetType::Bundle => FileImport::Bundles,
                        DataAssetType::Sound => FileImport::Sound,
                        DataAssetType::Music => FileImport::Music,
                        _ => unreachable!(),
                    };
                    // Query the native name registry before mutably borrowing the asset cache.
                    let names: std::collections::HashSet<_> = files
                        .iter()
                        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
                        .filter(|name| self.editor_audio_name_exists(name))
                        .map(|name| format!("dp-{name}"))
                        .collect();
                    let report = map_assets_io::import_files(
                        &kind,
                        &files,
                        &self.logic.state.data.borrow(),
                        &mut self.asset_cache,
                        &mut NativeImageImportCodec,
                        &|name| names.contains(name),
                        &self.ui.bundle,
                    );
                    let completed = report.completed;
                    self.install_editor_asset_report(report, Some(request.kind), false)?;
                    if completed {
                        self.editor_assets_changed()?;
                    } else {
                        // Original audio import can return after earlier additions;
                        // retain those actual assets and refresh cache presentation.
                        self.ui.editor.saved = false;
                        self.ui
                            .editor
                            .assets
                            .refresh_cache_views(&self.asset_cache)?;
                    }
                }
            }
            MapAssetsFileRequest::Export(key) => {
                let data = self.logic.state.data.borrow();
                map_assets_io::export_asset(
                    &files[0],
                    data.assets
                        .iter()
                        .find(|asset| matches(asset, &key))
                        .unwrap(),
                    &self.asset_cache,
                )?;
            }
            MapAssetsFileRequest::ImportZip { images_only } => {
                self.logic.state.data.borrow_mut().clear_generated_images();
                let report = if images_only {
                    map_assets_io::import_images_zip(
                        &files[0],
                        &self.logic.state.data.borrow(),
                        &mut self.asset_cache,
                        &mut NativeImageImportCodec,
                        &self.ui.bundle,
                    )?
                } else {
                    map_assets_io::import_zip(
                        &files[0],
                        &self.logic.state.data.borrow(),
                        &mut self.asset_cache,
                    )?
                };
                self.install_editor_asset_report(
                    report,
                    if images_only {
                        Some(DataAssetType::Image)
                    } else {
                        None
                    },
                    true,
                )?;
                self.editor_assets_changed()?;
            }
            MapAssetsFileRequest::ExportZip { images_only } => {
                let data = self.logic.state.data.borrow();
                if images_only {
                    map_assets_io::export_images_zip(&files[0], &data, &self.asset_cache)?;
                } else {
                    map_assets_io::export_zip(&files[0], &data, &self.asset_cache)?;
                }
            }
        }
        Ok(())
    }
    fn install_editor_asset_report(
        &mut self,
        report: AssetImportReport,
        kind: Option<DataAssetType>,
        zip: bool,
    ) -> io::Result<()> {
        let imported = report.assets.len();
        let completed = report.completed;
        {
            let mut data = self.logic.state.data.borrow_mut();
            data.assets.extend(report.assets);
            if completed {
                match kind {
                    None => data.assets.sort_by(AssetRef::compare_to),
                    Some(DataAssetType::Image | DataAssetType::Sound | DataAssetType::Music) => {
                        let kind = kind.unwrap();
                        let mut selected = Vec::new();
                        let slots: Vec<_> = std::mem::take(&mut data.assets)
                            .into_iter()
                            .map(|asset| {
                                if asset.base().asset_type == kind {
                                    selected.push(asset);
                                    None
                                } else {
                                    Some(asset)
                                }
                            })
                            .collect();
                        selected.sort_by(AssetRef::compare_to);
                        let mut selected = selected.into_iter();
                        data.assets = slots
                            .into_iter()
                            .map(|slot| match slot {
                                Some(asset) => asset,
                                None => selected.next().unwrap(),
                            })
                            .collect();
                    }
                    Some(DataAssetType::Bundle) => (),
                    _ => unreachable!(),
                }
            }
        }
        if completed {
            match kind {
                Some(DataAssetType::Image) => {
                    if zip {
                        self.reload_editor_images()?;
                    }
                    self.regenerate_editor_content_sprites(true)?;
                }
                Some(DataAssetType::Sound | DataAssetType::Music) => {
                    self.stop_editor_audio();
                    self.reload_editor_audio()?;
                }
                Some(DataAssetType::Bundle) => (),
                None if imported > 0 => {
                    self.stop_editor_audio();
                    let assets = std::mem::take(&mut self.logic.state.data.borrow_mut().assets);
                    let report = self.load_editor_assets(AssetSeq::new(assets))?;
                    self.report_editor_patch(report);
                    if self
                        .logic
                        .state
                        .data
                        .borrow()
                        .assets
                        .iter()
                        .any(|a| matches!(&*a.borrow(), Asset::Content(_)))
                    {
                        self.regenerate_editor_content_sprites(false)?;
                    }
                }
                None => (),
                _ => unreachable!(),
            }
        }
        if zip {
            let mut text = String::new();
            if imported > 0 {
                text.push_str(&self.ui.bundle.format(
                    if kind.is_some() {
                        "asset.image.imported"
                    } else {
                        "asset.imported"
                    },
                    &[&imported.to_string()],
                ));
            }
            if !report.errors.is_empty() {
                text.push('\n');
                text.push_str(self.ui.bundle.get("asset.image.error").unwrap());
                text.push('\n');
                text.push_str(
                    &report
                        .errors
                        .iter()
                        .map(|error| format!("[gray]- []{error}"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            } else if imported == 0 {
                text.push_str(
                    self.ui
                        .bundle
                        .get(if kind.is_some() {
                            "asset.image.none"
                        } else {
                            "asset.import.none"
                        })
                        .unwrap(),
                );
            }
            self.ui
                .editor
                .assets
                .show_text("@asset.image.imports", text);
        } else if !report.errors.is_empty() {
            self.ui.show_error_message(report.errors.join("\n"));
        }
        Ok(())
    }
    fn inspect_editor_asset(&mut self, key: MapAssetKey) -> io::Result<()> {
        let data = self.logic.state.data.borrow();
        let asset = data
            .assets
            .iter()
            .find(|asset| matches(asset, &key))
            .unwrap();
        if let Asset::Image(image) = &*asset.borrow() {
            let renderer = &self.native.as_ref().unwrap().renderer;
            let name = format!("dp-{}", image.base.name);
            let found = renderer.has_region(&name);
            let region = renderer.region(if found { &name } else { "nomap" });
            let (width, height) = if found {
                (region.width as i32, region.height as i32)
            } else {
                (1, 1)
            };
            let bytes = match image.base.cache_file(&self.asset_cache) {
                Some(file) => match fs::metadata(file) {
                    Ok(metadata) => metadata.len(),
                    Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
                    Err(error) => return Err(error),
                },
                None => 0,
            };
            let env = image.base.path.contains("blocks/environment/");
            let bundle = &self.ui.bundle;
            let mut lines = Vec::new();
            if !found {
                lines.push(bundle.get("asset.image.packfailed").unwrap().to_owned());
                if env {
                    lines.push(bundle.get("asset.image.packfailed.env").unwrap().to_owned());
                }
            }
            lines.push(bundle.format("asset.image.name", &[&image.base.name]));
            lines.push(bundle.format("asset.image.region.name", &[&name]));
            // The pinned source displays image.name, despite this label's 'path' key.
            lines.push(bundle.format("asset.image.path", &[&image.base.name]));
            lines.push(bundle.format("asset.image.env", &[&env.to_string()]));
            lines.push(bundle.format(
                "asset.image.size",
                &[&width.to_string(), &height.to_string()],
            ));
            lines.push(bundle.format("asset.image.filesize", &[&format_byte_count(bytes)]));
            self.ui.editor.assets.show_image_info(key, lines.join("\n"));
        } else {
            let text = map_assets_io::asset_text(asset, &self.asset_cache)?;
            let base = asset.base();
            let title = if key.kind == DataAssetType::Patch {
                self.ui.bundle.format(
                    "patch.set",
                    &[if base.name.is_empty() { "<unnamed>" } else { &base.name }],
                )
            } else {
                base.name.clone()
            };
            self.ui.editor.assets.show_text(title, text);
        }
        Ok(())
    }
}
// Source: Arc/arc-core/src/arc/util/Strings.java (formatByteCount)
fn format_byte_count(mut bytes: u64) -> String {
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut index = 0;
    while bytes >= 999_950 {
        bytes /= 1000;
        index += 1;
    }
    format!(
        "{:.1} {}B",
        bytes as f64 / 1000.0,
        ["k", "M", "G", "T", "P", "E"][index]
    )
}
