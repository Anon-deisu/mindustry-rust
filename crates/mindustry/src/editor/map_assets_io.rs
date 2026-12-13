// Source: core/src/mindustry/editor/data/MapAssetsDialog.java
// Source: core/src/mindustry/editor/data/MapPatchesView.java
// Source: core/src/mindustry/editor/data/MapContentView.java
// Source: core/src/mindustry/editor/data/MapImagesView.java
// Source: core/src/mindustry/editor/data/MapBundlesView.java
// Source: core/src/mindustry/editor/data/MapAudioView.java
//! Editor asset files and archives. Installation stays with the original DataManager owner.

use crate::{
    ctype::ContentType,
    graphics::unit_icons::RgbaImage,
    io::json_reader::{ParseError, parse_hjson_document},
    modding::{
        data::{Asset, AssetRef, BundleAsset, ContentAsset, DataAssetType, ImageAsset, PatchAsset},
        data_asset_cache::DataAssetCache,
        data_manager::DataManager,
        data_patcher::MAX_IMAGE_SIZE,
    },
    ui::Bundle,
};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

/// The platform supplies its real decoder and PNG encoder. Bleed is the shared
/// Arc Pixmaps algorithm, applied here rather than a codec-specific filter.
pub trait ImageImportCodec {
    fn decode(&mut self, bytes: &[u8]) -> io::Result<RgbaImage>;
    fn encode_png(&mut self, image: &RgbaImage) -> io::Result<Vec<u8>>;
}

#[derive(Debug)]
pub struct AssetImportReport {
    pub assets: Vec<AssetRef>,
    pub errors: Vec<String>,
    /// MapAudioView returns from the entire chooser callback on name conflict.
    /// Already-added assets remain; its sort/reload/rebuild tail must not run.
    pub completed: bool,
}

impl Default for AssetImportReport {
    fn default() -> Self {
        Self {
            assets: Vec::new(),
            errors: Vec::new(),
            completed: true,
        }
    }
}

#[derive(Clone, Debug)]
pub enum FileImport {
    Images,
    Bundles,
    Sound,
    Music,
    Content {
        content_type: ContentType,
        /// The chooser's name field plus ".json", not the source file's name.
        path: String,
    },
    Patch,
}

/// Jval.read validates the text, but PatchAsset retains the exact original text.
pub fn parse_patch(text: String) -> Result<PatchAsset, ParseError> {
    parse_hjson_document(&text)?;
    Ok(PatchAsset::new(
        text,
        crate::service::random_uuid::random_uuid,
    ))
}

pub fn is_safe_content_name(name: &str) -> bool {
    let reserved = regex::Regex::new(r"(?i)^(CON|AUX|PRN|NUL|COM[0-9]|LPT[0-9])(\..*|)$").unwrap();
    name != "."
        && name != ".."
        && !reserved.is_match(name)
        && !name.chars().any(|c| {
            matches!(
                c,
                '\0' | '/'
                    | '"'
                    | '\''
                    | '<'
                    | '>'
                    | '|'
                    | ':'
                    | '*'
                    | '!'
                    | '?'
                    | '\\'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '`'
                    | '@'
                    | '#'
                    | '$'
                    | '%'
                    | '^'
                    | '&'
                    | '('
                    | ')'
                    | ';'
                    | ','
            )
        })
}

/// Reads every supported folder of a map-assets archive. Duplicate checks use
/// only the pre-import manager, just as the source accumulates a separate Seq.
/// In particular, generic ZIP images are cached raw, without the image-view
/// decoder, bleed, or maximum-size gate.
pub fn import_zip(
    path: &Path,
    manager: &DataManager,
    cache: &mut DataAssetCache,
) -> io::Result<AssetImportReport> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let entries = archive_entries(&mut archive)?;
    let mut report = AssetImportReport::default();
    for kind in DataAssetType::ALL {
        if kind == DataAssetType::Content {
            for content_type in ContentAsset::LOADABLE_CONTENT {
                let prefix = format!("{}/{}/", kind.folder(), content_type.folder_name());
                import_zip_folder(
                    &mut archive,
                    &entries,
                    &prefix,
                    kind,
                    Some(content_type),
                    manager,
                    cache,
                    &mut report,
                );
            }
        } else {
            import_zip_folder(
                &mut archive,
                &entries,
                &format!("{}/", kind.folder()),
                kind,
                None,
                manager,
                cache,
                &mut report,
            );
        }
    }
    Ok(report)
}

fn import_zip_folder(
    archive: &mut ZipArchive<File>,
    entries: &[(usize, String)],
    prefix: &str,
    kind: DataAssetType,
    content_type: Option<ContentType>,
    manager: &DataManager,
    cache: &mut DataAssetCache,
    report: &mut AssetImportReport,
) {
    for (index, full_path) in entries {
        let Some(relative) = full_path.strip_prefix(prefix) else {
            continue;
        };
        if !kind
            .extensions()
            .contains(&extension(relative).to_lowercase().as_str())
        {
            continue;
        }
        if manager.has_asset_name_or_path(kind, name_without_extension(relative), relative) {
            report.errors.push(format!(
                "Asset of type '{}' with name/path '{}' already exists.",
                kind.name(),
                relative
            ));
            continue;
        }
        let result = (|| -> io::Result<Asset> {
            let bytes = read_zip_entry(archive, *index)?;
            if let Some(content_type) = content_type {
                return Ok(Asset::Content(ContentAsset::new(
                    relative,
                    content_type,
                    String::from_utf8_lossy(&bytes).into_owned(),
                )));
            }
            let mut asset = kind.create();
            asset.base_mut().set_path(relative);
            match &mut asset {
                Asset::Patch(patch) => {
                    patch.patch = String::from_utf8_lossy(&bytes).into_owned();
                }
                asset => asset.base_mut().update_data(&bytes, cache)?,
            }
            Ok(asset)
        })();
        match result {
            Ok(asset) => report.assets.push(AssetRef::new(asset)),
            Err(error) => report.errors.push(format!(
                "Error loading {} asset: {}: {}",
                if content_type.is_some() {
                    "content"
                } else {
                    "data"
                },
                full_path,
                error
            )),
        }
    }
}

/// Imports the actual FileChooser selection. The host applies report.assets to
/// the canonical manager and performs the source view's runtime reload tail.
pub fn import_files(
    request: &FileImport,
    paths: &[PathBuf],
    manager: &DataManager,
    cache: &mut DataAssetCache,
    codec: &mut dyn ImageImportCodec,
    audio_name_exists: &dyn Fn(&str) -> bool,
    bundle: &Bundle,
) -> AssetImportReport {
    let mut report = AssetImportReport::default();
    for path in paths {
        let filename = path.file_name().unwrap().to_string_lossy();
        let name = name_without_extension(&filename);
        let result = (|| -> io::Result<Option<Asset>> {
            match request {
                FileImport::Images => {
                    let bytes = fs::read(path)?;
                    let mut image = codec.decode(&bytes)?;
                    image.bleed();
                    let png = codec.encode_png(&image)?;
                    if image.width > MAX_IMAGE_SIZE as u32 || image.height > MAX_IMAGE_SIZE as u32 {
                        report
                            .errors
                            .push(image_too_large(bundle, image.width, image.height));
                        return Ok(None);
                    }
                    if let Some(other) = manager.assets.iter().chain(&report.assets).find(|asset| {
                        matches!(&*asset.borrow(), Asset::Image(image) if !image.is_generated())
                            && (eq_ignore_case(&asset.base().path, &filename)
                                || eq_ignore_case(&asset.base().name, name))
                    }) {
                        report.errors.push(bundle.format(
                            "asset.image.exists",
                            &[&format!("{} ({})", other.base().name, other.base().path)],
                        ));
                        return Ok(None);
                    }
                    Ok(Some(Asset::Image(ImageAsset::new(
                        &filename,
                        cache.add(&png)?,
                    ))))
                }
                FileImport::Bundles => {
                    let text = String::from_utf8_lossy(&fs::read(path)?).into_owned();
                    if manager.assets.iter().chain(&report.assets).any(|asset| {
                        matches!(&*asset.borrow(), Asset::Bundle(_)) && asset.base().path == filename
                    }) {
                        report
                            .errors
                            .push(bundle.format("asset.bundle.exists", &[&filename]));
                        return Ok(None);
                    }
                    Bundle::parse(&text).map_err(io::Error::other)?;
                    let mut asset = BundleAsset::default();
                    asset.base.set_path(&filename);
                    asset.update_data(text.as_bytes(), cache)?;
                    Ok(Some(Asset::Bundle(asset)))
                }
                FileImport::Sound | FileImport::Music => {
                    let kind = if matches!(request, FileImport::Sound) {
                        DataAssetType::Sound
                    } else {
                        DataAssetType::Music
                    };
                    if let Some(other) = manager.assets.iter().chain(&report.assets).find(|asset| {
                        asset.base().asset_type == kind
                            && (eq_ignore_case(&asset.base().path, &filename)
                                || eq_ignore_case(&asset.base().name, name))
                    }) {
                        report.errors.push(bundle.format(
                            "asset.exists",
                            &[&format!("{} ({})", other.base().name, other.base().path)],
                        ));
                        report.completed = false;
                        return Ok(None);
                    }
                    if audio_name_exists(&format!("dp-{name}")) {
                        report
                            .errors
                            .push(bundle.format("asset.exists.audio", &[name]));
                        report.completed = false;
                        return Ok(None);
                    }
                    let mut asset = kind.create();
                    asset.base_mut().set_path(&filename);
                    asset.base_mut().update_data(&fs::read(path)?, cache)?;
                    Ok(Some(asset))
                }
                FileImport::Content {
                    content_type,
                    path: target,
                } => Ok(Some(Asset::Content(ContentAsset::new(
                    target,
                    *content_type,
                    String::from_utf8_lossy(&fs::read(path)?).into_owned(),
                )))),
                FileImport::Patch => {
                    let text = String::from_utf8_lossy(&fs::read(path)?).into_owned();
                    Ok(Some(Asset::Patch(
                        parse_patch(text).map_err(io::Error::other)?,
                    )))
                }
            }
        })();
        match result {
            Ok(Some(asset)) => report.assets.push(AssetRef::new(asset)),
            Ok(None) => {}
            Err(error) => report.errors.push(format!("{}: {}", path.display(), error)),
        }
        if !report.completed {
            break;
        }
    }
    if report.completed
        && matches!(
            request,
            FileImport::Images | FileImport::Sound | FileImport::Music
        )
    {
        report.assets.sort_by(|left, right| left.borrow().compare_to(&right.borrow()));
    }
    report
}

/// Image-view ZIP is intentionally distinct from the all-assets archive. Its
/// original strict `< maxImageSize` hashing gate rejects an exact-size image.
pub fn import_images_zip(
    path: &Path,
    manager: &DataManager,
    cache: &mut DataAssetCache,
    codec: &mut dyn ImageImportCodec,
    bundle: &Bundle,
) -> io::Result<AssetImportReport> {
    let mut archive = ZipArchive::new(File::open(path)?)?;
    let entries = archive_entries(&mut archive)?;
    let mut report = AssetImportReport::default();
    for (index, path) in entries {
        if !extension(&path).eq_ignore_ascii_case("png") {
            continue;
        }
        let result = (|| -> io::Result<Option<Asset>> {
            let mut image = codec.decode(&read_zip_entry(&mut archive, index)?)?;
            if image.width >= MAX_IMAGE_SIZE as u32 || image.height >= MAX_IMAGE_SIZE as u32 {
                report.errors.push(format!(
                    "[accent]{path}[white]: {}",
                    image_too_large(bundle, image.width, image.height)
                ));
                return Ok(None);
            }
            image.bleed();
            let hash = cache.add(&codec.encode_png(&image)?)?;
            let target_path = path_without_extension(&path);
            let name = name_without_extension(&path);
            if let Some(other) = manager.assets.iter().chain(&report.assets).find(|asset| {
                matches!(&*asset.borrow(), Asset::Image(image) if !image.is_generated())
                    && (eq_ignore_case(&asset.base().path, target_path)
                        || eq_ignore_case(&asset.base().name, name))
            }) {
                report.errors.push(format!(
                    "[accent]{path}[white]: {}",
                    bundle
                        .format(
                            "asset.image.exists",
                            &[&format!("{} ({})", other.base().name, other.base().path)]
                        )
                        .replace('\n', " ")
                ));
                return Ok(None);
            }
            Ok(Some(Asset::Image(ImageAsset::new(target_path, hash))))
        })();
        match result {
            Ok(Some(asset)) => report.assets.push(AssetRef::new(asset)),
            Ok(None) => {}
            Err(error) => report
                .errors
                .push(format!("[accent]{path}[white]: {error}")),
        }
    }
    report.assets.sort_by(|left, right| left.borrow().compare_to(&right.borrow()));
    Ok(report)
}

pub fn export_zip(path: &Path, manager: &DataManager, cache: &DataAssetCache) -> io::Result<()> {
    let mut archive = ZipWriter::new(File::create(path)?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for reference in manager.get_all_assets() {
        let asset = reference.borrow();
        let bytes = match &*asset {
            Asset::Patch(patch) => patch.data().to_vec(),
            Asset::Content(content) => content.data().to_vec(),
            asset => {
                let Some(file) = asset.base().cache_file(cache) else {
                    continue;
                };
                fs::read(file)?
            }
        };
        archive.start_file(asset.full_path(), options)?;
        archive.write_all(&bytes)?;
    }
    archive.finish()?;
    Ok(())
}

pub fn export_images_zip(
    path: &Path,
    manager: &DataManager,
    cache: &DataAssetCache,
) -> io::Result<()> {
    let mut archive = ZipWriter::new(File::create(path)?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for reference in manager.get_assets(DataAssetType::Image) {
        let asset = reference.borrow();
        let Some(file) = asset.base().cache_file(cache) else {
            continue;
        };
        archive.start_file(format!("{}.png", asset.base().path), options)?;
        archive.write_all(&fs::read(file)?)?;
    }
    archive.finish()?;
    Ok(())
}

pub fn export_asset(path: &Path, asset: &AssetRef, cache: &DataAssetCache) -> io::Result<()> {
    match &*asset.borrow() {
        Asset::Patch(patch) => fs::write(path, patch.data()),
        Asset::Content(content) => fs::write(path, content.data()),
        asset => fs::copy(asset.base().cache_file_required(cache)?, path).map(|_| ()),
    }
}

pub fn asset_text(asset: &AssetRef, cache: &DataAssetCache) -> io::Result<String> {
    match &*asset.borrow() {
        Asset::Patch(patch) => Ok(patch.patch.clone()),
        Asset::Content(content) => Ok(content.data.clone()),
        asset => Ok(
            String::from_utf8_lossy(&fs::read(asset.base().cache_file_required(cache)?)?)
                .into_owned(),
        ),
    }
}

fn image_too_large(bundle: &Bundle, width: u32, height: u32) -> String {
    bundle.format(
        "asset.image.toolarge",
        &[
            &width.to_string(),
            &height.to_string(),
            &MAX_IMAGE_SIZE.to_string(),
            &MAX_IMAGE_SIZE.to_string(),
        ],
    )
}

fn archive_entries(archive: &mut ZipArchive<File>) -> io::Result<Vec<(usize, String)>> {
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index(index)?;
        if !entry.is_dir() {
            entries.push((index, entry.name().replace('\\', "/")));
        }
    }
    Ok(entries)
}

fn read_zip_entry(archive: &mut ZipArchive<File>, index: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    archive.by_index(index)?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn extension(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap();
    name.rsplit_once('.').map_or("", |(_, extension)| extension)
}

fn name_without_extension(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap();
    name.rsplit_once('.').map_or(name, |(name, _)| name)
}

fn path_without_extension(path: &str) -> &str {
    let filename = path.rsplit('/').next().unwrap();
    match filename.rfind('.') {
        Some(index) => &path[..path.len() - filename.len() + index],
        None => path,
    }
}

/// Java String.equalsIgnoreCase compares characters rather than whole-string
/// case-fold expansions (for example, sharp-s is not the two letters "ss").
fn eq_ignore_case(left: &str, right: &str) -> bool {
    let fold = |value: char| {
        let mut upper = value.to_uppercase();
        let first = upper.next().unwrap();
        let upper = if upper.next().is_none() { first } else { value };
        upper.to_lowercase().next().unwrap()
    };
    left.encode_utf16().count() == right.encode_utf16().count()
        && left.chars().map(fold).eq(right.chars().map(fold))
}
