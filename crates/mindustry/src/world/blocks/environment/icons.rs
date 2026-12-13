// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java
// Source: core/src/mindustry/world/blocks/environment/Prop.java
// Source: tools/src/mindustry/tools/Generators.java
use super::{EnvironmentBlock, EnvironmentRuntime, ShallowLiquid};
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
    pub fn load_tiled_wall(&self, block: &crate::world::Block, regions: &impl RegionSource) {
        let Some(owner) = self.definitions.get(&block.object_id()) else { return };
        match &mut *owner.borrow_mut() {
            EnvironmentBlock::TiledWall(wall) => wall.load(block, regions),
            EnvironmentBlock::Cliff(cliff) => {
                // @Load("cliffmask#") replaces the declared regions. The
                // renderer resolves the mask by the tile's unsigned data byte.
                for name in cliff.declared_regions.drain(..) {
                    if !regions.is_found(&regions.region(&name)) {
                        eprintln!("Sprite not found: '{name}'");
                    }
                }
            }
            _ => {}
        }
    }

    /// Floor.load. FloorRenderer resolves variant and edge names against the
    /// current atlas at draw time. Apply the two load-time field changes here.
    pub fn load_floor(&self, block: &mut crate::world::Block, regions: &impl RegionSource) {
        let Some(owner) = self.definitions.get(&block.object_id()) else { return };
        let mut definition = owner.borrow_mut();
        // AirBlock.load is empty, including for user-defined AirBlock instances.
        if matches!(&*definition, EnvironmentBlock::Air(_)) { return; }
        if let Some(declared) = definition.declared_letter_regions() {
            for name in declared.drain(..) {
                if !regions.is_found(&regions.region(&name)) {
                    eprintln!("Sprite not found: '{name}'");
                }
            }
        }
        let Some(floor) = definition.floor_mut() else { return };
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
        if let EnvironmentBlock::TiledFloor(tiled) = &mut *definition {
            tiled.load(block, regions);
        }
    }

    /// Prop.icons (inherited by StaticTree) and TallBlock.icons return just
    /// variant 1 when enabled. TreeBlock inherits the normal Block.icons.
    pub fn generated_icons(
        world: &World,
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let block = world.resolve_block(reference);
        if block.variants != 0 && world.environment.definitions.get(&reference.object_id())
            .is_some_and(|definition| matches!(&*definition.borrow(),
                EnvironmentBlock::Prop(_) | EnvironmentBlock::StaticProp(_) | EnvironmentBlock::StaticWall(_)
                | EnvironmentBlock::SeaBush(_) | EnvironmentBlock::Seaweed(_) | EnvironmentBlock::WobbleProp(_)
                | EnvironmentBlock::ColoredWall(_) | EnvironmentBlock::TiledWall(_)
                | EnvironmentBlock::StaticTree(_) | EnvironmentBlock::TallBlock(_)))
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
            if block.is_modded() {
                continue;
            }
            let Some((liquid_name, variants)) = shallow.icon_sources(world) else { continue };
            let overlay = read(&liquid_name).ok_or_else(|| MissingIconRegion {
                block: block.name.clone(),
                region: liquid_name,
            })?;
            for (index, name) in variants.into_iter().enumerate() {
                let mut image = read(&name).ok_or_else(|| MissingIconRegion {
                    block: block.name.clone(),
                    region: name,
                })?;
                shallow.blend_icon(&overlay, &mut image);
                output.gens.insert(block.id(), image.clone());
                output
                    .images
                    .push((format!("{}{}", block.name, index + 1), image));
            }
        }
        Ok(output)
    }
}

impl ShallowLiquid {
    /// ShallowLiquid.createIcons reads liquidBase.region and every loaded
    /// floorBase variant. It never calls Floor.createIcons, even without bases.
    pub fn icon_sources(&self, world: &World) -> Option<(String, Vec<String>)> {
        let liquid = self.liquid_base.as_ref()?;
        let floor = self.floor_base.as_ref()?;
        let names = |reference: &crate::ctype::ContentRef| {
            let block = world.resolve_block(reference);
            let variants = if world.floor(reference).unwrap().autotile { 0 } else { block.variants };
            (1..=variants.max(1)).map(move |index| {
                if variants > 0 { format!("{}{index}", block.name) } else { block.name.clone() }
            })
        };
        Some((names(liquid).next().unwrap(), names(floor).collect()))
    }

    pub fn blend_icon(&self, overlay: &RgbaImage, image: &mut RgbaImage) {
        let opacity = (self.liquid_opacity * 255.0) as i32 as u32;
        for x in 0..image.width {
            for y in 0..image.height {
                let rgb = u32::from_be_bytes(overlay.get_raw(x, y)) & 0xffffff00;
                image.set_raw(x, y, blend((rgb | opacity).to_be_bytes(), image.get_raw(x, y)));
            }
        }
    }
}
