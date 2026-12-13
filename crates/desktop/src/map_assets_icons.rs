// Source: core/src/mindustry/mod/DataManager.java (regenerateContentSprites)
// Source: core/src/mindustry/mod/DataPatcher.java (new-content loadIcon/load)
use crate::{
    Application,
    renderer::{
        Renderer,
        mod_atlas::{
            ContentIconPacker, IconPage, create_block_icons, create_item_icons,
            create_status_icons,
        },
    },
};
use image::ImageEncoder;
use mindustry::{
    core::{FileTree, World},
    ctype::UnlockableContent,
    entities::{UnitWorld, WeatherWorld},
    graphics::{
        draw::{RegionSource, TextureRegion},
        unit_icons::{self, IconParts, IconSource, RgbaImage},
    },
    modding::{
        data::{Asset, AssetRef, ImageAsset},
        data_asset_cache::DataAssetCache,
        data_patcher::{PatchContext, PatchTarget},
    },
    type_::{UnitType, Weather, weather::WeatherKind},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    error::Error,
    io,
    path::Path,
};

/// DataManager's saver reads only the image map captured before createIcons.
/// Generated outputs go to the canonical asset list, never back into that map.
struct ContentSpriteSaver<'a> {
    renderer: &'a Renderer,
    assets: &'a mut Vec<AssetRef>,
    cache: &'a mut DataAssetCache,
    inputs: HashMap<String, usize>,
    pixels: RefCell<HashMap<String, RgbaImage>>,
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

impl ContentSpriteSaver<'_> {
    fn source_pixels(&self, name: &str) -> RgbaImage {
        if let Some(image) = self.pixels.borrow().get(name) {
            return image.clone();
        }
        let Some(&index) = self.inputs.get(name) else {
            return blank_pixmap();
        };
        let body = self.assets[index].borrow();
        let Asset::Image(asset) = &*body else {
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
        self.pixels.borrow_mut().insert(name.to_owned(), image.clone());
        image
    }

    fn create_unit_icons(
        &mut self,
        unit: &UnitType,
        linear: bool,
        outlined: &mut HashSet<String>,
    ) -> Result<(), Box<dyn Error>> {
        let icons = unit_icons::create_icons(
            unit,
            |name| self.source_pixels(name),
            |name| self.renderer.has_region(name),
            &IconParts::from_unit(unit),
            linear,
            IconSource::Map(&|name| self.inputs.contains_key(name)),
            outlined,
        );
        for (name, image) in icons {
            self.add(IconPage::Main, name, image)?;
        }
        Ok(())
    }
}

impl ContentIconPacker for ContentSpriteSaver<'_> {
    fn pixels(&mut self, name: &str) -> Result<RgbaImage, Box<dyn Error>> {
        Ok(self.source_pixels(name))
    }

    fn add(
        &mut self,
        _page: IconPage,
        name: String,
        image: RgbaImage,
    ) -> Result<(), Box<dyn Error>> {
        let saved = (|| -> io::Result<()> {
            if image.width > 2000 {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "Max image size exceeded"));
            }
            let name = name.strip_prefix("dp-").unwrap_or(&name);
            let mut asset = ImageAsset::default();
            asset.base.set_path(&format!("generated/{}/{name}.png", self.current_hash));
            let mut bytes = Vec::new();
            image::codecs::png::PngEncoder::new(&mut bytes)
                .write_image(&image.pixels, image.width, image.height, image::ExtendedColorType::Rgba8)
                .map_err(io::Error::other)?;
            asset.base.update_data(&bytes, self.cache)?;
            self.assets.push(AssetRef::new(Asset::Image(asset)));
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

/// ParticleWeather.load returns the original standalone texture request.
/// The caller submits it after releasing the weather definition borrow.
pub(super) fn load_weather_regions(weather: &mut Weather, renderer: &Renderer) -> Option<String> {
    weather.load_icon(renderer);
    match &mut weather.kind {
        WeatherKind::Base => None,
        WeatherKind::Particle(particle) => particle.load(renderer),
        WeatherKind::Rain(rain) => {
            rain.load(renderer);
            None
        }
    }
}

/// Shared by native map/save/network installation and the editor apply pass.
pub(super) fn load_content_regions(
    renderer: &mut Renderer,
    files: &FileTree,
    linear: bool,
    context: &mut PatchContext<'_>,
    target: &PatchTarget,
) -> Result<(), String> {
    MapAtlas { renderer, files, linear }.bind(
        context.world, context.units.as_deref_mut(), context.weather, target, true,
    )
}

struct MapAtlas<'a> {
    renderer: &'a mut Renderer,
    files: &'a FileTree,
    linear: bool,
}

impl MapAtlas<'_> {
    fn bind(
        &mut self,
        world: &mut World,
        units: Option<&mut UnitWorld>,
        weather: &RefCell<&mut WeatherWorld>,
        target: &PatchTarget,
        warn_missing_icon: bool,
    ) -> Result<(), String> {
        let renderer = &mut *self.renderer;
        let content = match target {
            PatchTarget::Item(reference) => {
                let item = world.items.resolve_mut(reference);
                item.load_icon(renderer);
                &item.unlockable
            }
            PatchTarget::Block(reference) => {
                let junction = world.blocks.class(reference) == mindustry::world::BlockClass::DuctJunction;
                let block = world.blocks.resolve_mut(reference);
                block.load_icon(renderer);
                if block.is_floor() {
                    world.environment.load_floor(block, renderer);
                } else {
                    world.environment.load_tiled_wall(block, renderer);
                }
                if junction {
                    block.square_sprite = true;
                }
                if let Some(definition) = world.defense.blocks.get(&reference.object_id()) {
                    definition.borrow_mut().load_draw_regions(block, renderer);
                }
                mindustry::world::blocks::production::ProductionRuntime::load_block(world, reference, renderer);
                mindustry::world::blocks::distribution::runtime::LogisticsRuntime::load_power_drawer(
                    world, reference, renderer,
                );
                &world.resolve_block(reference).content
            }
            PatchTarget::Liquid(reference) => {
                let liquid = world.liquids.resolve_mut(reference);
                liquid.load_icon(renderer);
                &liquid.unlockable
            }
            PatchTarget::Status(reference) => {
                let status = units.unwrap().status_effects.resolve_mut(reference);
                status.load_icon(renderer);
                &status.unlockable
            }
            PatchTarget::Unit(reference) => {
                let unit = units.unwrap().resolve_unit_type_mut(reference);
                unit.load_icon(renderer);
                unit.load_regions(renderer, self.linear);
                &unit.unlockable
            }
            PatchTarget::Weather(reference) => {
                let noise = load_weather_regions(weather.borrow_mut().definition_mut(reference), renderer);
                if let Some(path) = noise {
                    renderer.preload_weather_noise(&path, self.files).map_err(|error| error.to_string())?;
                }
                // DataPatcher exempts Weather from the missing-icon warning.
                return Ok(());
            }
            PatchTarget::TeamEntry(reference) => {
                let team = world.team_entries.resolve_mut(reference);
                team.load_icon(renderer);
                &team.unlockable
            }
            PatchTarget::Other(key) => return Err(format!(
                "Content region loading for {} is not implemented", key.content_type.name(),
            )),
        };
        if warn_missing_icon && !renderer.is_found(content.ui_icon.as_ref().unwrap()) {
            if let Some(asset) = &content.minfo.asset {
                asset.content_mut().warnings.push(format!(
                    "[{}] Could not find an icon. Ensure that you have an image named '{}' loaded. Remember that imported images always have the 'dp-' prefix automatically applied.",
                    content.name.strip_prefix("dp-").unwrap(), content.name,
                ));
            }
        }
        Ok(())
    }
}

impl Application {
    /// added_content includes retained declarations no longer in the active loader.
    pub(super) fn editor_asset_content(&self, target: &PatchTarget) -> &UnlockableContent {
        match target {
            PatchTarget::Item(r) => &self.logic.world.items.resolve(r).unlockable,
            PatchTarget::Block(r) => &self.logic.world.resolve_block(r).content,
            PatchTarget::Liquid(r) => &self.logic.world.liquids.resolve(r).unlockable,
            PatchTarget::Status(r) => &self.logic.units.status_effects.resolve(r).unlockable,
            PatchTarget::Unit(r) => &self.logic.units.resolve_unit_type(r).unlockable,
            PatchTarget::Weather(r) => &self.logic.weather.definition(r).unlockable,
            PatchTarget::TeamEntry(r) => &self.logic.world.team_entries.resolve(r).unlockable,
            PatchTarget::Other(_) => unreachable!("Map content assets have typed targets"),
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

        let mut content_to_pack = Vec::new();
        for target in all_content {
            let Some(asset) = &self.editor_asset_content(&target).minfo.asset else { continue };
            content_to_pack.push((target, asset.content().hash_data()));
        }

        let packed = {
            let mut data = owner.borrow_mut();
            let existing_hashes: HashSet<_> = content_to_pack.iter().map(|(_, hash)| hash.as_str()).collect();
            let mut images_with_hashes = HashSet::new();
            data.assets.retain(|asset| {
                let body = asset.borrow();
                let Asset::Image(image) = &*body else { return true };
                if !image.is_generated() {
                    return true;
                }
                let hash = Path::new(&image.base.path).parent().unwrap().file_name().unwrap().to_str().unwrap();
                // Java records the hash before deciding whether to remove the
                // image, including hashes no longer associated with content.
                images_with_hashes.insert(hash.to_owned());
                existing_hashes.contains(hash)
            });
            content_to_pack.retain(|(_, hash)| !images_with_hashes.contains(hash));

            let inputs = data.assets.iter().enumerate().filter_map(|(index, asset)| {
                match &*asset.borrow() {
                    Asset::Image(image) => Some((format!("dp-{}", image.base.name), index)),
                    _ => None,
                }
            }).collect();
            let renderer = &self.native.as_ref().unwrap().renderer;
            let linear = self.ui.settings.settings.get_bool("linear");
            let mut saver = ContentSpriteSaver {
                renderer,
                assets: &mut data.assets,
                cache: &mut self.asset_cache,
                inputs,
                pixels: RefCell::new(HashMap::new()),
                current_hash: String::new(),
                packed: 0,
            };
            let mut outlined = HashSet::new();
            for (target, hash) in &content_to_pack {
                saver.current_hash.clone_from(hash);
                let result = match target {
                    PatchTarget::Block(reference) => {
                        create_block_icons(&mut self.logic.world, reference, &mut saver, linear)
                    }
                    PatchTarget::Item(reference) => {
                        create_item_icons(self.logic.world.items.resolve(reference), &mut saver)
                    }
                    PatchTarget::Status(reference) => {
                        let status = self.logic.units.status_effects.resolve(reference);
                        let icon = status.ui_icon.as_ref().unwrap();
                        if status.outline && renderer.is_found(icon) && outlined.insert(icon.name.clone()) {
                            create_status_icons(status, &mut saver, linear)
                        } else {
                            Ok(())
                        }
                    }
                    PatchTarget::Unit(reference) => {
                        saver.create_unit_icons(self.logic.units.resolve_unit_type(reference), linear, &mut outlined)
                    }
                    // These inherit UnlockableContent.createIcons, which emits no sprites.
                    PatchTarget::Liquid(_) | PatchTarget::Weather(_) | PatchTarget::TeamEntry(_) => Ok(()),
                    PatchTarget::Other(_) => unreachable!("Map content assets have typed targets"),
                };
                if let Err(error) = result {
                    let key = target.key();
                    eprintln!("Failed to create icons for {} {}: {error}", key.content_type.name(), key.id);
                }
            }
            saver.packed
        };
        if packed > 0 || force_pack {
            self.reload_editor_images()?;
            // DataManager rebinds the newly packed content, without repeating
            // DataPatcher's initial diagnostic or changing loader membership.
            let mut atlas = MapAtlas {
                renderer: &mut self.native.as_mut().unwrap().renderer,
                files: &self.file_tree,
                linear: self.ui.settings.settings.get_bool("linear"),
            };
            let weather = RefCell::new(&mut self.logic.weather);
            for (target, _) in content_to_pack {
                if let Err(error) = atlas.bind(
                    &mut self.logic.world, Some(&mut self.logic.units), &weather, &target, false,
                ) {
                    eprintln!("Failed to load icons for {target:?}: {error}");
                }
            }
        }
        Ok(())
    }
}
