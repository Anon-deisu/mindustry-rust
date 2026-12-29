// Source: core/src/mindustry/type/UnitType.java
// Source: core/src/mindustry/ctype/UnlockableContent.java
// Source: tools/src/mindustry/tools/Generators.java
// Source: tools/src/mindustry/tools/ImagePacker.java
// Source: Arc/arc-core/src/arc/graphics/Pixmap.java
// Source: Arc/arc-core/src/arc/graphics/Pixmaps.java
//! Original RGBA icon composition and the two distinct Arc outline algorithms.
//! `generate` is the vanilla pack-time path; `create_icons` is UnitType's runtime path.
//! DrawPart regions and under-weapon flags come from the canonical UnitType/Weapon part graphs.
//! The three rubble-page wrecks are cut from the final, weapon-composited image.

use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand, Vec2},
        structs::JavaHash,
        util::noise::{Noise, Ridged, VoronoiNoise},
    },
    ctype::ModOrigin,
    entities::part::{DrawPart, PartKind},
    graphics::{
        TextureRegion,
        multi_packer::{ContentIconPacker, IconPage},
    },
    type_::{UnitType, Weapon, unit_type::UnitEntityKind},
};
use std::{collections::HashSet, error::Error};

/// Byte order and row order match Arc Pixmap: RGBA8888, top-left first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }
    pub fn get_raw(&self, x: u32, y: u32) -> [u8; 4] {
        let start = ((x + y * self.width) * 4) as usize;
        self.pixels[start..start + 4].try_into().unwrap()
    }
    pub fn get(&self, x: i32, y: i32) -> [u8; 4] {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            [0; 4]
        } else {
            self.get_raw(x as u32, y as u32)
        }
    }
    pub fn set_raw(&mut self, x: u32, y: u32, color: [u8; 4]) {
        let start = ((x + y * self.width) * 4) as usize;
        self.pixels[start..start + 4].copy_from_slice(&color);
    }
    pub fn flip_x(&self) -> Self {
        let mut result = Self::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                result.set_raw(x, y, self.get_raw(self.width - 1 - x, y));
            }
        }
        result
    }
    /// Same-size Pixmap.draw, including Java's integer source-over blend rounding.
    pub fn draw(&mut self, source: &Self, x: i32, y: i32, blending: bool) {
        self.draw_region(
            source,
            0,
            0,
            source.width as i32,
            source.height as i32,
            x,
            y,
            blending,
        );
    }
    pub fn draw_region(
        &mut self,
        source: &Self,
        sx: i32,
        sy: i32,
        width: i32,
        height: i32,
        dx: i32,
        dy: i32,
        blending: bool,
    ) {
        for row in 0..height {
            let from_y = sy + row;
            let to_y = dy + row;
            if from_y < 0 || to_y < 0 {
                continue;
            }
            if from_y >= source.height as i32 || to_y >= self.height as i32 {
                break;
            }
            for column in 0..width {
                let from_x = sx + column;
                let to_x = dx + column;
                if from_x < 0 || to_x < 0 {
                    continue;
                }
                if from_x >= source.width as i32 || to_x >= self.width as i32 {
                    break;
                }
                let color = source.get_raw(from_x as u32, from_y as u32);
                let color = if blending {
                    blend(color, self.get_raw(to_x as u32, to_y as u32))
                } else {
                    color
                };
                self.set_raw(to_x as u32, to_y as u32, color);
            }
        }
    }
    pub fn draw_center(&mut self, source: &Self) {
        self.draw(
            source,
            self.width as i32 / 2 - source.width as i32 / 2,
            self.height as i32 / 2 - source.height as i32 / 2,
            true,
        );
    }
    /// ImagePacker.drawScaledFit uses Arc's bilinear sampler, including its rounded
    /// source-neighbor stride when shrinking, rather than a library image filter.
    pub fn draw_scaled_fit(&mut self, source: &Self) {
        let scale = (self.width as f32 / source.width as f32)
            .min(self.height as f32 / source.height as f32);
        let width = (source.width as f32 * scale) as i32;
        let height = (source.height as f32 * scale) as i32;
        let dx = self.width as i32 / 2 - width / 2;
        let dy = self.height as i32 / 2 - height / 2;
        self.draw_scaled(source, dx, dy, width, height);
    }
    /// Arc Pixmap.draw's bilinear sampler shared by fitted unit and square block icons.
    pub fn draw_scaled(&mut self, source: &Self, dx: i32, dy: i32, width: i32, height: i32) {
        if width == 0 || height == 0 {
            return;
        }
        if width == source.width as i32 && height == source.height as i32 {
            self.draw(source, dx, dy, true);
            return;
        }
        let x_ratio = (source.width as f32 - 1.0) / width as f32;
        let y_ratio = (source.height as f32 - 1.0) / height as f32;
        let stride_x = ((x_ratio + 0.5).floor() as u32).max(1);
        let stride_y = ((y_ratio + 0.5).floor() as u32).max(1);
        for row in 0..height {
            let sy = (row as f32 * y_ratio) as u32;
            let y_diff = y_ratio * row as f32 - sy as f32;
            for column in 0..width {
                let sx = (column as f32 * x_ratio) as u32;
                let x_diff = x_ratio * column as f32 - sx as f32;
                let first = source.get_raw(sx, sy);
                let second = if sx + stride_x < source.width {
                    source.get_raw(sx + stride_x, sy)
                } else {
                    first
                };
                let third = if sy + stride_y < source.height {
                    source.get_raw(sx, sy + stride_y)
                } else {
                    first
                };
                let fourth = if sx + stride_x < source.width && sy + stride_y < source.height {
                    source.get_raw(sx + stride_x, sy + stride_y)
                } else {
                    first
                };
                let weights = [
                    (1.0 - x_diff) * (1.0 - y_diff),
                    x_diff * (1.0 - y_diff),
                    (1.0 - x_diff) * y_diff,
                    x_diff * y_diff,
                ];
                let mut color = [0; 4];
                for channel in 0..4 {
                    color[channel] = (first[channel] as f32 * weights[0]
                        + second[channel] as f32 * weights[1]
                        + third[channel] as f32 * weights[2]
                        + fourth[channel] as f32 * weights[3])
                        as u8;
                }
                let x = (dx + column) as u32;
                let y = (dy + row) as u32;
                self.set_raw(x, y, blend(color, self.get_raw(x, y)));
            }
        }
    }
    pub fn crop(&self, x: i32, y: i32, width: u32, height: u32) -> Self {
        let mut result = Self::new(width, height);
        result.draw_region(self, x, y, width as i32, height as i32, 0, 0, false);
        result
    }
    /// Pixmap.outline: only fully transparent source pixels are replaced.
    pub fn outline(&self, color: Color, radius: i32) -> Self {
        let mut output = self.clone();
        let color = rgba(color);
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                if self.get_raw(x as u32, y as u32)[3] != 0 {
                    continue;
                }
                'radius: for dx in -radius..=radius {
                    for dy in -radius..=radius {
                        if dx * dx + dy * dy <= radius * radius && self.get(x + dx, y + dy)[3] != 0
                        {
                            output.set_raw(x as u32, y as u32, color);
                            break 'radius;
                        }
                    }
                }
            }
        }
        output
    }
    /// Pixmaps.outline(PixmapRegion): any alpha below 255 is replaced, not just empty pixels.
    pub fn outline_region(&self, color: Color, radius: i32, padding: u32) -> Self {
        let mut output = Self::new(self.width + padding * 2, self.height + padding * 2);
        output.draw(self, padding as i32, padding as i32, false);
        let color = rgba(color);
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                if self.get_raw(x as u32, y as u32)[3] == 255 {
                    continue;
                }
                'radius: for dx in -radius..=radius {
                    for dy in -radius..=radius {
                        if dx * dx + dy * dy <= radius * radius && self.get(x + dx, y + dy)[3] != 0
                        {
                            output.set_raw(x as u32 + padding, y as u32 + padding, color);
                            break 'radius;
                        }
                    }
                }
            }
        }
        output
    }
    /// Pixmaps.bleed: one pass over eight neighbors, retaining zero alpha.
    pub fn bleed(&mut self) {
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
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                if self.get_raw(x as u32, y as u32)[3] != 0 {
                    continue;
                }
                let mut sum = [0_u32; 3];
                let mut count = 0;
                for (dx, dy) in OFFSETS {
                    let pixel = self.get(x + dx, y + dy);
                    if pixel[3] != 0 {
                        for index in 0..3 {
                            sum[index] += pixel[index] as u32;
                        }
                        count += 1;
                    }
                }
                if count > 0 {
                    self.set_raw(
                        x as u32,
                        y as u32,
                        [
                            (sum[0] / count) as u8,
                            (sum[1] / count) as u8,
                            (sum[2] / count) as u8,
                            0,
                        ],
                    );
                }
            }
        }
    }
    fn recolor_cell(&mut self) {
        for pixel in self.pixels.chunks_exact_mut(4) {
            let result = match pixel {
                [255, 255, 255, 255] => [255, 166, 100, 255],
                [220, 198, 198, 255] | [220, 197, 197, 255] => [208, 107, 83, 255],
                _ => [0; 4],
            };
            pixel.copy_from_slice(&result);
        }
    }
}

fn rgba(color: Color) -> [u8; 4] {
    color.rgba().to_be_bytes()
}

pub fn blend(source: [u8; 4], destination: [u8; 4]) -> [u8; 4] {
    let source_alpha = source[3] as u32;
    if source_alpha == 0 {
        return destination;
    }
    let mut destination_alpha = destination[3] as u32;
    if destination_alpha == 0 {
        return source;
    }
    destination_alpha -= destination_alpha * source_alpha / 255;
    let alpha = destination_alpha + source_alpha;
    let mut result = [0; 4];
    for channel in 0..3 {
        result[channel] = ((destination[channel] as u32 * destination_alpha
            + source[channel] as u32 * source_alpha)
            / alpha) as u8;
    }
    result[3] = alpha as u8;
    result
}

/// Resolved RegionPart/Weapon.parts inputs consumed by the source algorithms.
#[derive(Clone, Debug, Default)]
pub struct IconParts {
    pub regions_to_outline: Vec<String>,
    pub replace_outline_regions: Vec<String>,
    pub weapons_with_under_parts: HashSet<String>,
}

impl IconParts {
    /// UnitType.getRegionsToOutline and Generators' recursive replaceOutline traversal.
    /// Loading local part clones preserves the original unit definitions and resolves suffixes
    /// even when the desktop prepares its pixmaps before calling UnitType.load_regions.
    pub fn from_unit(unit: &UnitType) -> Self {
        let mut result = Self::default();
        for weapon in &unit.weapons {
            if weapon.parts.iter().any(|part| part.under) {
                result.weapons_with_under_parts.insert(weapon.name.clone());
            }
            for part in &weapon.parts {
                let mut part = part.clone();
                part.turret_shading = false;
                part.load(&weapon.name);
                collect_outlines(&part, &mut result.regions_to_outline);
            }
        }
        for part in &unit.parts {
            let mut part = part.clone();
            part.load(&unit.name);
            collect_outlines(&part, &mut result.regions_to_outline);
            collect_replacements(&part, &mut result.replace_outline_regions);
        }
        result
    }
}

fn collect_outlines(part: &DrawPart, regions: &mut Vec<String>) {
    if let PartKind::Region(part) = &part.kind {
        if part.outline && part.draw_region {
            regions.extend(part.regions.iter().cloned());
        }
        for child in &part.children {
            collect_outlines(child, regions);
        }
    }
}

fn collect_replacements(part: &DrawPart, regions: &mut Vec<String>) {
    if let PartKind::Region(part) = &part.kind {
        if part.replace_outline {
            regions.extend(part.regions.iter().cloned());
        }
        for child in &part.children {
            collect_replacements(child, regions);
        }
    }
}

type Images = Vec<(String, RgbaImage)>;

/// ImagePacker.get requires a real source pixmap at each composition read.
#[derive(Clone, Debug)]
pub struct MissingUnitRegion {
    pub unit: String,
    pub region: String,
}
impl std::fmt::Display for MissingUnitRegion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Unit {} requires source icon region {}",
            self.unit, self.region
        )
    }
}
impl std::error::Error for MissingUnitRegion {}

/// CPU implementation of Generators' unit-icons body/full icon stage.
/// The canonical UnitType and Weapon DrawPart graphs are resolved automatically.
pub fn generate(
    unit: &UnitType,
    read: impl Fn(&str) -> Option<RgbaImage>,
    has: impl Fn(&str) -> bool,
) -> Result<Images, MissingUnitRegion> {
    generate_with_parts(unit, read, has, &IconParts::from_unit(unit))
}

pub fn generate_with_parts(
    unit: &UnitType,
    read: impl Fn(&str) -> Option<RgbaImage>,
    has: impl Fn(&str) -> bool,
    parts: &IconParts,
) -> Result<Images, MissingUnitRegion> {
    if unit.internal && !unit.internal_generate_sprites {
        return Ok(Vec::new());
    }
    let read = |name: &str| {
        read(name).ok_or_else(|| MissingUnitRegion {
            unit: unit.name.clone(),
            region: name.into(),
        })
    };
    let mut output = Vec::new();
    let mut save = |name: String, image: RgbaImage| {
        output.push((name, image));
    };
    let outline = |image: RgbaImage| image.outline(unit.outline_color, 3);
    for name in &parts.regions_to_outline {
        save(
            format!("{name}-outline"),
            read(name)?.outline(unit.outline_color, unit.outline_radius),
        );
    }
    for name in &parts.replace_outline_regions {
        if has(name) {
            save(name.clone(), outline(read(name)?));
        }
    }
    let weapons: Vec<_> = unit
        .weapons
        .iter()
        .filter(|weapon| has(&weapon.name))
        .collect();
    let mut outlined = HashSet::new();
    for weapon in &weapons {
        if outlined.insert(weapon.name.clone()) {
            let separate = !weapon.top || parts.weapons_with_under_parts.contains(&weapon.name);
            save(
                if separate {
                    format!("{}-outline", weapon.name)
                } else {
                    weapon.name.clone()
                },
                outline(read(&weapon.name)?),
            );
        }
    }
    if unit.constructor == UnitEntityKind::Tank {
        let tread = read(&format!("{}-treads", unit.name))?;
        for (name, image) in generate_treads(unit, &tread) {
            save(name, image);
        }
    }
    let mut extra = vec![
        format!("{}-joint", unit.name),
        format!("{}-foot", unit.name),
        region_name(
            &format!("{}-leg-base", unit.name),
            &format!("{}-leg", unit.name),
            &has,
        ),
        format!("{}-joint-base", unit.name),
    ];
    if unit.constructor == UnitEntityKind::Legs {
        extra.push(format!("{}-leg", unit.name));
    }
    if unit.constructor == UnitEntityKind::Tank {
        extra.push(format!("{}-treads", unit.name));
    }
    for name in extra {
        if has(&name) {
            save(name.clone(), outline(read(&name)?));
        }
    }

    let preview = region_name(&format!("{}-preview", unit.name), &unit.name, &has);
    let mut image = if unit.segments > 0 {
        read(&format!("{}-segment0", unit.name))?
    } else if unit.draw_body {
        outline(read(&preview)?)
    } else {
        RgbaImage::new(1, 1)
    };
    if is_crawl(unit) {
        for index in 0..unit.segments {
            let region = read(&format!("{}-segment{index}", unit.name))?;
            save(
                format!("{}-segment-outline{index}", unit.name),
                outline(region.clone()),
            );
            if index > 0 {
                image.draw_center(&region);
            }
        }
        save(unit.name.clone(), image.clone());
    }
    if unit.needs_body_outline() {
        save(format!("{}-outline", unit.name), image.clone());
    } else if unit.segments == 0 && unit.draw_body {
        save(unit.name.clone(), outline(read(&unit.name)?));
    }
    let weapon_region = |weapon: &Weapon| {
        read(&region_name(
            &format!("{}-preview", weapon.name),
            &weapon.name,
            &has,
        ))
    };
    let draw_weapon = |image: &mut RgbaImage,
                       weapon: &Weapon,
                       pixmap: RgbaImage|
     -> Result<(), MissingUnitRegion> {
        let dimensions = read(&weapon.name)?;
        let x = (weapon.x / 0.25 + image.width as f32 / 2.0 - dimensions.width as f32 / 2.0) as i32;
        let y =
            (-weapon.y / 0.25 + image.height as f32 / 2.0 - dimensions.height as f32 / 2.0) as i32;
        let pixmap = if weapon.flip_sprite {
            pixmap.flip_x()
        } else {
            pixmap
        };
        image.draw(&pixmap, x, y, true);
        Ok(())
    };
    let mut any_under = false;
    for weapon in &weapons {
        if weapon.layer_offset < 0.0 {
            draw_weapon(&mut image, weapon, outline(weapon_region(weapon)?))?;
            any_under = true;
        }
    }
    if any_under {
        image.draw(&outline(read(&preview)?), 0, 0, true);
    }
    if unit.constructor == UnitEntityKind::Tank {
        image.draw_center(&outline(read(&format!("{}-treads", unit.name))?));
        image.draw(&read(&preview)?, 0, 0, true);
    }
    if unit.constructor == UnitEntityKind::Mech {
        image.draw_center(&read(&format!("{}-base", unit.name))?);
        let leg = read(&format!("{}-leg", unit.name))?;
        image.draw_center(&leg);
        image.draw_center(&leg.flip_x());
        image.draw(&read(&preview)?, 0, 0, true);
    }
    for weapon in &weapons {
        if weapon.layer_offset >= 0.0 {
            draw_weapon(&mut image, weapon, outline(weapon_region(weapon)?))?;
        }
    }
    if unit.draw_cell {
        image.draw(&read(&preview)?, 0, 0, true);
        let mut cell = read(&region_name(
            &format!("{}-cell", unit.name),
            "power-cell",
            &has,
        ))?;
        cell.recolor_cell();
        image.draw_center(&cell);
    }
    for weapon in &weapons {
        if weapon.layer_offset < 0.0 {
            continue;
        }
        let region = weapon_region(weapon)?;
        draw_weapon(
            &mut image,
            weapon,
            if weapon.top { outline(region) } else { region },
        )?;
        let cell_name = format!("{}-cell", weapon.name);
        if has(&cell_name) {
            let mut cell = read(&cell_name)?;
            cell.recolor_cell();
            draw_weapon(&mut image, weapon, cell)?;
        }
    }
    if unit.generate_full_icon {
        save(format!("unit-{}-full", unit.name), image.clone());
    }
    for (index, wreck) in generate_wrecks(unit, &image).into_iter().enumerate() {
        save(format!("{}-wreck{index}", unit.name), wreck);
    }
    let maximum = image.width.max(image.height).min(128);
    let mut ui = RgbaImage::new(maximum, maximum);
    ui.draw_scaled_fit(&image);
    save(format!("unit-{}-ui", unit.name), ui);
    Ok(output)
}

fn generate_wrecks(unit: &UnitType, image: &RgbaImage) -> [RgbaImage; 3] {
    let mut random = Rand::new(unit.name.java_hash_code() as i64);
    let degrees = random.random_max(360.0);
    let width = image.width as f32;
    let height = image.height as f32;
    let mut offset = Vec2::new(1.0, 1.0);
    offset
        .rotate(random.random_max(360.0))
        .set_length(random.random(0.0, width.max(height) * 0.15))
        .add_xy(width / 2.0, height / 2.0);
    let mut wrecks = std::array::from_fn(|_| RgbaImage::new(image.width, image.height));
    let cells = VoronoiNoise::new(unit.id as i64, true);
    for x in 0..image.width {
        for y in 0..image.height {
            let frequency = 1.0 / (14.0 + width / 40.0);
            if cells.noise2d(x as f64, y as f64, frequency as f64) > 0.47 {
                continue;
            }
            let crack = Ridged::noise2d(
                1,
                x as f64,
                y as f64,
                3,
                0.5,
                (1.0 / (20.0 + width / 8.0)) as f64,
            ) > 0.16;
            let dst = offset.dst_xy(x as f32, y as f32);
            let noise = Noise::raw_noise((dst / (9.0 + width / 70.0)) as f64) as f32
                * (60.0 + width / 30.0);
            let angle = Angles::angle_between(offset.x, offset.y, x as f32, y as f32);
            let section = Mathf::clamp_range(
                Mathf::modulo(angle + noise + degrees, 360.0) / 360.0 * 3.0,
                0.0,
                2.0,
            ) as usize;
            let pixel = u32::from_be_bytes(image.get_raw(x, y));
            let color = Color::muli_scalar(pixel, if crack { 0.7 } else { 1.0 });
            wrecks[section].set_raw(x, y, color.to_be_bytes());
        }
    }
    wrecks
}

fn is_crawl(unit: &UnitType) -> bool {
    matches!(
        unit.constructor,
        UnitEntityKind::Crawl | UnitEntityKind::WaterCrawl
    )
}
fn region_name(preferred: &str, other: &str, has: &impl Fn(&str) -> bool) -> String {
    if has(preferred) {
        preferred.to_owned()
    } else {
        other.to_owned()
    }
}

fn generate_treads<'a>(
    unit: &'a UnitType,
    pixmap: &'a RgbaImage,
) -> impl Iterator<Item = (String, RgbaImage)> + 'a {
    unit.tread_rects.iter().enumerate().flat_map(move |(row, rect)| {
        let slice = pixmap.crop(
            (rect.x + pixmap.width as f32 / 2.0) as i32,
            (rect.y + pixmap.height as f32 / 2.0) as i32,
            1,
            rect.height as u32,
        );
        (0..unit.tread_frames).map(move |frame| {
            let mut image = RgbaImage::new(1, slice.height);
            for y in 0..slice.height as i32 {
                let mut index = y + frame;
                if index >= slice.height as i32 {
                    index = (index - slice.height as i32 + unit.tread_pull_offset)
                        .rem_euclid(slice.height as i32);
                }
                image.set_raw(0, y as u32, slice.get_raw(0, index as u32));
            }
            (format!("{}-treads{row}-{frame}", unit.name), image)
        })
    })
}

fn add_outline(
    unit: &UnitType,
    packer: &mut impl ContentIconPacker,
    region: &TextureRegion,
    target: String,
    linear: bool,
) -> Result<(), Box<dyn Error>> {
    let mut image = packer
        .pixels(&region.name)?
        .outline_region(unit.outline_color, unit.outline_radius, 0);
    if linear {
        image.bleed();
    }
    packer.add(IconPage::Main, target, image)
}

/// UnlockableContent.makeOutline. Only new "-outline" regions honor a
/// pre-existing image; named crawl segments and in-place outlines replace it.
fn make_outline(
    unit: &UnitType,
    packer: &mut impl ContentIconPacker,
    region: &TextureRegion,
    separate: bool,
    linear: bool,
) -> Result<(), Box<dyn Error>> {
    if packer.is_found(region) {
        let target = if separate {
            format!("{}-outline", region.name)
        } else {
            region.name.clone()
        };
        if (!separate || !packer.has_packed(&target)) && packer.register_outlined(&target) {
            add_outline(unit, packer, region, target, linear)?;
        }
    }
    Ok(())
}

/// UnitType.createIcons runs after UnitType.load. The caller applies Mods'
/// generateIcons/pregenerated policy; DataManager invokes this unconditionally.
pub fn create_icons(
    unit: &UnitType,
    packer: &mut impl ContentIconPacker,
    linear: bool,
) -> Result<(), Box<dyn Error>> {
    let mut parts = Vec::new();
    for part in unit.weapons.iter().flat_map(|w| &w.parts).chain(&unit.parts) {
        collect_outlines(part, &mut parts);
    }
    for name in parts {
        let region = packer.region(&name);
        let target = format!("{}-outline", region.name);
        if !packer.has_region(&target) {
            add_outline(unit, packer, &region, target, linear)?;
        }
    }
    if unit.outlines {
        let body = unit.region.as_ref().unwrap();
        make_outline(unit, packer, body, unit.always_create_outline, linear)?;
        for region in [
            &unit.joint_region,
            &unit.foot_region,
            &unit.base_joint_region,
            &unit.leg_region,
            &unit.tread_region,
        ] {
            make_outline(unit, packer, region.as_ref().unwrap(), false, linear)?;
        }
        if packer.has_region(&format!("{}-leg-base", unit.name)) {
            make_outline(unit, packer, unit.leg_base_region.as_ref().unwrap(), false, linear)?;
        }
        if is_crawl(unit) {
            for index in 0..unit.segments {
                let region = unit.segment_regions.as_ref().unwrap()[index as usize]
                    .as_ref()
                    .unwrap();
                let target = format!("{}-segment-outline{index}", unit.name);
                if packer.is_found(region) && packer.register_outlined(&target) {
                    add_outline(unit, packer, region, target, linear)?;
                }
            }
        }
        let mod_name = match &unit.minfo.origin {
            Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
            Some(ModOrigin::DataPatch) => Some("dp"),
            None => None,
        };
        for weapon in &unit.weapons {
            let under = weapon.parts.iter().any(|part| part.under);
            if !weapon.name.is_empty()
                && mod_name.is_none_or(|name| weapon.name.starts_with(name))
                && (weapon.top || !packer.is_outlined(&weapon.name) || under)
            {
                make_outline(
                    unit,
                    packer,
                    weapon.region.as_ref().unwrap(),
                    !weapon.top || under,
                    linear,
                )?;
            }
        }
    }
    if unit.constructor == UnitEntityKind::Tank {
        // Mods now reads the just-replaced tread. DataManager's overridden
        // get() instead reads the immutable pre-generation image map.
        let tread = packer.pixels(&unit.tread_region.as_ref().unwrap().name)?;
        for (name, image) in generate_treads(unit, &tread) {
            packer.add(IconPage::Main, name, image)?;
        }
    }
    Ok(())
}
