// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java
// Source: tools/src/mindustry/tools/Generators.java
use super::{EnvironmentBlock, EnvironmentRuntime};
use crate::{
    ContentId,
    core::World,
    graphics::{
        block_icons::MissingIconRegion,
        draw::{RegionSource, TextureRegion},
        unit_icons::{RgbaImage, blend},
    },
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
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let _floor = world.floor(reference)?;
        let name = &world.resolve_block(reference).name;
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
        for block in world.blocks.active() {
            let reference = block.reference();
            let floor = world.floor(&reference);
            let autotile = floor.as_ref().is_some_and(|floor| floor.autotile)
                || world
                    .static_wall(&reference)
                    .is_some_and(|wall| wall.autotile);
            if autotile {
                let variants = floor
                    .as_ref()
                    .map_or(1, |floor| floor.autotile_variants.max(1));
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
                output.gens.insert(block.id(), cropped);
            }
        }
        for block in world.blocks.active() {
            let reference = block.reference();
            let Some(definition) = world.environment.definitions.get(&reference.object_id()) else {
                continue;
            };
            let definition = definition.borrow();
            let EnvironmentBlock::ShallowLiquid(shallow) = &*definition else {
                continue;
            };
            // The source allows either base to remain null until configured.
            let (Some(liquid_ref), Some(floor_ref)) = (&shallow.liquid_base, &shallow.floor_base)
            else {
                continue;
            };
            let liquid = world.floor(liquid_ref).unwrap();
            let floor = world.floor(floor_ref).unwrap();
            let liquid_block = world.resolve_block(liquid_ref);
            let floor_block = world.resolve_block(floor_ref);
            let liquid_name = if liquid_block.variants > 0 && !liquid.autotile {
                format!("{}1", liquid_block.name)
            } else {
                liquid_block.name.clone()
            };
            let overlay = read(&liquid_name).ok_or_else(|| MissingIconRegion {
                block: block.name.clone(),
                region: liquid_name,
            })?;
            let variants = if floor.autotile {
                0
            } else {
                floor_block.variants
            };
            for index in 0..variants.max(1) {
                let name = if variants > 0 {
                    format!("{}{}", floor_block.name, index + 1)
                } else {
                    floor_block.name.clone()
                };
                let mut image = read(&name).ok_or_else(|| MissingIconRegion {
                    block: block.name.clone(),
                    region: name,
                })?;
                for x in 0..image.width {
                    for y in 0..image.height {
                        let mut color = overlay.get_raw(x, y);
                        color[3] = (shallow.liquid_opacity * 255.0) as i32 as u8;
                        image.set_raw(x, y, blend(color, image.get_raw(x, y)));
                    }
                }
                output.gens.insert(block.id(), image.clone());
                output
                    .images
                    .push((format!("{}{}", block.name, index + 1), image));
            }
        }
        Ok(output)
    }
}
