// Source: core/src/mindustry/mod/DataManager.java (regenerateContentSprites)
// Source: core/src/mindustry/mod/DataPatcher.java (new-content loadIcon/load)
// Source: core/src/mindustry/mod/data/ImageAsset.java (readPng/maxDecodeSize)
// Source: core/src/mindustry/world/blocks/power/PowerGenerator.java (load)
// Source: core/src/mindustry/type/weather/{ParticleWeather,RainWeather}.java (load)
use crate::{
    Application,
    renderer::{
        Renderer,
        mod_atlas::{
            ContentIconPacker, IconPage, create_block_icons, create_item_icons, create_status_icons,
        },
    },
};
use image::{ImageEncoder, ImageFormat, ImageReader, Limits};
use mindustry::{
    ctype::{ContentType, UnlockableContent},
    graphics::{
        draw::{RegionSource, TextureRegion},
        unit_icons::RgbaImage,
    },
    modding::{
        data::{Asset, ContentAsset, ImageAsset},
        data_asset_cache::DataAssetCache,
        data_patcher::{MAX_IMAGE_SIZE, PatchTarget},
    },
    type_::WeatherKind,
    world::blocks::distribution::runtime::LogisticsBlock,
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
            // DataAssetCache stores PNGs under extensionless names.
            let mut reader = ImageReader::open(asset.base.cache_file_required(self.cache)?)?;
            reader.set_format(ImageFormat::Png);
            let mut limits = Limits::default();
            let max = (MAX_IMAGE_SIZE * 2) as u32;
            limits.max_image_width = Some(max);
            limits.max_image_height = Some(max);
            reader.limits(limits);
            let rgba = reader.decode()?.into_rgba8();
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
            if image.width > MAX_IMAGE_SIZE as u32 {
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
    /// DataPatcher reports missing icons on the originating ContentAsset. The
    /// post-packing reload below only refreshes regions, not parse diagnostics.
    pub(super) fn load_editor_content_regions(&mut self, keys: &[PatchTarget]) -> io::Result<()> {
        let owner = self.logic.state.data.clone();
        self.refresh_content_regions(keys, Some(&mut owner.borrow_mut().assets));
        Ok(())
    }

    fn refresh_content_regions(&mut self, keys: &[PatchTarget], mut assets: Option<&mut [Asset]>) {
        let renderer = &self.native.as_ref().unwrap().renderer;
        let linear = self.ui.settings.settings.get_bool("linear");
        for target in keys {
            let key = target.key();
            let id = key.id as usize;
            let content: &UnlockableContent = match target {
                PatchTarget::Block(reference) => {
                    let world = &mut self.logic.world;
                    world.blocks.resolve_mut(reference).load_icon(renderer);
                    Renderer::load_block_regions(world, reference, renderer);
                    let block = world.blocks.resolve_mut(reference);
                    // Team/variant sprites resolve by name. HeaterGenerator
                    // also inherits PowerGenerator.load for its own drawer.
                    if let Some(handle) = world.logistics.definitions.get(&reference.object_id()) {
                        let mut definition = handle.borrow_mut();
                        if let LogisticsBlock::HeaterGenerator(heater) = &mut *definition {
                            heater.consumer.generator.drawer.load(block, renderer);
                        }
                    }
                    &block.content
                }
                PatchTarget::Other(_) => match key.content_type {
                    ContentType::Item => {
                        let item = &mut self.logic.world.items[id];
                        item.load_icon(renderer);
                        &item.unlockable
                    }
                    ContentType::Liquid => {
                        let liquid = &mut self.logic.world.liquids[id];
                        liquid.load_icon(renderer);
                        &liquid.unlockable
                    }
                    ContentType::Status => {
                        let status = &mut self.logic.units.status_effects[id];
                        status.load_icon(renderer);
                        &status.unlockable
                    }
                    ContentType::Unit => {
                        let unit = std::sync::Arc::make_mut(
                            self.logic.units.unit_types.get_mut(&key.id).unwrap(),
                        );
                        unit.load_icon(renderer);
                        unit.load_regions(renderer, linear);
                        &unit.unlockable
                    }
                    ContentType::Weather => {
                        let weather = &mut self.logic.weather.definitions[id];
                        weather.load_icon(renderer);
                        match &mut weather.kind {
                            WeatherKind::Rain(rain) => rain.load(renderer),
                            WeatherKind::Particle(particle) => {
                                // Noise textures are requested by draw_weather.
                                particle.load(renderer);
                            }
                            WeatherKind::Base => {}
                        }
                        continue;
                    }
                    // Nested definitions such as BulletType are not
                    // UnlockableContent; their regions are bound by initialize.
                    _ => continue,
                },
            };
            let Some(assets) = assets.as_deref_mut() else {
                continue;
            };
            if renderer.is_found(content.ui_icon.as_ref().unwrap()) {
                continue;
            }
            if let Some(asset) = assets.iter_mut().find_map(|asset| match asset {
                Asset::Content(asset) if asset.content.as_ref() == Some(target) => Some(asset),
                _ => None,
            }) {
                asset.warnings.push(format!(
                    "[{}] Could not find an icon. Ensure that you have an image named '{}' loaded. Remember that imported images always have the 'dp-' prefix automatically applied.",
                    asset.base.name, content.name
                ));
            }
        }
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

        let mut content_to_pack: Vec<_> = {
            let data = owner.borrow();
            // ContentParser binds the asset to the actual target, including
            // the original Block reference. Implicit content has no such link.
            let sources: HashMap<_, _> = data
                .assets
                .iter()
                .filter_map(|asset| {
                    let Asset::Content(asset) = asset else {
                        return None;
                    };
                    Some((asset.content.as_ref()?, asset))
                })
                .collect();
            all_content
                .into_iter()
                .filter_map(|target| {
                    let asset = sources.get(&target)?;
                    ContentAsset::LOADABLE_CONTENT
                        .contains(&target.key().content_type)
                        .then(|| (target, asset.hash_data()))
                })
                .collect()
        };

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
            self.refresh_content_regions(&keys, None);
        }
        Ok(())
    }
}
