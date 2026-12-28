// Source: core/src/mindustry/world/blocks/environment/ShallowLiquid.java
use super::Floor;
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    graphics::unit_icons::{RgbaImage, blend},
    world::Block,
};

#[derive(Debug)]
pub struct ShallowLiquid {
    pub floor: Floor,
    pub liquid_base: Option<ContentRef>,
    pub floor_base: Option<ContentRef>,
    pub liquid_opacity: f32,
}
impl ShallowLiquid {
    pub fn new(block: &mut Block, air: &ContentRef) -> Self {
        Self {
            floor: Floor::new(block, air),
            liquid_base: None,
            floor_base: None,
            liquid_opacity: 0.35,
        }
    }
    /// The arguments are the original source fields read before the target's
    /// mutable borrow; Java set copies these values and retains the two bases.
    pub fn set(
        &mut self,
        block: &mut Block,
        liquid: ContentRef,
        floor: ContentRef,
        variants: i32,
        status: Option<ContentId>,
        liquid_drop: Option<ContentId>,
        cache_layer: i32,
    ) {
        self.liquid_base = Some(liquid);
        self.floor_base = Some(floor);
        self.floor.is_liquid = true;
        block.variants = variants;
        self.floor.status = status;
        self.floor.liquid_drop = liquid_drop;
        block.cache_layer = cache_layer;
        self.floor.shallow = true;
    }

    /// ShallowLiquid replaces Block.createIcons. The build tools perform the
    /// same blend, retaining the last variant as the source for edge sprites.
    pub fn create_icons<E>(
        &self,
        block: &Block,
        world: &World,
        mut read: impl FnMut(&str) -> Result<RgbaImage, E>,
    ) -> Result<Vec<(String, RgbaImage)>, E> {
        let mut images = Vec::new();
        let (Some(liquid), Some(floor)) = (&self.liquid_base, &self.floor_base) else {
            return Ok(images);
        };
        let variants = |reference: &ContentRef| {
            if world.floor(reference).unwrap().autotile {
                0
            } else {
                world.resolve_block(reference).variants
            }
        };
        let liquid_name = &world.resolve_block(liquid).name;
        let overlay = if variants(liquid) > 0 {
            read(&format!("{liquid_name}1"))?
        } else {
            read(liquid_name)?
        };
        let floor_name = &world.resolve_block(floor).name;
        let count = variants(floor);
        for index in 1..=count.max(1) {
            let mut image = if count > 0 {
                read(&format!("{floor_name}{index}"))?
            } else {
                read(floor_name)?
            };
            for x in 0..image.width {
                for y in 0..image.height {
                    let mut color = overlay.get_raw(x, y);
                    color[3] = (self.liquid_opacity * 255.0) as i32 as u8;
                    image.set_raw(x, y, blend(color, image.get_raw(x, y)));
                }
            }
            images.push((format!("{}{index}", block.name), image));
        }
        Ok(images)
    }
}
