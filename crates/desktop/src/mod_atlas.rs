// Source: core/src/mindustry/mod/Mods.java (loadAsync, packSprites, loadSync)
// Source: core/src/mindustry/graphics/MultiPacker.java
// Source: Arc/arc-core/src/arc/graphics/Pixmaps.java (bleed(Pixmap,int))
use super::*;
use crate::asset_runtime::PatchPacker;
use mindustry::{
    arc::util::log,
    ctype::ModOrigin,
    game::event_type::AtlasPackEvent,
    graphics::{
        Pal,
        multi_packer::{AtlasPacker, ContentIconPacker, IconPage, PackedRegion},
        unit_icons::RgbaImage,
    },
    modding::{
        java_mod::{SpriteImage, SpritePacker, SpriteRegion},
        mods::Mods,
    },
    world::blocks::environment::{EnvironmentBlock, Floor, OreBlock},
};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
};

fn icon_page(path: &Path) -> IconPage {
    let path = path.to_string_lossy().replace('\\', "/");
    if path.contains("sprites/blocks/environment")
        || path.contains("sprites-override/blocks/environment")
    {
        IconPage::Environment
    } else if path.contains("sprites/rubble") || path.contains("sprites-override/rubble") {
        IconPage::Rubble
    } else if path.contains("sprites/ui") || path.contains("sprites-override/ui") {
        IconPage::Ui
    } else {
        IconPage::Main
    }
}

/// MultiPacker.printStats counts the final rect map, not the added-rect list
/// (multiple replacements can leave duplicate names in that list).
type PackedPage<'a> = (&'a RgbaImage, Vec<&'a PatchAtlasRegion>);

fn print_stats(pages: &[Vec<PackedPage<'_>>; 4]) {
    if log::level() != log::Level::Debug {
        return;
    }
    log::debug!(
        "Total pages: {}",
        pages.iter().flatten().filter(|(_, regions)| !regions.is_empty()).count()
    );
    for (kind, pages) in IconPage::ALL.into_iter().zip(pages) {
        let count = pages.len();
        let color = if count > 1 { "&fb&lr" } else { "&lg" };
        let suffix = if count > 1 { "s" } else { "" };
        log::debug!("[Atlas] [&ly{}&fr]", kind.name());
        log::debug!("[Atlas] - {color}{count} page{suffix}&r");
        for (index, (image, regions)) in pages.iter().enumerate() {
            let (width, height) = (image.width, image.height);
            let mut names = HashSet::new();
            let area: f32 = regions
                .iter()
                .filter(|r| names.insert(r.name.as_str()))
                .map(|r| (r.width * r.height) as f32)
                .sum();
            let used = (area / (width * height) as f32 * 100.0) as i32;
            log::debug!("[Atlas] - [{index}] {width}x{height} (&lk{used}% used&fr)");
        }
    }
}

/// Original Fi.findAll visits children in directory iteration order.
fn png_files(root: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    if !root.exists() {
        return Ok(());
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            png_files(&entry.path(), out)?;
        } else if entry.path().extension().is_some_and(|ext| ext == "png") {
            out.push(entry.path());
        }
    }
    Ok(())
}

fn load_image(path: &Path) -> Result<RgbaImage, Box<dyn Error>> {
    let image = image::open(path)?.into_rgba8();
    Ok(RgbaImage {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}

/// This is the iterative overload, not two calls to the single-pass bleed.
fn bleed(image: &mut RgbaImage, max_iterations: usize) {
    const OFFSETS: [(i32, i32); 8] = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    let mut valid: Vec<_> = image.pixels.chunks_exact(4).map(|p| p[3] != 0).collect();
    let mut pending: Vec<_> = valid
        .iter()
        .enumerate()
        .filter_map(|(i, v)| (!v).then_some(i))
        .collect();
    let mut last_pending = usize::MAX;
    for _ in 0..max_iterations {
        if pending.is_empty() || pending.len() == last_pending {
            break;
        }
        last_pending = pending.len();
        let mut changed = Vec::new();
        let mut index = 0;
        while index < pending.len() {
            let pixel = pending[index];
            let x = (pixel % image.width as usize) as i32;
            let y = (pixel / image.width as usize) as i32;
            let mut sum = [0_u32; 3];
            let mut count = 0;
            for (dx, dy) in OFFSETS {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= image.width as i32 || ny >= image.height as i32 {
                    continue;
                }
                let next = ny as usize * image.width as usize + nx as usize;
                if valid[next] {
                    for c in 0..3 {
                        sum[c] += image.pixels[next * 4 + c] as u32;
                    }
                    count += 1;
                }
            }
            if count != 0 {
                for c in 0..3 {
                    image.pixels[pixel * 4 + c] = (sum[c] / count) as u8;
                }
                pending.swap_remove(index);
                changed.push(pixel);
            } else {
                index += 1;
            }
        }
        for pixel in changed {
            valid[pixel] = true;
        }
    }
}

struct ModIconPacker<'a> {
    packers: &'a mut [PatchPacker; 4],
    atlas: &'a Renderer,
    outlined: &'a mut HashSet<String>,
}

struct PublishedPacker<'a> {
    packer: ModIconPacker<'a>,
    regions: HashMap<String, PackedRegion>,
}

fn packed_region(kind: usize, page: usize, rect: &PatchAtlasRegion) -> PackedRegion {
    PackedRegion {
        page: [kind, page],
        bounds: [rect.x, rect.y, rect.width, rect.height].map(|v| v as i32),
    }
}

impl AtlasPacker for PublishedPacker<'_> {
    fn atlas(&self) -> &dyn RegionSource {
        self.packer.atlas
    }
    fn outlined(&mut self, name: &str, register: bool) -> bool {
        SpritePacker::outlined(&mut self.packer, name, register)
    }
    fn has(&self, page: Option<usize>, name: &str) -> bool {
        SpritePacker::has(&self.packer, page, name)
    }
    fn get(&self, name: &str, packed: bool) -> Option<PackedRegion> {
        if packed {
            self.packer.packers.iter().enumerate().find_map(|(kind, packer)| {
                let (page, rect) = packer.region_page(name)?;
                Some(packed_region(kind, page, rect))
            })
        } else {
            let name = self.atlas().region(name).name;
            self.regions.get(&name).copied()
        }
    }
    fn page(&mut self, [kind, page]: [usize; 2]) -> &mut RgbaImage {
        self.packer.packers[kind].page_image(page)
    }
    fn add(
        &mut self,
        page: usize,
        name: String,
        image: RgbaImage,
        splits: Option<[i32; 4]>,
        pads: Option<[i32; 4]>,
    ) -> Result<(), String> {
        let original = [image.width, image.height];
        self.packer.packers[page].pack_region(name, image, splits, pads, original, [0, 0])
    }
    fn print_stats(&self) {
        print_stats(&self.packer.packers.each_ref().map(|packer| packer.pages().collect()));
    }
}

impl RegionSource for ModIconPacker<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        for packer in self.packers.iter() {
            if let Some((_, rect)) = packer.get_region(name) {
                return TextureRegion::with_identity(
                    name,
                    rect.width as f32,
                    rect.height as f32,
                    RegionIdentity::fresh(),
                );
            }
        }
        RegionSource::region(self.atlas, name)
    }
    fn has_region(&self, name: &str) -> bool {
        self.packers.iter().any(|p| p.has(name)) || self.atlas.has_region(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.atlas.is_found(region)
    }
}

impl ContentIconPacker for ModIconPacker<'_> {
    fn has_packed(&self, name: &str) -> bool {
        self.packers.iter().any(|p| p.has(name))
    }
    fn outlined(&mut self) -> &mut HashSet<String> {
        self.outlined
    }
    fn pixels(&mut self, name: &str) -> Result<RgbaImage, Box<dyn Error>> {
        // Original Mods' shadow atlas uses the packed error region when the
        // requested name has no packed pixmap. This belongs to the Mods owner,
        // not to the shared createIcons algorithm or the DataManager saver.
        let (page, rect) = self
            .packers
            .iter()
            .find_map(|p| p.get_region(name))
            .or_else(|| self.packers.iter().find_map(|p| p.get_region("error")))
            .unwrap();
        Ok(page.crop(rect.x as i32, rect.y as i32, rect.width, rect.height))
    }
    fn add(
        &mut self,
        page: IconPage,
        name: String,
        image: RgbaImage,
    ) -> Result<(), Box<dyn Error>> {
        self.packers[page.index()]
            .pack(name, image)
            .map_err(io::Error::other)?;
        Ok(())
    }
}

pub(crate) fn decode_pixmap(bytes: &[u8]) -> Result<RgbaImage, String> {
    let image = image::load_from_memory(bytes)
        .map_err(|error| error.to_string())?
        .into_rgba8();
    Ok(RgbaImage {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}

fn sprite(image: RgbaImage) -> SpriteImage {
    SpriteImage {
        width: image.width,
        height: image.height,
        pixels: image.pixels,
    }
}

fn rgba(image: SpriteImage) -> RgbaImage {
    RgbaImage {
        width: image.width,
        height: image.height,
        pixels: image.pixels,
    }
}

impl SpritePacker for ModIconPacker<'_> {
    fn outlined(&mut self, name: &str, register: bool) -> bool {
        if register {
            self.register_outlined(name)
        } else {
            self.is_outlined(name)
        }
    }

    fn has(&self, page: Option<usize>, name: &str) -> bool {
        match page {
            None => self.has_packed(name),
            Some(page) => self.packers.get(page).is_some_and(|p| p.has(name)),
        }
    }

    fn read(&self, name: &str, packed: bool) -> Result<Option<SpriteImage>, String> {
        if packed {
            return Ok(self.packers.iter().find_map(|p| {
                let (image, rect) = p.get_region(name)?;
                Some(sprite(image.crop(rect.x as i32, rect.y as i32, rect.width, rect.height)))
            }));
        }
        // MultiPacker.get consults Core.atlas, not getPacked. Before the flush
        // this is the original atlas; AtlasPackEvent sees the published one.
        let name = RegionSource::region(self.atlas, name).name;
        if let Some(image) = self.atlas.source_images.get(&name) {
            return Ok(Some(sprite(image.clone())));
        }
        let region = self.atlas.regions.get(&name).unwrap();
        let image = load_image(&region.image).map_err(|error| error.to_string())?;
        Ok(Some(sprite(image.crop(
            (region.uv[0].min(region.uv[2]) * image.width as f32).round() as i32,
            (region.uv[1].min(region.uv[3]) * image.height as f32).round() as i32,
            region.width as u32,
            region.height as u32,
        ))))
    }

    fn pack(&mut self, page: usize, name: String, region: SpriteRegion) -> Result<(), String> {
        let packer = self.packers.get_mut(page).ok_or("Unknown MultiPacker page")?;
        let [x, y, w, h] = region.bounds;
        let image = rgba(region.image);
        let image = if [x, y, w, h] == [0, 0, image.width as i32, image.height as i32] {
            image
        } else {
            let w = u32::try_from(w).map_err(|_| "Negative PixmapRegion width")?;
            let h = u32::try_from(h).map_err(|_| "Negative PixmapRegion height")?;
            image.crop(x, y, w, h)
        };
        let original = [image.width, image.height];
        packer.pack_region(name, image, region.splits, region.pads, original, [0, 0])
    }

    fn decode(&self, bytes: &[u8]) -> Result<SpriteImage, String> {
        decode_pixmap(bytes).map(sprite)
    }

    fn outline(&self, image: SpriteImage, color: u32, radius: i32) -> SpriteImage {
        sprite(rgba(image).outline(Color::rgba8888(color), radius))
    }

    fn draw(
        &self,
        image: SpriteImage,
        source: SpriteImage,
        [x, y]: [i32; 2],
        [sx, sy, w, h]: [i32; 4],
        blend: bool,
    ) -> SpriteImage {
        let mut image = rgba(image);
        image.draw_region(&rgba(source), sx, sy, w, h, x, y, blend);
        sprite(image)
    }
}

/// Block.createIcons is a runtime operation, distinct from the vanilla tools'
/// block_icons::generate (which also scales UI icons and computes block_colors).
pub(crate) fn create_block_icons(
    world: &mut mindustry::core::World,
    reference: &mindustry::ctype::ContentRef,
    packer: &mut impl ContentIconPacker,
    linear: bool,
) -> Result<(), Box<dyn Error>> {
    let block = world.resolve_block(reference);
    if block.kind == mindustry::world::BlockKind::OreBlock {
        for variant in 1..=block.variants {
            let name = format!("{}{variant}", block.name);
            let source = if packer.has_region(&name) {
                packer.pixels(&name)?
            } else {
                let id = block
                    .item_drop
                    .ok_or_else(|| format!("{} must have an item drop!", block.name))?;
                let item = &world.items[id as usize];
                packer.pixels(&format!("{}{variant}", item.name))?
            };
            let image = OreBlock::create_icon(&source)?;
            let full = (variant == 1).then(|| image.clone());
            packer.add(IconPage::Environment, name, image)?;
            if let Some(full) = full {
                packer.add(IconPage::Main, format!("block-{}-full", block.name), full)?;
            }
        }
        return Ok(());
    }
    if let Some(definition) = world.environment.definitions.get(&reference.object_id())
        && let EnvironmentBlock::ShallowLiquid(shallow) = &*definition.borrow()
    {
        for (name, image) in shallow.create_icons(block, world, |name| packer.pixels(name))? {
            packer.add(IconPage::Environment, name, image)?;
        }
        return Ok(());
    }
    if !world.resolve_block(reference).synthetic() {
        let pixels = packer.pixels(
            &world
                .resolve_block(reference)
                .full_icon
                .as_ref()
                .unwrap()
                .name,
        )?;
        world.resolve_block_mut(reference).map_color = Color::rgba8888(u32::from_be_bytes(
            pixels.get_raw(pixels.width / 2, pixels.height / 2),
        ));
    }
    let block = world.resolve_block(reference);
    let team_region = block.team_base_region(packer);
    if packer.is_found(&team_region) {
        for team in mindustry::game::Team::all() {
            let name = format!("{}-team-{}", block.name, team.name);
            if team.has_palette && !packer.has_region(&name) {
                let source = packer.pixels(&team_region.name)?;
                let mut image = RgbaImage::new(source.width, source.height);
                for x in 0..source.width {
                    for y in 0..source.height {
                        let color = source.get_raw(x, y);
                        let index = match u32::from_be_bytes(color) {
                            0xffffffff => Some(0),
                            0xdcc6c6ff | 0xdbc5c5ff => Some(1),
                            0x9d7f7fff | 0x9e8080ff => Some(2),
                            _ => None,
                        };
                        image.set_raw(
                            x,
                            y,
                            match index {
                                Some(index) => (team.palettei[index] as u32).to_be_bytes(),
                                None => color,
                            },
                        );
                    }
                }
                if linear {
                    image.bleed();
                }
                packer.add(IconPage::Main, name, image)?;
            }
        }
        world.resolve_block_mut(reference).load_team_regions(&team_region, packer);
    }
    let block = world.resolve_block(reference);
    let icons = mindustry::graphics::BlockRenderer::icons(world, reference, packer);
    let mut last = None;
    if block.outline_icon {
        let index = if block.outlined_icon >= 0 {
            (block.outlined_icon as usize).min(icons.len() - 1)
        } else {
            icons.len() - 1
        };
        let region = &icons[index];
        if packer.is_found(region) {
            let mut image = packer.pixels(&region.name)?.outline_region(
                block.outline_color,
                block.outline_radius,
                0,
            );
            if linear {
                image.bleed();
            }
            last = Some(image.clone());
            packer.add(IconPage::Main, region.name.clone(), image)?;
        }
    }
    let outlines = mindustry::graphics::BlockRenderer::outline_regions(world, reference, packer);
    for region in outlines {
        if packer.is_found(&region) {
            let mut image = packer.pixels(&region.name)?.outline_region(
                block.outline_color,
                block.outline_radius,
                0,
            );
            if linear {
                image.bleed();
            }
            packer.add(IconPage::Main, format!("{}-outline", region.name), image)?;
        }
    }
    if !icons.is_empty() && packer.is_found(&icons[0]) {
        let mut image = packer.pixels(&icons[0].name)?;
        for (index, region) in icons.iter().enumerate().skip(1) {
            if index == icons.len() - 1 && last.is_some() {
                image.draw(last.as_ref().unwrap(), 0, 0, true);
            } else {
                image.draw(&packer.pixels(&region.name)?, 0, 0, true);
            }
        }
        packer.add(IconPage::Main, format!("block-{}-full", block.name), image)?;
    }
    // Floor.createIcons follows Block.createIcons. Unlike the vanilla tool,
    // runtime floors may supply their own edge stencil.
    if let Some(floor) = world.floor(reference)
        && &floor.blend_group == reference
    {
        let edge = format!("{}-edge", block.name);
        if !packer.has_region(&edge) {
            let base = packer.pixels(&icons[0].name)?;
            let stencil = format!("{}-edge-stencil", block.name);
            let stencil = if packer.has_region(&stencil) {
                packer.pixels(&stencil)?
            } else {
                packer.pixels("edge-stencil")?
            };
            packer.add(
                IconPage::Environment,
                edge,
                Floor::create_edge(&base, &stencil),
            )?;
        }
    }
    Ok(())
}

/// Item.createIcons transition generation; the owner supplies Mod-specific
/// pregenerated/generateIcons policy, which DataManager does not apply.
pub(crate) fn create_item_icons(
    item: &mindustry::type_::Item,
    packer: &mut impl ContentIconPacker,
) -> Result<(), Box<dyn Error>> {
    if item.frames > 0 && item.transition_frames > 0 {
        let frames: Vec<_> = (1..=item.frames)
            .map(|frame| packer.pixels(&format!("{}{frame}", item.name)))
            .collect::<Result<_, _>>()?;
        for i in 0..item.frames as usize {
            for j in 1..=item.transition_frames {
                let alpha = j as f32 / (item.transition_frames + 1) as f32;
                let index = i as i32 * (item.transition_frames + 1) + j;
                let source = &frames[i];
                let over = &frames[(i + 1) % frames.len()];
                let mut image = RgbaImage::new(source.width, source.height);
                for y in 0..source.height {
                    for x in 0..source.width {
                        let mut color = Color::rgba8888(u32::from_be_bytes(source.get_raw(x, y)));
                        color.lerp(
                            Color::rgba8888(u32::from_be_bytes(over.get_raw(x, y))),
                            alpha,
                        );
                        image.set_raw(x, y, color.rgba().to_be_bytes());
                    }
                }
                packer.add(IconPage::Main, format!("{}-t{index}", item.name), image)?;
            }
        }
    }
    Ok(())
}

/// StatusEffect.createIcons shares MultiPacker.registerOutlined with UnitType.
pub(crate) fn create_status_icons(
    status: &mindustry::type_::StatusEffect,
    packer: &mut impl ContentIconPacker,
    linear: bool,
) -> Result<(), Box<dyn Error>> {
    if status.outline {
        let icon = status.ui_icon.as_ref().unwrap();
        if packer.is_found(icon) && packer.register_outlined(&icon.name) {
            let mut image = packer.pixels(&icon.name)?.outline_region(Pal::GRAY, 3, 0);
            if linear {
                image.bleed();
            }
            packer.add(IconPage::Ui, icon.name.clone(), image)?;
        }
    }
    Ok(())
}

impl Renderer {
    /// Runs on the GL owner after base atlas creation and mod content declaration,
    /// before Schematics/content.init/content.load and Fonts.mergeFontAtlas.
    pub fn repack_mod_atlas(
        &mut self,
        mods: &Mods,
        assets: &Path,
        logic: &mut mindustry::core::Logic,
        linear: bool,
        fire: impl FnOnce(&mut mindustry::core::Logic, AtlasPackEvent<'_>) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let (world, units) = (&mut logic.world, &mut logic.units);
        let enabled = mods.ordered_mods();
        if enabled.is_empty() {
            return Ok(());
        }
        let start = std::time::Instant::now();
        let max = unsafe { self.gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) } as u32;
        let mut packers = IconPage::ALL.map(|page| {
            let (width, height) = page.dimensions(max);
            PatchPacker::new(width, height)
        });
        let mut scales = HashMap::new();
        let mut tasks = Vec::new();
        let mut total_sprites = 0;
        let mut outlined = HashSet::new();
        for &loaded in &enabled {
            let mut count = 0;
            for (directory, prefix) in [("sprites", true), ("sprites-override", false)] {
                let mut files = Vec::new();
                png_files(&loaded.root.join(directory), &mut files)?;
                count += files.len();
                for path in files {
                    let base = path.file_name().unwrap().to_str().unwrap().strip_suffix(".png").unwrap();
                    if base.is_empty() {
                        continue;
                    }
                    let region = base.split('.').next().unwrap();
                    if !prefix && !self.regions.contains_key(region) {
                        crate::native_log::warn!(
                            "[Mods] Sprite '{region}' in mod '{}' attempts to override a non-existent sprite.",
                            loaded.name
                        );
                    }
                    let categorized = base.split_once('-').is_some_and(|(_, tail)| {
                        tail.starts_with(&format!("{}-", loaded.name))
                    });
                    let full = if prefix && !categorized {
                        format!("{}-{base}", loaded.name)
                    } else {
                        base.to_owned()
                    };
                    tasks.push((loaded, path, full));
                }
            }
            if count != 0 {
                // The original submits file reads first but executes all pack
                // runnables only after the last Mod.packSprites callback.
                mods.pack_java_sprites(loaded, &mut ModIconPacker {
                    packers: &mut packers,
                    atlas: self,
                    outlined: &mut outlined,
                })?;
                log::debug!(
                    "Packed {count} images for mod '{}'.",
                    loaded.meta.name.as_deref().unwrap()
                );
                total_sprites += count;
            }
        }
        if tasks.is_empty() {
            return Ok(());
        }
        for (loaded, path, full) in tasks {
            let result = (|| -> Result<(), Box<dyn Error>> {
                let mut image = load_image(&path)?;
                if linear && !loaded.meta.pregenerated {
                    bleed(&mut image, 2);
                }
                packers[icon_page(&path).index()]
                    .pack(full.clone(), image)
                    .map_err(io::Error::other)?;
                if loaded.meta.texturescale != 1.0 {
                    scales.insert(full, loaded.meta.texturescale);
                }
                Ok(())
            })();
            if let Err(error) = result {
                crate::native_log::error!(
                    "[Mods] Failed to load/pack image {} for mod {}: {error}",
                    path.display(),
                    loaded.name
                );
            }
        }
        log::debug!("Total sprites: {total_sprites}");
        let mut base_environment = HashSet::new();
        if !self.packed_atlas && !self.base_generated {
            let before: HashSet<_> = self.regions.entries.borrow().keys().cloned().collect();
            self.prepare_base_unit_images(&units.unit_types)?;
            self.prepare_content_icons(world, &units.status_effects)?;
            // This call is the standalone equivalent of the original build-time
            // base atlas generator; no mod sprite has been overlaid yet.
            for missing in self.prepare_blocks_phase(world, assets, Some(&mut base_environment))? {
                crate::native_log::warn!("[Icons] {missing}");
            }
            let mut generated: Vec<_> = self
                .regions
                .entries
                .borrow()
                .keys()
                .filter(|name| !before.contains(*name))
                .cloned()
                .collect();
            generated.sort();
            self.regions.order.borrow_mut().extend(generated);
            self.base_generated = true;
        }
        let markers = [
            ("white", IconPage::Main),
            ("stone1", IconPage::Environment),
            ("whiteui", IconPage::Ui),
            ("rubble-1-0", IconPage::Rubble),
        ];
        let pages: Vec<_> = if self.packed_atlas {
            markers
                .iter()
                .map(|(name, page)| (self.regions.get(name).unwrap().image.clone(), *page))
                .collect()
        } else {
            Vec::new()
        };
        let mut entries: [Vec<(String, RgbaImage, PatchAtlasRegion)>; 4] =
            std::array::from_fn(|_| Vec::new());
        let mut source_pages = HashMap::new();
        for name in self.regions.order.borrow().iter() {
            let region = self.regions.get(name).unwrap();
            let page = if self.packed_atlas {
                pages
                    .iter()
                    .find(|(image, _)| *image == region.image)
                    .map_or(IconPage::Main, |(_, p)| *p)
            } else if base_environment.contains(name) {
                IconPage::Environment
            } else if region.image.to_string_lossy().starts_with("generated:")
                && (name.starts_with("scorch-")
                    || matches!(name.rsplit_once("-wreck"), Some((_, "0" | "1" | "2"))))
            {
                IconPage::Rubble
            } else if region.image.to_string_lossy().starts_with("generated:")
                && ((name.ends_with("-ui")
                    && ["block-", "unit-", "item-", "liquid-", "status-"]
                        .iter()
                        .any(|prefix| name.starts_with(prefix)))
                    || name.starts_with("team-"))
            {
                // The source tools write these generated images to ../ui/.
                IconPage::Ui
            } else {
                let path = region
                    .image
                    .to_string_lossy()
                    .replace('\\', "/")
                    .replace("sprites-raw/", "sprites/");
                icon_page(Path::new(&path))
            };
            if packers[page.index()].has(name) {
                continue;
            }
            let image = if let Some(source) = self.source_images.get(name) {
                source.clone()
            } else {
                if !source_pages.contains_key(&region.image) {
                    source_pages.insert(region.image.clone(), load_image(&region.image)?);
                }
                let source = &source_pages[&region.image];
                source.crop(
                    (region.uv[0].min(region.uv[2]) * source.width as f32).round() as i32,
                    (region.uv[1].min(region.uv[3]) * source.height as f32).round() as i32,
                    region.width as u32,
                    region.height as u32,
                )
            };
            let metadata = PatchAtlasRegion {
                name: name.clone(),
                x: 0,
                y: 0,
                width: image.width,
                height: image.height,
                original: [image.width, image.height],
                offset: [0, 0],
                splits: region.splits.map(|v| v.map(|x| x as i32)),
                pads: region.pads.map(|v| v.map(|x| x as i32)),
            };
            entries[page.index()].push((name.clone(), image, metadata));
        }
        for (packer, entries) in packers.iter_mut().zip(&mut entries) {
            entries.sort_by_key(|(_, image, _)| std::cmp::Reverse(image.width.max(image.height)));
            for (name, image, metadata) in entries.drain(..) {
                packer
                    .pack_region(
                        name,
                        image,
                        metadata.splits,
                        metadata.pads,
                        metadata.original,
                        metadata.offset,
                    )
                    .map_err(io::Error::other)?;
            }
        }
        // ContentLoader's ordinal order is Item, Block, Liquid, Status, Unit.
        // Every content sees regions added by previous createIcons calls.
        let mut shadow = ModIconPacker {
            packers: &mut packers,
            atlas: self,
            outlined: &mut outlined,
        };
        for item in &mut world.items {
            let Some(ModOrigin::Mod { name, .. }) = &item.minfo.origin else {
                continue;
            };
            let pregenerated = enabled
                .iter()
                .find(|m| m.name == *name)
                .unwrap()
                .meta
                .pregenerated;
            item.load_icon(&shadow);
            if item.generate_icons && !pregenerated {
                create_item_icons(item, &mut shadow)?;
            }
        }
        for index in 0..world.blocks.len() {
            let Some(ModOrigin::Mod { name, .. }) = &world.blocks[index].minfo.origin else {
                continue;
            };
            let pregenerated = enabled
                .iter()
                .find(|m| m.name == *name)
                .unwrap()
                .meta
                .pregenerated;
            let reference = world.blocks.current_ref(index as mindustry::ContentId);
            mindustry::world::Block::load_block_regions(world, &reference, &shadow)?;
            world.blocks[index].load_icon(&shadow);
            if world.blocks[index].generate_icons && !pregenerated {
                create_block_icons(world, &reference, &mut shadow, linear)?;
            }
        }
        for liquid in &mut world.liquids {
            if matches!(&liquid.minfo.origin, Some(ModOrigin::Mod { .. })) {
                liquid.load_icon(&shadow);
            }
        }
        for status in &mut units.status_effects {
            let Some(ModOrigin::Mod { name, .. }) = &status.minfo.origin else {
                continue;
            };
            let pregenerated = enabled
                .iter()
                .find(|m| m.name == *name)
                .unwrap()
                .meta
                .pregenerated;
            status.load_icon(&shadow);
            if status.generate_icons && !pregenerated {
                create_status_icons(status, &mut shadow, linear)?;
            }
        }
        for unit in units.unit_types.values_mut() {
            let Some(ModOrigin::Mod { name, .. }) = &unit.minfo.origin else {
                continue;
            };
            let pregenerated = enabled
                .iter()
                .find(|m| m.name == *name)
                .unwrap()
                .meta
                .pregenerated;
            let unit = std::sync::Arc::get_mut(unit)
                .expect("Content assets loaded before sharing unit definitions");
            unit.load_regions(&shadow, linear);
            unit.load_icon(&shadow);
            if unit.generate_icons && !pregenerated {
                mindustry::graphics::unit_icons::create_icons(unit, &mut shadow, linear)?;
            }
        }
        let pages = packers.each_ref().map(|packer| packer.pages().collect());
        print_stats(&pages);
        // Core.atlas.getPixmap keeps its published coordinates even if a
        // listener subsequently adds another region with the same name.
        let mut regions = HashMap::new();
        for (kind, pages) in pages.iter().enumerate() {
            for (page, (_, rects)) in pages.iter().enumerate() {
                for rect in rects {
                    regions.insert(rect.name.clone(), packed_region(kind, page, rect));
                }
            }
        }
        self.publish_mod_pages(pages.into_iter().flatten().collect(), scales, linear)?;
        let mut published = PublishedPacker {
            packer: ModIconPacker {
                packers: &mut packers,
                atlas: self,
                outlined: &mut outlined,
            },
            regions,
        };
        mods.java_atlas_packed(&mut published.packer)?;
        fire(logic, AtlasPackEvent { multi_packer: &mut published })?;
        log::debug!(
            "Total time to pack and generate sprites: {}ms",
            start.elapsed().as_millis()
        );
        Ok(())
    }

    fn publish_mod_pages(
        &mut self,
        pages: Vec<PackedPage<'_>>,
        scales: HashMap<String, f32>,
        linear: bool,
    ) -> Result<(), Box<dyn Error>> {
        let old_paths: HashSet<_> = self
            .regions.order.borrow()
            .iter()
            .map(|name| self.regions.get(name).unwrap().image.clone())
            .collect();
        for name in self.regions.order.borrow_mut().drain(..) {
            self.regions.remove(&name);
            self.source_images.remove(&name);
        }
        for path in old_paths {
            #[cfg(any(target_os = "android", target_os = "ios"))]
            self.managed_pages.remove(&path);
            if let Some(texture) = self.textures.remove(&path) {
                unsafe {
                    self.gl.delete_texture(texture.id);
                }
            }
        }
        self.regions.scales.borrow_mut().clear();
        for (page_index, (page, regions)) in pages
            .into_iter()
            .filter(|(_, regions)| !regions.is_empty())
            .enumerate()
        {
            let mut texture = unsafe { upload(&self.gl, page.width, page.height, &page.pixels)? };
            texture.fixed_linear = Some(linear);
            self.filter(texture);
            let path = PathBuf::from(format!("mod-atlas://{page_index}"));
            self.textures.insert(path.clone(), texture);
            for rect in regions {
                let image = page.crop(rect.x as i32, rect.y as i32, rect.width, rect.height);
                self.source_images.insert(rect.name.clone(), image);
                self.regions.order.borrow_mut().push(rect.name.clone());
                self.regions.insert(
                    rect.name.clone(),
                    Region {
                        identity: RegionIdentity::fresh(),
                        image: path.clone(),
                        uv: [
                            rect.x as f32 / texture.width as f32,
                            rect.y as f32 / texture.height as f32,
                            (rect.x + rect.width) as f32 / texture.width as f32,
                            (rect.y + rect.height) as f32 / texture.height as f32,
                        ],
                        width: rect.width as f32,
                        height: rect.height as f32,
                        original: rect.original.map(|v| v as f32),
                        offset: [
                            rect.offset[0] as f32,
                            rect.original[1] as f32 - rect.height as f32 - rect.offset[1] as f32,
                        ],
                        splits: rect.splits.map(|v| v.map(|x| x as f32)),
                        pads: rect.splits.and(rect.pads).map(|v| v.map(|x| x as f32)),
                        raw_nine: false,
                    },
                );
            }
            #[cfg(any(target_os = "android", target_os = "ios"))]
            self.managed_pages.insert(path, page.clone());
        }
        for (name, scale) in scales {
            let resolved = if self.regions.contains_key(&name) {
                name
            } else {
                "error".to_owned()
            };
            self.regions.scales.borrow_mut().insert(resolved, scale);
        }
        self.regions.publish_error("error");
        Ok(())
    }

    /// Original loadSync visits every mod, including disabled entries.
    pub fn load_mod_icons(&mut self, mods: &Mods) -> Result<(), Box<dyn Error>> {
        for loaded in &mods.mods {
            self.load_mod_icon(loaded);
        }
        Ok(())
    }

    pub fn load_mod_icon(&mut self, loaded: &mindustry::modding::LoadedMod) {
        let icon = loaded.root.join("icon.png");
        let path = if icon.exists() {
            icon
        } else {
            loaded.root.join("preview.png")
        };
        if !path.exists() {
            return;
        }
        let result = load_image(&path).and_then(|image| {
            self.register_linear_rgba(
                &format!("mod-icon:{}", loaded.name),
                image.width,
                image.height,
                &image.pixels,
            )
        });
        if let Err(error) = result {
            crate::native_log::error!(
                "[Mods] Failed to load icon for mod '{}': {error}",
                loaded.name
            );
        }
    }
}
