// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java
// Source: core/src/mindustry/world/blocks/environment/Prop.java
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
    /// Floor.load. FloorRenderer resolves variant and edge names against the
    /// current atlas at draw time. Apply the two load-time field changes here.
    pub fn load_floor(&self, block: &mut crate::world::Block, regions: &impl RegionSource) {
        let Some(mut floor) = self.floor_mut(&block.reference()) else { return };
        if floor.autotile {
            block.variants = 0;
        }
        if floor.tiling_variants > 0 {
            // TextureRegion.split(32, 32) returns [columns][rows]. Java takes
            // the last variant's column count as the size of every square.
            let sizes: Vec<_> = (1..=floor.tiling_variants).map(|i| {
                let tile = regions.region(&format!("{}-tile{i}", block.name));
                (tile.width as i32 / 32, tile.height as i32 / 32)
            }).collect();
            let size = sizes.last().unwrap().0;
            for (index, dimensions) in sizes.into_iter().enumerate() {
                if dimensions != (size, size) {
                    eprintln!(
                        "Block: {}: tiling disabled, inconsistent dimensions for '{}-tile{}'.",
                        block.name, block.name, index + 1,
                    );
                    floor.tiling_variants = 0;
                    break;
                }
            }
        }
    }

    /// Prop.icons returns only variant 1 when variants are enabled, including
    /// for StaticProp and StaticWall. Floor.icons prefers an explicit name.
    pub fn generated_icons(
        world: &World,
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let block = world.resolve_block(reference);
        if block.variants != 0 && world.environment.definitions.get(&reference.object_id())
            .is_some_and(|definition| matches!(&*definition.borrow(),
                EnvironmentBlock::Prop(_) | EnvironmentBlock::StaticProp(_) | EnvironmentBlock::StaticWall(_)))
        {
            return Some(vec![regions.region(&format!("{}1", block.name))]);
        }
        let _floor = world.floor(reference)?;
        let name = &block.name;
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
            // Generators runs on the vanilla atlas before mod sprites are packed.
            // A mod supplies TileBitmask regions, not the tools' raw source sheet.
            if block.is_modded() && (floor.is_some() || world.static_wall(&reference).is_some()) {
                continue;
            }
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
