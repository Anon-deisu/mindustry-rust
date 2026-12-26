// Source: tools/src/mindustry/tools/Generators.java
// Source: tools/src/mindustry/tools/ImagePacker.java
// Source: Arc/arc-core/src/arc/graphics/Color.java
// Source: Arc/arc-core/src/arc/graphics/Pixmap.java
//! Vanilla pack-time item, liquid, status and team UI icons.
//! Inputs are unprocessed source sprites, not already packed UI regions.
use super::{pal::Pal, unit_icons::RgbaImage};
use crate::{
    arc::graphics::Color,
    game::{Team, team::DERELICT},
    type_::{Item, Liquid, StatusEffect},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MissingContentIconRegion {
    pub region: String,
}
impl std::fmt::Display for MissingContentIconRegion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Content icon requires source region {}", self.region)
    }
}
impl std::error::Error for MissingContentIconRegion {}

/// Generated atlas names and owned pixels in original content order. Items and
/// liquids retain their source dimensions; statuses add a three-pixel border.
/// Team output replaces its source name, with an outline inside the same size.
pub fn generate(
    items: &[Item],
    liquids: &[Liquid],
    statuses: &[StatusEffect],
    teams: &[Team],
    read: impl Fn(&str) -> Option<RgbaImage>,
) -> Result<Vec<(String, RgbaImage)>, MissingContentIconRegion> {
    let mut output = Vec::new();
    for name in items
        .iter()
        .filter(|item| {
            !matches!(
                &item.minfo.origin,
                Some(crate::ctype::ModOrigin::Mod { .. })
            )
        })
        .map(|item| format!("item-{}", item.name))
        .chain(
            liquids
                .iter()
                .filter(|liquid| {
                    !matches!(
                        &liquid.minfo.origin,
                        Some(crate::ctype::ModOrigin::Mod { .. })
                    )
                })
                .map(|liquid| format!("liquid-{}", liquid.name)),
        )
    {
        let base = read(&name).ok_or_else(|| MissingContentIconRegion {
            region: name.clone(),
        })?;
        output.push((format!("{name}-ui"), base));
    }

    // Original Generators executes before mods exist; runtime mod icons are
    // generated separately by Mods.loadAsync on their canonical definitions.
    for status in statuses.iter().filter(|status| {
        !matches!(
            &status.minfo.origin,
            Some(crate::ctype::ModOrigin::Mod { .. })
        )
    }) {
        let name = format!("status-{}", status.name);
        let Some(mut base) = read(&name) else {
            continue;
        };
        tint(&mut base, status.color);
        let mut container = RgbaImage::new(base.width + 6, base.height + 6);
        container.draw(&base, 3, 3, true);
        // Generators outlines every present status sprite, independently of
        // StatusEffect.outline (that flag belongs to runtime createIcons).
        output.push((format!("{name}-ui"), container.outline(Pal::GRAY, 3)));
    }

    for team in teams {
        let name = format!("team-{}", team.name);
        let Some(mut base) = read(&name) else {
            continue;
        };
        let color = if team.id == DERELICT {
            Color::rgba8888(0xb7b8c9ff)
        } else {
            team.color
        };
        tint(&mut base, color);
        output.push((name, base.outline(Pal::GRAY, 3)));
    }
    Ok(output)
}

fn tint(image: &mut RgbaImage, color: Color) {
    let rgba = color.rgba();
    for pixel in image.pixels.chunks_exact_mut(4) {
        let tinted = Color::muli(
            u32::from_be_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]),
            rgba,
        );
        pixel.copy_from_slice(&tinted.to_be_bytes());
    }
}
