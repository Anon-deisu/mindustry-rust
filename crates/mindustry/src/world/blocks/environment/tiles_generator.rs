// Source: tools/src/mindustry/tools/ImageTileGenerator.java
// Source: tools/src/mindustry/tools/Generators.java
use super::icons::GeneratedEnvironmentImages;
use crate::{
    core::World,
    ctype::ModOrigin,
    graphics::{block_icons::MissingIconRegion, unit_icons::RgbaImage},
};
use std::{collections::BTreeMap, fmt};

/// Byte-exact PNG decoded from ImageTileGenerator's embedded Base64 layout.
/// The platform PNG decoder supplies its RGBA pixels to generate_images.
pub const LAYOUT_PNG: &[u8] = include_bytes!("tile_layout.png");
const LAYOUT_WIDTH: u32 = 384;
const LAYOUT_HEIGHT: u32 = 128;

#[derive(Debug)]
pub enum TileImageError {
    MissingRegion(MissingIconRegion),
    DimensionsNotDivisibleByFour { width: u32, height: u32 },
    ImageNotSquare { width: u32, height: u32 },
}
impl fmt::Display for TileImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRegion(error) => error.fmt(f),
            Self::DimensionsNotDivisibleByFour { width, height } => write!(
                f,
                "Image dimensions are not divisible by 4: {width}x{height}"
            ),
            Self::ImageNotSquare { width, height } => {
                write!(f, "Image is not square: {width}x{height}")
            }
        }
    }
}
impl std::error::Error for TileImageError {}
impl From<MissingIconRegion> for TileImageError {
    fn from(error: MissingIconRegion) -> Self {
        Self::MissingRegion(error)
    }
}

pub fn generate(image: &RgbaImage, layout: &RgbaImage) -> Result<[RgbaImage; 47], TileImageError> {
    let (width, height) = (image.width, image.height);
    if width % 4 != 0 || height % 4 != 0 {
        return Err(TileImageError::DimensionsNotDivisibleByFour { width, height });
    }
    if width != height {
        return Err(TileImageError::ImageNotSquare { width, height });
    }
    let cell = width / 4;
    let mut color_to_position = BTreeMap::new();
    for x in 0..4 {
        for y in 0..4 {
            color_to_position.insert(
                u32::from_be_bytes(layout.get_raw(x * LAYOUT_WIDTH / 12, y * LAYOUT_HEIGHT / 4)),
                (x * width / 4, y * height / 4),
            );
        }
    }
    Ok(std::array::from_fn(|index| {
        let (cx, cy) = (index as u32 % 12, index as u32 / 12);
        let mut output = RgbaImage::new(cell, cell);
        for rx in 0..cell {
            for ry in 0..cell {
                let color = u32::from_be_bytes(layout.get_raw(
                    (cx * cell + rx) * LAYOUT_WIDTH / (width * 3),
                    (cy * cell + ry) * LAYOUT_HEIGHT / height,
                ));
                if let Some(&(sx, sy)) = color_to_position.get(&color) {
                    output.set_raw(rx, ry, image.get_raw(sx + rx, sy + ry));
                }
            }
        }
        output
    }))
}

/// Original Generators.autotiles loop. Every exact source variant produces all
/// 47 named tiles. An existing preview is retained; otherwise the first raw
/// variant supplies crop(32,32,32,32), exactly as the Java packer does.
pub fn generate_images(
    world: &World,
    layout: &RgbaImage,
    read: impl Fn(&str) -> Option<RgbaImage>,
) -> Result<GeneratedEnvironmentImages, TileImageError> {
    let mut output = GeneratedEnvironmentImages::default();
    for block in world.blocks.active() {
        if matches!(&block.minfo.origin, Some(ModOrigin::Mod { .. })) {
            continue;
        }
        let reference = block.reference();
        let floor = world.floor(&reference);
        let autotile = floor.as_ref().is_some_and(|floor| floor.autotile)
            || world
                .static_wall(&reference)
                .is_some_and(|wall| wall.autotile);
        if !autotile {
            continue;
        }
        let variants = floor
            .as_ref()
            .map_or(1, |floor| floor.autotile_variants.max(1));
        for variant in 0..variants {
            let source = format!(
                "{}-autotile{}",
                block.name,
                if variants > 1 {
                    (variant + 1).to_string()
                } else {
                    String::new()
                }
            );
            let Some(image) = read(&source) else {
                output.missing.push(MissingIconRegion {
                    block: block.name.clone(),
                    region: source,
                });
                continue;
            };
            output.autotile_sources.insert(source);
            if variant == 0 {
                let preview = image.crop(32, 32, 32, 32);
                if read(&block.name).is_none() {
                    output.images.push((block.name.clone(), preview.clone()));
                }
                output.gens.insert(block.id, preview);
            }
            let prefix = if variants > 1 {
                format!("{}-{}", block.name, variant + 1)
            } else {
                block.name.clone()
            };
            for (index, tile) in generate(&image, layout)?.into_iter().enumerate() {
                output.images.push((format!("{prefix}-{index}"), tile));
            }
        }
    }
    Ok(output)
}
