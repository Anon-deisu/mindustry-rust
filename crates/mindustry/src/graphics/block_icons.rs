// Source: tools/src/mindustry/tools/Generators.java
// Source: tools/src/mindustry/tools/ImagePacker.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/core/ContentLoader.java
//! Vanilla pack-time block icons. Input layers come from getGeneratedIcons,
//! not from content-name guesses. Pixel operations retain Arc integer blending.
use super::{
    draw::{RegionSource, TextureRegion},
    unit_icons::RgbaImage,
};
use crate::{arc::graphics::Color, game::Team, world::Block};

pub const MAX_UI_ICON: u32 = 128;

#[derive(Clone, Debug)]
pub struct MissingIconRegion {
    pub block: String,
    pub region: String,
}
impl std::fmt::Display for MissingIconRegion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Block {} requires source icon region {}",
            self.block, self.region
        )
    }
}
impl std::error::Error for MissingIconRegion {}

pub struct GeneratedBlockIcons {
    pub images: Vec<(String, RgbaImage)>,
    /// Original block_colors pixel: alpha encodes squareSprite until loadColors.
    pub map_color: Option<Color>,
}

/// Ordered generated files: team regions/outlines, optional replaced source,
/// composed full icon and the exact square UI-size icon.
pub fn generate(
    block: &Block,
    icons: &[TextureRegion],
    make_icon_regions: &[TextureRegion],
    outline_regions: &[TextureRegion],
    floor: Option<&crate::world::blocks::environment::Floor>,
    generated_preview: Option<&RgbaImage>,
    atlas: &impl RegionSource,
    read: impl Fn(&str) -> Option<RgbaImage>,
) -> Result<GeneratedBlockIcons, MissingIconRegion> {
    let required = |region: &TextureRegion| {
        if !atlas.is_found(region) {
            return Err(MissingIconRegion {
                block: block.name.clone(),
                region: format!("unresolved atlas region ({})", region.name),
            });
        }
        read(&region.name).ok_or_else(|| MissingIconRegion {
            block: block.name.clone(),
            region: region.name.clone(),
        })
    };
    let mut output = Vec::new();
    for region in make_icon_regions {
        output.push((
            format!("{}-outline", region.name),
            required(region)?.outline(block.outline_color, block.outline_radius),
        ));
    }
    let team_name = format!("{}-team", block.name);
    let mut sharded_top = None;
    let team_region = block.team_base_region(atlas);
    if atlas.is_found(&team_region) {
        let team_region = required(&team_region)?;
        for team in Team::all() {
            if team.has_palette {
                let mut image = RgbaImage::new(team_region.width, team_region.height);
                for x in 0..team_region.width {
                    for y in 0..team_region.height {
                        let color = team_region.get_raw(x, y);
                        let replacement = match u32::from_be_bytes(color) {
                            0xffffffff => Some(0),
                            0xdcc6c6ff => Some(1),
                            0x9d7f7fff => Some(2),
                            _ => None,
                        };
                        image.set_raw(
                            x,
                            y,
                            match replacement {
                                Some(index) => (team.palettei[index] as u32).to_be_bytes(),
                                None => color,
                            },
                        );
                    }
                }
                if team.id == 1 {
                    sharded_top = Some(image.clone());
                }
                output.push((format!("{}-team-{}", block.name, team.name), image));
            }
        }
    }
    for region in outline_regions {
        output.push((
            format!("{}-outline", region.name),
            required(region)?.outline(block.outline_color, block.outline_radius),
        ));
    }
    if icons.is_empty() {
        return Ok(GeneratedBlockIcons {
            images: output,
            map_color: None,
        });
    }
    let source = |region: &TextureRegion| -> Result<RgbaImage, MissingIconRegion> {
        if region.name == format!("{}-team-sharded", block.name) {
            if let Some(top) = &sharded_top {
                return Ok(top.clone());
            }
        }
        required(region)
    };
    let mut last = None;
    if block.outline_icon {
        let index = if block.outlined_icon >= 0 {
            block.outlined_icon as usize
        } else {
            icons.len() - 1
        };
        let region = &icons[index];
        let base = source(region)?;
        let mut outlined = base.outline(block.outline_color, block.outline_radius);
        if block.outlined_icon >= 0 {
            for upper in &icons[index + 1..] {
                outlined.draw(&source(upper)?, 0, 0, true);
            }
        }
        last = Some(outlined);
        let mut padded = RgbaImage::new(base.width + 2, base.height + 2);
        padded.draw(&base, 1, 1, false);
        output.push((
            region.name.clone(),
            padded.outline(block.outline_color, block.outline_radius),
        ));
    }
    // Generators only composes full/UI icons when the first region is found.
    // Autotile StaticWall inherits Block.icons (name1), while its generated
    // name.png is used by UnlockableContent.loadIcon and by the gens color pass.
    if !atlas.is_found(&icons[0]) {
        return Ok(GeneratedBlockIcons {
            images: output,
            map_color: generated_preview.map(|image| {
                map_color(
                    image,
                    floor.is_some(),
                    floor.is_some_and(|floor| floor.wall_ore),
                )
            }),
        });
    }
    let mut image = source(&icons[0])?;
    for (index, region) in icons.iter().enumerate() {
        if index + 1 == icons.len() && last.is_some() {
            image.draw(last.as_ref().unwrap(), 0, 0, true);
        } else {
            image.draw(&source(region)?, 0, 0, true);
        }
        if region.name == team_name || region.name == format!("{}-team-sharded", block.name) {
            if let Some(top) = &sharded_top {
                image.draw(top, 0, 0, true);
            }
        }
    }
    if !(icons.len() == 1
        && icons[0].identity == atlas.region(&block.name).identity
        && sharded_top.is_none())
    {
        output.push((format!("block-{}-full", block.name), image.clone()));
    }
    output.push((
        format!("block-{}-ui", block.name),
        scale_square(&image, image.width.min(MAX_UI_ICON)),
    ));
    Ok(GeneratedBlockIcons {
        images: output,
        map_color: Some(map_color(
            &image,
            floor.is_some(),
            floor.is_some_and(|floor| floor.wall_ore),
        )),
    })
}

/// ContentLoader.loadColors applies the encoded palette identically for raw
/// generation and packed block_colors.png. Zero and opaque black are skipped.
pub fn load_color(block: &mut Block, color: u32) {
    if color == 0 || color == 255 {
        return;
    }
    block.map_color = Color::rgba8888(color);
    block.square_sprite = block.map_color.a > 0.5;
    block.map_color.a = 1.0;
    block.has_color = true;
}

/// ImagePacker.saveScaled: Arc Pixmap's bilinear stretch, deliberately not fit.
pub fn scale_square(source: &RgbaImage, size: u32) -> RgbaImage {
    let mut out = RgbaImage::new(size, size);
    out.draw_scaled(source, 0, 0, size as i32, size as i32);
    out
}

/// The block_colors generator's average and square-sprite alpha encoding.
pub fn map_color(image: &RgbaImage, floor: bool, wall_ore: bool) -> Color {
    let mut color = Color::CLEAR;
    let mut alpha_sum = 0.0;
    let mut has_empty = false;
    for x in 0..image.width {
        for y in 0..image.height {
            let [r, g, b, a] = image.get_raw(x, y);
            let alpha = a as f32 / 255.0;
            color.r += r as f32 / 255.0 * alpha;
            color.g += g as f32 / 255.0 * alpha;
            color.b += b as f32 / 255.0 * alpha;
            alpha_sum += alpha;
            has_empty |= alpha < 0.9;
        }
    }
    color.mul(1.0 / alpha_sum);
    color.mul(if floor && !wall_ore { 0.77 } else { 1.1 });
    color.a = if has_empty { 0.1 } else { 1.0 };
    color
}
