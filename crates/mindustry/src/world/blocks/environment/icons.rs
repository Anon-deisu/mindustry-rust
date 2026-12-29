// Source: core/src/mindustry/world/blocks/environment/Floor.java
// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java
// Source: tools/src/mindustry/tools/Generators.java
use super::{
    EnvironmentBlock, EnvironmentRuntime, Floor, OreBlock,
    tiles_generator::{self, TileImageError},
};
use crate::{
    ContentId,
    arc::graphics::Color,
    core::World,
    ctype::ModOrigin,
    graphics::{
        block_icons::MissingIconRegion,
        draw::{RegionSource, TextureRegion},
        floor_renderer::FloorRenderer,
        unit_icons::{RgbaImage, blend},
    },
    world::TILE_SIZE,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub struct GeneratedEnvironmentImages {
    /// Environment atlas page, including generated variants and edges.
    pub images: Vec<(String, RgbaImage)>,
    /// Full and UI icons go to the main and UI pages, not the environment page.
    pub icons: Vec<(String, RgbaImage)>,
    pub gens: BTreeMap<ContentId, RgbaImage>,
    pub autotile_sources: BTreeSet<String>,
    pub missing: Vec<MissingIconRegion>,
}

impl Floor {
    pub fn create_edge(base: &RgbaImage, stencil: &RgbaImage) -> RgbaImage {
        RgbaImage {
            width: stencil.width,
            height: stencil.height,
            pixels: FloorRenderer::create_edge_pixels(
                &base.pixels,
                base.width,
                base.height,
                &stencil.pixels,
                stencil.width,
                stencil.height,
            ),
        }
    }
}

/// Generators.ore-icons composites the original sprite once more over a
/// shadowed copy, unlike the runtime OreBlock.createIcons pixel mask.
fn generate_ore_icon(base: &RgbaImage) -> RgbaImage {
    let offset = base.width / TILE_SIZE as u32 - 1;
    let mut image = base.clone();
    for x in 0..base.width {
        for y in offset..base.height {
            if base.get_raw(x, y - offset)[3] != 0 {
                image.set_raw(x, y, blend(OreBlock::SHADOW, base.get_raw(x, y)));
            }
        }
    }
    image.draw(base, 0, 0, true);
    image
}

const CLIFF_SIZE: usize = 64;
type CliffMask = [[u8; CLIFF_SIZE]; CLIFF_SIZE];

/// Generators.cliffs chooses the closest single face in x-major order.
/// A tie keeps the first pixel; the final search radius is 58.
fn nearest_cliff_face(mask: &CliffMask, x: usize, y: usize) -> u8 {
    for radius in (9..CLIFF_SIZE).step_by(7) {
        let mut best = 3;
        let mut distance = radius * radius + 1;
        for cx in x.saturating_sub(radius)..=(x + radius).min(CLIFF_SIZE - 1) {
            for cy in y.saturating_sub(radius)..=(y + radius).min(CLIFF_SIZE - 1) {
                let face = mask[cx][cy];
                if face == 1 || face == 2 {
                    let dst = x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2);
                    if dst < distance {
                        best = face;
                        distance = dst;
                    }
                }
            }
        }
        if best != 3 {
            return best;
        }
    }
    3
}

fn generate_cliff_mask(images: &[RgbaImage], bits: u8) -> RgbaImage {
    // Java sign-extends the byte for the last diagonal's bit 8, except for 128.
    let value = if bits == 128 { 128 } else { bits as i8 as i32 };
    let mut mask: CliffMask = [[0; CLIFF_SIZE]; CLIFF_SIZE];
    for (direction, image) in images.iter().enumerate() {
        let active = |i: usize| value & (1 << i) != 0;
        if !active(direction)
            || (direction % 2 == 1 && active(direction + 1) != active(direction - 1))
        {
            continue;
        }
        for x in 0..image.width {
            for y in 0..image.height {
                let [red, _, _, alpha] = image.get_raw(x, y);
                if alpha > 25 {
                    mask[x as usize][y as usize] |= if red > 127 { 1 } else { 2 };
                }
            }
        }
    }
    let dark = Color::new(0.5, 0.5, 0.6, 1.0).mul(0.98).rgba().to_be_bytes();
    let mid = Color::LIGHT_GRAY.rgba().to_be_bytes();
    let mut image = RgbaImage::new(CLIFF_SIZE as u32, CLIFF_SIZE as u32);
    for x in 0..CLIFF_SIZE {
        for y in 0..CLIFF_SIZE {
            let face = match mask[x][y] {
                0 => continue,
                3 => nearest_cliff_face(&mask, x, y),
                face => face,
            };
            let color = match face {
                1 => [255; 4],
                2 => dark,
                _ => mid,
            };
            image.set_raw(x as u32, y as u32, color);
        }
    }
    image
}

impl EnvironmentRuntime {
    /// Floor.icons prefers an explicit name; Prop and TallBlock instead use
    /// only their first variant, without Block.icons' optional team layer.
    pub fn generated_icons(
        world: &World,
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let definition = world
            .environment
            .definitions
            .get(&reference.object_id())?
            .borrow();
        let block = world.resolve_block(reference);
        let name = &block.name;
        if definition.floor().is_some() {
            return Some(vec![if regions.has_region(name) {
                regions.region(name)
            } else {
                regions.region(&format!("{name}1"))
            }]);
        }
        if block.variants != 0
            && (definition.static_wall().is_some()
                || matches!(
                    &*definition,
                    EnvironmentBlock::Prop(_)
                        | EnvironmentBlock::StaticProp(_)
                        | EnvironmentBlock::SeaBush(_)
                        | EnvironmentBlock::Seaweed(_)
                        | EnvironmentBlock::WobbleProp(_)
                        | EnvironmentBlock::TallBlock(_)
                ))
        {
            return Some(vec![regions.region(&format!("{name}1"))]);
        }
        None
    }
    /// Vanilla generators run before any mod sprites are packed. Runtime mod
    /// icons are generated separately against the active MultiPacker.
    pub fn generate_source_images(
        world: &World,
        layout: &RgbaImage,
        read: impl Fn(&str) -> Option<RgbaImage>,
    ) -> Result<GeneratedEnvironmentImages, TileImageError> {
        let mut output = tiles_generator::generate_images(world, layout, &read)?;
        let base_blocks = || {
            world
                .blocks
                .active()
                .filter(|block| !matches!(&block.minfo.origin, Some(ModOrigin::Mod { .. })))
        };
        for block in base_blocks() {
            let reference = block.reference();
            let Some(definition) = world.environment.definitions.get(&reference.object_id()) else {
                continue;
            };
            let definition = definition.borrow();
            if let EnvironmentBlock::Cliff(_) = &*definition {
                let faces = (0..8)
                    .map(|i| {
                        let region = format!("cliff{i}");
                        read(&region).ok_or_else(|| MissingIconRegion {
                            block: block.name.clone(),
                            region,
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                for bits in 0..=u8::MAX {
                    output.images.push((
                        format!("cliffmask{bits}"),
                        generate_cliff_mask(&faces, bits),
                    ));
                }
                continue;
            }
            if let EnvironmentBlock::OreBlock(_) = &*definition {
                for variant in 1..=block.variants {
                    let name = format!("{}{variant}", block.name);
                    let base = read(&name).ok_or_else(|| MissingIconRegion {
                        block: block.name.clone(),
                        region: name.clone(),
                    })?;
                    let image = generate_ore_icon(&base);
                    // The tools overwrite both icon paths for each variant.
                    if variant == block.variants {
                        output
                            .icons
                            .push((format!("block-{}-full", block.name), image.clone()));
                        output
                            .icons
                            .push((format!("block-{}-ui", block.name), image.clone()));
                    }
                    output.images.push((name, image));
                }
                continue;
            }
            let EnvironmentBlock::ShallowLiquid(shallow) = &*definition else {
                continue;
            };
            let images = shallow.create_icons(block, world, |name| {
                read(name).ok_or_else(|| MissingIconRegion {
                    block: block.name.clone(),
                    region: name.to_owned(),
                })
            })?;
            if let Some((_, image)) = images.last() {
                output.gens.insert(block.id, image.clone());
            }
            output.images.extend(images);
        }

        // Generators.edges differs from Floor.createIcons: only vanilla,
        // non-overlay floors with outward blending use the shared stencil.
        let stencil = read("edge-stencil");
        for block in base_blocks() {
            let reference = block.reference();
            let Some(floor) = world.floor(&reference) else {
                continue;
            };
            if block.is_air()
                || block.is_overlay()
                || !floor.draw_edge_out
                || floor.blend_group != reference
            {
                continue;
            }
            let name = format!("{}-edge", block.name);
            if read(&name).is_some() {
                continue;
            }
            let Some(base) = output
                .gens
                .get(&block.id)
                .cloned()
                .or_else(|| read(&block.name))
                .or_else(|| read(&format!("{}1", block.name)))
            else {
                output.missing.push(MissingIconRegion {
                    block: block.name.clone(),
                    region: format!("{}1", block.name),
                });
                continue;
            };
            let stencil = stencil.as_ref().ok_or_else(|| MissingIconRegion {
                block: block.name.clone(),
                region: "edge-stencil".into(),
            })?;
            output
                .images
                .push((name, Floor::create_edge(&base, stencil)));
        }
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Block, BlockClass, BlockStore, Definition};

    #[test]
    fn autotile_variants_preserve_explicit_preview_but_edges_use_the_first_sheet_crop() {
        let mut blocks = BlockStore::new();
        let air = blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "metal");
        let mut floor = Floor::new(&mut block, &air);
        floor.autotile = true;
        floor.autotile_variants = 2;
        let reference = blocks.declare(block, BlockClass::Floor);
        let mut world = World::new(blocks, 0, 0);
        world.environment.definitions.insert(
            reference.object_id(),
            Definition::new(reference, EnvironmentBlock::Floor(floor)),
        );
        let mut layout = RgbaImage::new(384, 128);
        // Route the last bitmask's first pixel to the (1,1) source cell.
        layout.set_raw(32, 32, [255; 4]);
        layout.set_raw(320, 96, [255; 4]);
        let output =
            EnvironmentRuntime::generate_source_images(&world, &layout, |name| match name {
                "metal" => Some(RgbaImage::new(32, 32)),
                "metal-autotile1" | "metal-autotile2" => {
                    let mut image = RgbaImage::new(128, 128);
                    image.set_raw(32, 32, [name.as_bytes()[name.len() - 1], 42, 128, 255]);
                    Some(image)
                }
                "edge-stencil" => Some(RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255; 4],
                }),
                _ => None,
            })
            .unwrap();
        let images = output.images.into_iter().collect::<BTreeMap<_, _>>();
        assert_eq!(images.len(), 47 * 2 + 1);
        assert!(!images.contains_key("metal"));
        assert_eq!(images["metal-1-46"].get_raw(0, 0), [b'1', 42, 128, 255]);
        assert_eq!(images["metal-2-46"].get_raw(0, 0), [b'2', 42, 128, 255]);
        assert_eq!(images["metal-edge"].get_raw(0, 0), [b'1', 42, 128, 255]);
    }

    #[test]
    fn ore_shadows_use_original_alpha_and_distinct_runtime_and_pack_composition() {
        let mut source = RgbaImage::new(16, 4);
        source.set_raw(0, 0, [120, 80, 40, 255]);
        source.set_raw(0, 1, [100, 50, 25, 128]);
        let runtime = OreBlock::create_icon(&source).unwrap();
        let packed = generate_ore_icon(&source);
        assert_eq!(runtime.get_raw(0, 1), [100, 50, 25, 128]);
        assert_eq!(packed.get_raw(0, 1), [81, 40, 20, 211]);
        for image in [runtime, packed] {
            assert_eq!(image.get_raw(0, 2), [0, 0, 0, 76]);
            assert_eq!(image.get_raw(0, 3), [0; 4]);
        }
    }
}
