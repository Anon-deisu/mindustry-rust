// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java
// Source: tools/src/mindustry/tools/Generators.java
use super::{EnvironmentBlock, EnvironmentRuntime};
use crate::{
    core::World,
    graphics::{
        block_icons::MissingIconRegion,
        draw::{RegionSource, TextureRegion},
        unit_icons::{blend, RgbaImage},
    },
    ContentId,
};
#[derive(Default)]
pub struct GeneratedEnvironmentImages {
    pub images: Vec<(String, RgbaImage)>,
    pub gens: std::collections::BTreeMap<ContentId, RgbaImage>,
}

impl EnvironmentRuntime {
    /// Floor.icons is a genuine override: an explicitly packed name wins over
    /// its first variant. StaticWall inherits Block.icons and is not changed.
    pub fn generated_icons(
        world: &World,
        id: ContentId,
        regions: &impl RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let floor = world.floors.get(&id)?;
        let name = &floor.block.name;
        Some(vec![regions.region(&if regions.has_region(name) {
            name.clone()
        } else {
            format!("{name}1")
        })])
    }
    /// Autotile preview crops and the shallows pixel pass run before Block icon
    /// composition. Missing sources are reported with their exact atlas names.
    pub fn generate_source_images(
        world: &World,
        read: impl Fn(&str) -> Option<RgbaImage>,
    ) -> Result<GeneratedEnvironmentImages, MissingIconRegion> {
        let mut output = GeneratedEnvironmentImages::default();
        for block in &world.blocks {
            let floor = world.floors.get(&block.id);
            let autotile = floor.is_some_and(|floor| floor.autotile)
                || world
                    .static_walls
                    .get(&block.id)
                    .is_some_and(|wall| wall.autotile);
            if autotile {
                let variants = floor.map_or(1, |floor| floor.autotile_variants.max(1));
                let source = format!(
                    "{}-autotile{}",
                    block.name,
                    if variants > 1 { "1" } else { "" }
                );
                let image = read(&source).ok_or_else(|| MissingIconRegion {
                    block: block.name.clone(),
                    region: source,
                })?;
                let cropped = image.crop(32, 32, 32, 32);
                if read(&block.name).is_none() {
                    output.images.push((block.name.clone(), cropped.clone()));
                }
                output.gens.insert(block.id, cropped);
            }
        }
        for definition in world.environment.definitions.values() {
            let EnvironmentBlock::ShallowLiquid(shallow) = definition else {
                continue;
            };
            // Original runtime createIcons has the same nullable base guard.
            let (Some(liquid), Some(floor)) = (shallow.liquid_base, shallow.floor_base) else {
                continue;
            };
            let liquid = &world.floors[&liquid];
            let floor = &world.floors[&floor];
            let liquid_name = if liquid.block.variants > 0 && !liquid.autotile {
                format!("{}1", liquid.block.name)
            } else {
                liquid.block.name.clone()
            };
            let overlay = read(&liquid_name).ok_or_else(|| MissingIconRegion {
                block: shallow.floor.block.name.clone(),
                region: liquid_name,
            })?;
            let variants = if floor.autotile {
                0
            } else {
                floor.block.variants
            };
            for index in 0..variants.max(1) {
                let name = if variants > 0 {
                    format!("{}{}", floor.block.name, index + 1)
                } else {
                    floor.block.name.clone()
                };
                let mut image = read(&name).ok_or_else(|| MissingIconRegion {
                    block: shallow.floor.block.name.clone(),
                    region: name,
                })?;
                for x in 0..image.width {
                    for y in 0..image.height {
                        let mut color = overlay.get_raw(x, y);
                        color[3] = (shallow.liquid_opacity * 255.0) as i32 as u8;
                        image.set_raw(x, y, blend(color, image.get_raw(x, y)));
                    }
                }
                output.gens.insert(shallow.floor.block.id, image.clone());
                output
                    .images
                    .push((format!("{}{}", shallow.floor.block.name, index + 1), image));
            }
        }
        Ok(output)
    }
}
