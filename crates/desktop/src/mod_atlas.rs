// Source: core/src/mindustry/mod/Mods.java (loadAsync, packSprites, loadSync)
// Source: core/src/mindustry/graphics/MultiPacker.java
// Source: Arc/arc-core/src/arc/graphics/g2d/PixmapRegion.java
// Source: Arc/arc-core/src/arc/graphics/Pixmaps.java (bleed(Pixmap,int))
use super::*;
use crate::asset_runtime::PatchPacker;
use mindustry::{
    arc::graphics::PixmapRegion,
    ctype::ModOrigin,
    graphics::{Pal, unit_icons::RgbaImage},
    modding::{LoadedMod, Mods},
};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
};

pub(crate) use mindustry::graphics::multi_packer::PageType as IconPage;
use mindustry::graphics::multi_packer::{MultiPacker, MultiPackerRef};

fn icon_page_from_path(path: &Path) -> IconPage {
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

struct Shadow<'a> {
    packers: &'a [PatchPacker; 4],
    atlas: &'a Renderer,
}
impl RegionSource for Shadow<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        for packer in self.packers {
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

/// Runtime createIcons reads pixels and publishes generated images through the
/// active MultiPacker owner. Mods packs into its original atlas pages; editor
/// DataManager saves ImageAssets and later reloads its existing patch atlas.
pub(crate) trait ContentIconPacker: RegionSource {
    fn pixels(&mut self, name: &str) -> Result<RgbaImage, Box<dyn Error>>;
    fn add(
        &mut self,
        page: IconPage,
        name: String,
        image: RgbaImage,
    ) -> Result<(), Box<dyn Error>>;
}

struct ModIconPacker<'a> {
    packers: &'a mut [PatchPacker; 4],
    atlas: &'a Renderer,
}
impl RegionSource for ModIconPacker<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        Shadow { packers: self.packers, atlas: self.atlas }.region(name)
    }
    fn has_region(&self, name: &str) -> bool {
        Shadow { packers: self.packers, atlas: self.atlas }.has_region(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.atlas.is_found(region)
    }
}
impl ContentIconPacker for ModIconPacker<'_> {
    fn pixels(&mut self, name: &str) -> Result<RgbaImage, Box<dyn Error>> {
        // Original Mods' shadow atlas uses the packed error region when the
        // requested name has no packed pixmap. This belongs to the Mods owner,
        // not to the shared createIcons algorithm or the DataManager saver.
        let (page, rect) = self.packers.iter().find_map(|p| p.get_region(name))
            .or_else(|| self.packers.iter().find_map(|p| p.get_region("error")))
            .unwrap();
        Ok(PixmapRegion::with_bounds(
            page,
            rect.x as i32,
            rect.y as i32,
            rect.width,
            rect.height,
        )
        .crop())
    }
    fn add(
        &mut self,
        page: IconPage,
        name: String,
        image: RgbaImage,
    ) -> Result<(), Box<dyn Error>> {
        self.packers[page.index()].pack(name, image).map_err(io::Error::other)?;
        Ok(())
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
    if let Some(definition) = world.environment.definitions.get(&reference.object_id()) {
        if let mindustry::world::blocks::environment::EnvironmentBlock::ShallowLiquid(shallow) = &*definition.borrow() {
            return crate::floor_icons::create_shallow_icons(world, block, shallow, packer);
        }
    }
    if block.kind == mindustry::world::BlockKind::OreBlock {
        return crate::floor_icons::create_ore_icons(block, packer);
    }
    if !block.synthetic() {
        let pixels = packer.pixels(&block.full_icon.as_ref().unwrap().name)?;
        world.resolve_block_mut(reference).map_color = Color::rgba8888(u32::from_be_bytes(
            pixels.get_raw(pixels.width / 2, pixels.height / 2),
        ));
    }
    let block = world.resolve_block(reference);
    let team_region = packer.region(&format!("{}-team", block.name));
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
                        image.set_raw(x, y, match index {
                            Some(index) => (team.palettei[index] as u32).to_be_bytes(),
                            None => color,
                        });
                    }
                }
                if linear { image.bleed(); }
                packer.add(IconPage::Main, name, image)?;
            }
        }
    }
    let icons = mindustry::graphics::BlockRenderer::generated_icons(world, reference, packer);
    let mut last = None;
    if block.outline_icon {
        let index = if block.outlined_icon >= 0 {
            (block.outlined_icon as usize).min(icons.len() - 1)
        } else {
            icons.len() - 1
        };
        let region = &icons[index];
        if packer.is_found(region) {
            let mut image = packer.pixels(&region.name)?
                .outline_region(block.outline_color, block.outline_radius, 0);
            if linear { image.bleed(); }
            last = Some(image.clone());
            packer.add(IconPage::Main, region.name.clone(), image)?;
        }
    }
    let outlines = mindustry::graphics::BlockRenderer::outline_regions(world, reference, packer);
    for region in outlines {
        if packer.is_found(&region) {
            let mut image = packer.pixels(&region.name)?
                .outline_region(block.outline_color, block.outline_radius, 0);
            if linear { image.bleed(); }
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
    // Floor.createIcons runs after Block.createIcons, while packed pixels live.
    if let Some(floor) = world.floor(reference) {
        let edge_name = format!("{}-edge", block.name);
        if floor.blend_group == *reference && !packer.has_region(&edge_name) {
            let image = packer.pixels(&icons[0].name)?;
            let custom_stencil = format!("{}-edge-stencil", block.name);
            let stencil_name = if packer.has_region(&custom_stencil) {
                custom_stencil.as_str()
            } else {
                "edge-stencil"
            };
            let stencil = packer.region(stencil_name);
            let edge = packer.pixels(&stencil.name)?;
            let pixels = mindustry::graphics::floor_renderer::FloorRenderer::create_edge_pixels(
                &image.pixels, image.width, image.height,
                &edge.pixels, edge.width, edge.height,
            );
            packer.add(IconPage::Environment, edge_name, RgbaImage {
                width: edge.width, height: edge.height, pixels,
            })?;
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

/// StatusEffect.createIcons; the owner maintains MultiPacker.registerOutlined's
/// single-pass name set before invoking this for an already-found status icon.
pub(crate) fn create_status_icons(
    status: &mindustry::type_::StatusEffect,
    packer: &mut impl ContentIconPacker,
    linear: bool,
) -> Result<(), Box<dyn Error>> {
    if status.outline {
        let icon = status.ui_icon.as_ref().unwrap();
        if packer.is_found(icon) {
            let mut image = packer.pixels(&icon.name)?.outline_region(Pal::GRAY, 3, 0);
            if linear { image.bleed(); }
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
        world: &mut mindustry::core::World,
        units: &mut mindustry::entities::UnitWorld,
        linear: bool,
    ) -> Result<Option<MultiPackerRef>, Box<dyn Error>> {
        let enabled = mods.ordered_mods();
        if enabled.is_empty() {
            return Ok(None);
        }
        let max = unsafe { self.gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) } as u32;
        let owner = MultiPackerRef::new(MultiPacker::new(max));
        let mut receiver = owner.borrow_mut();
        let (packers, outlined) = receiver.parts_mut();
        let mut scales = HashMap::new();
        let mut tasks = 0;
        for loaded in &enabled {
            for (directory, prefix) in [("sprites", true), ("sprites-override", false)] {
                let mut files = Vec::new();
                png_files(&loaded.root.join(directory), &mut files)?;
                for path in files {
                    let base = path.file_stem().unwrap().to_str().unwrap();
                    if base.is_empty() {
                        continue;
                    }
                    let region = base.split('.').next().unwrap();
                    if !prefix && !self.regions.contains_key(region) {
                        eprintln!(
                            "[Mods] Sprite '{region}' in mod '{}' attempts to override a non-existent sprite.",
                            loaded.name
                        );
                    }
                    tasks += 1;
                    let result = (|| -> Result<(), Box<dyn Error>> {
                        let mut image = load_image(&path)?;
                        if linear && !loaded.meta.pregenerated {
                            bleed(&mut image, 2);
                        }
                        let categorized = base.split_once('-').is_some_and(|(_, tail)| {
                            tail.starts_with(&format!("{}-", loaded.name))
                        });
                        let full = if prefix && !categorized {
                            format!("{}-{base}", loaded.name)
                        } else {
                            base.to_owned()
                        };
                        packers[icon_page_from_path(&path).index()]
                            .pack(full.clone(), image)
                            .map_err(io::Error::other)?;
                        if loaded.meta.texturescale != 1.0 {
                            scales.insert(full, loaded.meta.texturescale);
                        }
                        Ok(())
                    })();
                    // Original Mods logs each failed PNG/fit independently and
                    // continues the remaining original task sequence.
                    if let Err(error) = result {
                        eprintln!(
                            "[Mods] Failed to load/pack image {} for mod {}: {error}",
                            path.display(),
                            loaded.name
                        );
                    }
                }
            }
        }
        if tasks == 0 {
            return Ok(None);
        }
        if !self.packed_atlas && !self.base_generated {
            let before: HashSet<_> = self.regions.keys().cloned().collect();
            self.prepare_units(&mut units.unit_types)?;
            self.prepare_content_icons(world, &units.status_effects)?;
            // ImagePacker loads content before generating base atlas outlines.
            mindustry::world::blocks::defense::runtime::DefenseRuntime::load_drawers(world, self);
            // This call is the standalone equivalent of the original build-time
            // base atlas generator; no mod sprite has been overlaid yet.
            for missing in self.prepare_base_blocks(world, assets)? {
                eprintln!("[Icons] {missing}");
            }
            let mut generated: Vec<_> = self
                .regions
                .keys()
                .filter(|name| !before.contains(*name))
                .cloned()
                .collect();
            generated.sort();
            self.atlas_order.extend(generated);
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
                .map(|(name, page)| (self.regions[*name].image.clone(), *page))
                .collect()
        } else {
            Vec::new()
        };
        let mut entries: [Vec<(String, RgbaImage, PatchAtlasRegion)>; 4] =
            std::array::from_fn(|_| Vec::new());
        let mut source_pages = HashMap::new();
        let mut environment_images = HashSet::new();
        for block in world.blocks.active().filter(|block| block.is_floor()) {
            environment_images.insert(format!("{}-edge", block.name));
            if block.kind == mindustry::world::BlockKind::OreBlock || matches!(
                world.environment.definitions.get(&block.object_id()).map(|owner| owner.borrow()).as_deref(),
                Some(mindustry::world::blocks::environment::EnvironmentBlock::ShallowLiquid(_))
            ) {
                for i in 1..=block.variants {
                    environment_images.insert(format!("{}{i}", block.name));
                }
            }
        }
        for name in &self.atlas_order {
            let region = &self.regions[name];
            let page = if self.packed_atlas {
                pages
                    .iter()
                    .find(|(image, _)| *image == region.image)
                    .map_or(IconPage::Main, |(_, p)| *p)
            } else if region.image.to_string_lossy().starts_with("generated:")
                && environment_images.contains(name)
            {
                IconPage::Environment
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
                icon_page_from_path(Path::new(&path))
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
        // Mods.loadAsync disposes the old atlas before createIcons. Packed
        // pages now own their pixels; the decoded source-page cache is done.
        drop(source_pages);
        // Supported data constructors execute their actual createIcons overrides.
        for reference in world.items.snapshot_membership() {
            let item = world.items.resolve_mut(&reference);
            let Some(ModOrigin::Mod { name, .. }) = &item.minfo.origin else {
                continue;
            };
            let pregenerated = enabled
                .iter()
                .find(|m| m.name == *name)
                .unwrap()
                .meta
                .pregenerated;
            item.load_icon(&Shadow {
                packers: &*packers,
                atlas: self,
            });
            if item.generate_icons && !pregenerated {
                create_item_icons(item, &mut ModIconPacker { packers: &mut *packers, atlas: self })?;
            }
        }
        // ContentLoader's ordinal order is Item, Block, Liquid, Status. The
        // first Block family has name-based loaded regions; load_icon mutates
        // the actual canonical content, while BlockRenderer resolves those
        // same source layer requests against this temporary shadow atlas.
        // Mods.loadSync loads each block before its createIcons override.
        mindustry::world::blocks::defense::runtime::DefenseRuntime::load_drawers(
            world, &Shadow { packers: &*packers, atlas: self },
        );
        for index in 0..world.blocks.len() {
            let Some(ModOrigin::Mod { name, .. }) = &world.blocks[index].minfo.origin else {
                continue;
            };
            let pregenerated = enabled.iter().find(|m| m.name == *name).unwrap().meta.pregenerated;
            let reference = world.blocks.current_ref(index as mindustry::ContentId);
            let shadow = Shadow { packers: &*packers, atlas: self };
            mindustry::world::blocks::distribution::runtime::LogisticsRuntime::load_power_drawer(
                world, &reference, &shadow,
            );
            if world.blocks[index].is_floor() {
                world.environment.load_floor(&mut world.blocks[index], &shadow);
            } else {
                world.environment.load_tiled_wall(&world.blocks[index], &shadow);
            }
            world.blocks[index].load_icon(&shadow);
            mindustry::world::blocks::production::ProductionRuntime::load_block(world, &reference, &shadow);
            if world.blocks[index].generate_icons && !pregenerated {
                create_block_icons(
                    world,
                    &reference,
                    &mut ModIconPacker { packers: &mut *packers, atlas: self },
                    linear,
                )?;
            }
        }
        for reference in world.liquids.snapshot_membership() {
            let liquid = world.liquids.resolve_mut(&reference);
            if matches!(&liquid.minfo.origin, Some(ModOrigin::Mod { .. })) {
                liquid.load_icon(&Shadow {
                    packers: &*packers,
                    atlas: self,
                });
            }
        }
        for reference in units.status_effects.snapshot_membership() {
            let status = units.status_effects.resolve_mut(&reference);
            let Some(ModOrigin::Mod { name, .. }) = &status.minfo.origin else {
                continue;
            };
            let pregenerated = enabled
                .iter()
                .find(|m| m.name == *name)
                .unwrap()
                .meta
                .pregenerated;
            status.load_icon(&Shadow {
                packers: &*packers,
                atlas: self,
            });
            if status.generate_icons && !pregenerated && status.outline {
                let icon = status.ui_icon.as_ref().unwrap();
                if self.is_found(icon) && outlined.insert(icon.name.clone()) {
                    create_status_icons(
                        status,
                        &mut ModIconPacker { packers: &mut *packers, atlas: self },
                        linear,
                    )?;
                }
            }
        }
        // ContentType order places Unit after Item, Block, Liquid and Status.
        // UnitType.createIcons reads the actual packed mod/base pixels here,
        // before MultiPacker publishes and disposes these pages.
        let mod_unit_membership = units.unit_types.snapshot_membership();
        for reference in mod_unit_membership.values() {
            let unit = units.unit_types.resolve_mut(reference);
            let Some(ModOrigin::Mod { name, .. }) = unit.minfo.origin.clone() else {
                continue;
            };
            let pregenerated = enabled
                .iter()
                .find(|loaded| loaded.name == name)
                .unwrap()
                .meta
                .pregenerated;
            let shadow = Shadow { packers: &*packers, atlas: self };
            unit.load_icon(&shadow);
            unit.load_regions(&shadow, linear);
            if unit.generate_icons && !pregenerated {
                let parts = mindustry::graphics::unit_icons::IconParts::from_unit(unit);
                let sources = std::cell::RefCell::new(ModIconPacker {
                    packers: &mut *packers,
                    atlas: self,
                });
                let icons = mindustry::graphics::unit_icons::create_icons(
                    unit,
                    |region| sources.borrow_mut().pixels(region).unwrap(),
                    |region| sources.borrow().has_region(region),
                    &parts,
                    linear,
                    mindustry::graphics::unit_icons::IconSource::Mod(&name),
                    outlined,
                );
                drop(sources);
                let ui_icon = unit.unlockable.ui_icon_name();
                let full_icon = format!("unit-{}-full", unit.name);
                for (region, image) in icons {
                    if (region == ui_icon || region == full_icon)
                        && packers.iter().any(|packer| packer.has(&region))
                    {
                        continue;
                    }
                    let page = if region == ui_icon { IconPage::Ui } else { IconPage::Main };
                    packers[page.index()].pack(region, image).map_err(io::Error::other)?;
                }
            }
        }
        world.team_entries.for_each_active_mut(|entry| {
            if matches!(&entry.minfo.origin, Some(ModOrigin::Mod { .. })) {
                entry.load_icon(&Shadow { packers: &*packers, atlas: self });
            }
        });
        self.publish_mod_pages(packers, scales, linear)?;
        // Mods fires AtlasPackEvent with this receiver after flush, then disposes
        // non-UI pages. The caller owns that synchronous application dispatch.
        drop(receiver);
        Ok(Some(owner))
    }

    fn publish_mod_pages(
        &mut self,
        packers: &[PatchPacker; 4],
        scales: HashMap<String, f32>,
        linear: bool,
    ) -> Result<(), Box<dyn Error>> {
        let old_paths: HashSet<_> = self
            .atlas_order
            .iter()
            .map(|name| self.regions[name].image.clone())
            .collect();
        for name in self.atlas_order.drain(..) {
            self.regions.remove(&name);
            self.source_images.remove(&name);
        }
        for path in old_paths {
            if let Some(texture) = self.textures.remove(&path) {
                unsafe {
                    texture.dispose();
                }
            }
        }
        self.mod_region_scales.clear();
        self.mod_pixmap_lifetimes.clear();
        for (page_index, (kind, page_image, regions)) in packers.iter().enumerate()
            .flat_map(|(kind, packer)| packer.pages().map(move |(image, regions)| (kind, image, regions)))
            .enumerate()
        {
            let mut texture = unsafe {
                upload(
                    &self.gl,
                    page_image.width,
                    page_image.height,
                    &page_image.pixels,
                )?
            };
            texture.fixed_linear = Some(linear);
            self.filter(&texture);
            let path = PathBuf::from(format!("mod-atlas://{page_index}"));
            self.textures.insert(path.clone(), texture.clone());
            for rect in regions {
                let identity = RegionIdentity::fresh();
                if kind != IconPage::Ui.index() {
                    self.mod_pixmap_lifetimes.insert(identity, ModPixmapLifetime::Retained);
                }
                let image = page_image.crop(rect.x as i32, rect.y as i32, rect.width, rect.height);
                self.source_images.insert(rect.name.clone(), image);
                self.atlas_order.push(rect.name.clone());
                self.regions.insert(
                    rect.name.clone(),
                    Region {
                        identity,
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
        }
        for (name, scale) in scales {
            let resolved = if self.regions.contains_key(&name) {
                name
            } else {
                "error".to_owned()
            };
            self.mod_region_scales.insert(resolved, scale);
        }
        self.error_region = Some(("error".into(), self.regions["error"].clone()));
        Ok(())
    }

    /// Original loadSync visits every mod, including disabled entries.
    pub fn load_mod_icons(&mut self, mods: &Mods) -> Result<(), Box<dyn Error>> {
        for loaded in &mods.mods {
            self.load_mod_icon(loaded);
        }
        Ok(())
    }

    pub(crate) fn load_mod_icon(&mut self, loaded: &LoadedMod) {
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
            eprintln!("[Mods] Failed to load icon for mod '{}': {error}", loaded.name);
        }
    }
}
