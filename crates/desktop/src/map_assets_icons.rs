// Source: core/src/mindustry/mod/DataManager.java (regenerateContentSprites)
// Source: core/src/mindustry/mod/DataPatcher.java (new-content loadIcon/load)
use crate::{
    Application,
    renderer::{
        Renderer,
        mod_atlas::{
            ContentIconPacker, IconPage, create_block_icons, create_item_icons, create_status_icons,
        },
    },
};
use image::ImageEncoder;
use mindustry::{
    ctype::ContentType,
    graphics::{
        draw::{RegionSource, TextureRegion},
        unit_icons::RgbaImage,
    },
    modding::{
        data::{Asset, ImageAsset},
        data_asset_cache::DataAssetCache,
        data_patcher::PatchTarget,
    },
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    io,
    path::Path,
};

/// DataManager's saver reads only the image map captured before createIcons.
/// Generated outputs go to the canonical asset list, never back into that map.
struct ContentSpriteSaver<'a> {
    renderer: &'a Renderer,
    assets: &'a mut Vec<Asset>,
    cache: &'a mut DataAssetCache,
    inputs: HashMap<String, usize>,
    pixels: HashMap<String, RgbaImage>,
    current_hash: String,
    packed: usize,
}

impl RegionSource for ContentSpriteSaver<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        self.renderer.region(name)
    }
    fn has_region(&self, name: &str) -> bool {
        self.renderer.has_region(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.renderer.is_found(region)
    }
}

/// Arc Pixmaps.blankPixmap used by the original DataManager saver is white,
/// one pixel wide and high; it is not the atlas error image or a vanilla crop.
fn blank_pixmap() -> RgbaImage {
    RgbaImage {
        width: 1,
        height: 1,
        pixels: vec![255; 4],
    }
}

impl ContentIconPacker for ContentSpriteSaver<'_> {
    fn pixels(&mut self, name: &str) -> Result<RgbaImage, Box<dyn Error>> {
        if let Some(image) = self.pixels.get(name) {
            return Ok(image.clone());
        }
        let Some(&index) = self.inputs.get(name) else {
            return Ok(blank_pixmap());
        };
        let Asset::Image(asset) = &self.assets[index] else {
            unreachable!("The saver input map indexes ImageAsset entries")
        };
        let decoded = (|| -> Result<RgbaImage, Box<dyn Error>> {
            let rgba = image::open(asset.base.cache_file_required(self.cache)?)?.into_rgba8();
            Ok(RgbaImage {
                width: rgba.width(),
                height: rgba.height(),
                pixels: rgba.into_raw(),
            })
        })();
        let image = match decoded {
            Ok(image) => image,
            Err(error) => {
                // Original saver logs a failed input and caches its blankPixmap
                // object, so later requests do not retry that invalid source.
                eprintln!("Failed loading image: {}: {error}", asset.base.path);
                blank_pixmap()
            }
        };
        self.pixels.insert(name.to_owned(), image.clone());
        Ok(image)
    }

    fn add(
        &mut self,
        _page: IconPage,
        name: String,
        image: RgbaImage,
    ) -> Result<(), Box<dyn Error>> {
        let saved = (|| -> io::Result<()> {
            if image.width > 2000 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "Max image size exceeded",
                ));
            }
            let name = name.strip_prefix("dp-").unwrap_or(&name);
            let mut asset = ImageAsset::default();
            asset
                .base
                .set_path(&format!("generated/{}/{name}.png", self.current_hash));
            let mut bytes = Vec::new();
            image::codecs::png::PngEncoder::new(&mut bytes)
                .write_image(
                    &image.pixels,
                    image.width,
                    image.height,
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(io::Error::other)?;
            asset.base.update_data(&bytes, self.cache)?;
            self.assets.push(Asset::Image(asset));
            self.packed += 1;
            Ok(())
        })();
        if let Err(error) = saved {
            // DataManager's add catches/logs each write independently. A failed
            // output is not appended and does not increase the packed counter.
            eprintln!("Failed to pack image {name}: {error}");
        }
        Ok(())
    }
}

impl Application {
    /// Resolve the content icon families accepted by the Java map DataPatcher.
    /// Other content types are not map content assets and retain the unsupported path.
    pub(super) fn load_editor_content_regions(&mut self, keys: &[PatchTarget]) -> io::Result<()> {
        let renderer = &self.native.as_ref().unwrap().renderer;
        for target in keys {
            if let PatchTarget::Block(reference) = target {
                self.logic
                    .world
                    .resolve_block_mut(reference)
                    .load_icon(renderer);
                continue;
            }
            let key = target.key();
            match key.content_type {
                ContentType::Item => self.logic.world.items[key.id as usize].load_icon(renderer),
                ContentType::Liquid => {
                    self.logic.world.liquids[key.id as usize].load_icon(renderer)
                }
                ContentType::Status => {
                    self.logic.units.status_effects[key.id as usize].load_icon(renderer)
                }
                ContentType::Unit => {
                    let unit = std::sync::Arc::get_mut(
                        self.logic.units.unit_types.get_mut(&key.id).unwrap(),
                    )
                    .expect("Patched UnitType is uniquely owned while loading its icons");
                    unit.load_icon(renderer);
                    unit.load_regions(renderer, self.ui.settings.settings.get_bool("linear"));
                }
                ContentType::Weather => {
                    self.logic.weather.definitions[key.id as usize].load_icon(renderer)
                }
                other => {
                    return Err(io::Error::new(
                        io::ErrorKind::Unsupported,
                        format!(
                            "Editor content region loading for {} is not implemented",
                            other.name()
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    pub(super) fn regenerate_editor_content_sprites(&mut self, force_pack: bool) -> io::Result<()> {
        let owner = self.logic.state.data.clone();
        let all_content = owner.borrow().patcher.added_content().to_vec();
        if all_content.is_empty() {
            if force_pack {
                self.reload_editor_images()?;
            }
            return Ok(());
        }

        let mut content_to_pack = Vec::new();
        {
            let data = owner.borrow();
            for target in all_content {
                let key = target.key();
                let path = if let PatchTarget::Block(reference) = &target {
                    self.logic
                        .world
                        .resolve_block(reference)
                        .minfo
                        .asset
                        .as_deref()
                } else {
                    match key.content_type {
                        ContentType::Item => self.logic.world.items[key.id as usize]
                            .minfo
                            .asset
                            .as_deref(),
                        ContentType::Liquid => self.logic.world.liquids[key.id as usize]
                            .minfo
                            .asset
                            .as_deref(),
                        ContentType::Status => self.logic.units.status_effects[key.id as usize]
                            .minfo
                            .asset
                            .as_deref(),
                        ContentType::Unit => {
                            self.logic.units.unit_types[&key.id].minfo.asset.as_deref()
                        }
                        ContentType::Weather => self.logic.weather.definitions[key.id as usize]
                            .minfo
                            .asset
                            .as_deref(),
                        other => {
                            return Err(io::Error::new(
                                io::ErrorKind::Unsupported,
                                format!(
                                    "Editor sprite generation for {} is not implemented",
                                    other.name()
                                ),
                            ));
                        }
                    }
                };
                let Some(path) = path else { continue };
                let asset = data
                    .assets
                    .iter()
                    .find_map(|asset| match asset {
                        Asset::Content(asset)
                            if asset.base.path == path
                                && asset.content_type == key.content_type
                                && asset.content.as_ref() == Some(&target) =>
                        {
                            Some(asset)
                        }
                        _ => None,
                    })
                    .unwrap();
                content_to_pack.push((target, asset.hash_data()));
            }
        }

        let packed = {
            let mut data = owner.borrow_mut();
            let existing_hashes: HashSet<_> = content_to_pack
                .iter()
                .map(|(_, hash)| hash.as_str())
                .collect();
            let mut images_with_hashes = HashSet::new();
            data.assets.retain(|asset| {
                let Asset::Image(image) = asset else {
                    return true;
                };
                if !image.is_generated() {
                    return true;
                }
                let hash = Path::new(&image.base.path)
                    .parent()
                    .unwrap()
                    .file_name()
                    .unwrap()
                    .to_str()
                    .unwrap();
                // Java records the hash before deciding whether to remove the
                // image, including hashes no longer associated with content.
                images_with_hashes.insert(hash.to_owned());
                existing_hashes.contains(hash)
            });
            content_to_pack.retain(|(_, hash)| !images_with_hashes.contains(hash));

            let inputs = data
                .assets
                .iter()
                .enumerate()
                .filter_map(|(index, asset)| match asset {
                    Asset::Image(image) => Some((format!("dp-{}", image.base.name), index)),
                    _ => None,
                })
                .collect();
            let renderer = &self.native.as_ref().unwrap().renderer;
            let linear = self.ui.settings.settings.get_bool("linear");
            let mut saver = ContentSpriteSaver {
                renderer,
                assets: &mut data.assets,
                cache: &mut self.asset_cache,
                inputs,
                pixels: HashMap::new(),
                current_hash: String::new(),
                packed: 0,
            };
            let mut outlined = HashSet::new();
            for (target, hash) in &content_to_pack {
                let key = target.key();
                saver.current_hash.clone_from(hash);
                let result = if let PatchTarget::Block(reference) = target {
                    create_block_icons(&mut self.logic.world, reference, &mut saver, linear)
                } else {
                    match key.content_type {
                        ContentType::Item => {
                            create_item_icons(&self.logic.world.items[key.id as usize], &mut saver)
                        }
                        ContentType::Liquid => Ok(()), // Liquid inherits empty UnlockableContent.createIcons.
                        ContentType::Status => {
                            let status = &self.logic.units.status_effects[key.id as usize];
                            if status.outline {
                                let icon = status.ui_icon.as_ref().unwrap();
                                if renderer.is_found(icon) && outlined.insert(icon.name.clone()) {
                                    create_status_icons(status, &mut saver, linear)
                                } else {
                                    Ok(())
                                }
                            } else {
                                Ok(())
                            }
                        }
                        ContentType::Unit => {
                            // UnitType.createIcons emits the runtime outlines and tank tread
                            // frames. DataManager invokes it regardless of generateIcons.
                            let mut unit = self.logic.units.unit_types[&key.id].as_ref().clone();
                            unit.generate_icons = true;
                            let parts =
                                mindustry::graphics::unit_icons::IconParts::from_unit(&unit);
                            let unit_saver = std::cell::RefCell::new(&mut saver);
                            let icons = mindustry::graphics::unit_icons::create_icons(
                                &unit,
                                |name| unit_saver.borrow_mut().pixels(name).unwrap(),
                                |name| unit_saver.borrow().inputs.contains_key(name),
                                &parts,
                                linear,
                                Some("dp"),
                            );
                            drop(unit_saver);
                            icons.into_iter().try_for_each(|(name, image)| {
                                saver.add(IconPage::Main, name, image)
                            })
                        }
                        ContentType::Weather => Ok(()), // Weather inherits empty UnlockableContent.createIcons.
                        _ => unreachable!("content_to_pack contains declared supported content"),
                    }
                };
                if let Err(error) = result {
                    eprintln!(
                        "Failed to create icons for {} {}: {error}",
                        key.content_type.name(),
                        key.id
                    );
                }
            }
            saver.packed
        };
        if packed > 0 || force_pack {
            self.reload_editor_images()?;
            let keys: Vec<_> = content_to_pack.into_iter().map(|(key, _)| key).collect();
            self.load_editor_content_regions(&keys)?;
        }
        Ok(())
    }
}
